package app.melyxar.tv

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import app.melyxar.R
import app.melyxar.server.Api
import app.melyxar.server.KnownServers
import app.melyxar.server.Refusal
import app.melyxar.server.ServerOrigin
import app.melyxar.server.Sessions
import app.melyxar.server.network
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.IOException

/** How long a broken line waits before it is opened again. */
private const val AGAIN_AFTER_MS = 5_000L

/** The least time between two readings of the account, a player saying where
 *  it is every few seconds being a word of the line each time. A system asks
 *  for what was left or paused to be placed within five seconds. */
private const val AT_LEAST_BETWEEN_MS = 5_000L

/** What the line says that moves what the row holds: where somebody stands
 *  in a film, a title watched or put aside, what a library holds, and the line
 *  opening again after a break, with everything it missed. */
private val WORDS = setOf("open", "marks", "position", "libraries")

private const val CHANNEL = "watch_next"
private const val NOTICE = 7

/**
 * Keeps the system's row up to date with the account, on a television, for
 * the launchers that read it: the television's own, and any other.
 *
 * It follows the server's live line, listening only, and reads the account
 * again as soon as something that shows in the row moves, wherever it moved:
 * a film left on the television, paused on a phone, finished on a computer.
 * It does so with the application left, which is what a launcher is looked at
 * with. Held in the foreground, for the system keeps no other kind of service
 * alive for long; its notice is the quietest there is.
 */
class WatchNextService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    /** The account being followed, by its server and session. */
    private var following: String? = null
    private var follow: Job? = null

    /** Asked for whenever the account should be read again; the latest ask
     *  stands for all those before it. */
    private val asked = Channel<Unit>(Channel.CONFLATED)

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        val manager = getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && manager.getNotificationChannel(CHANNEL) == null) {
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL, getString(R.string.watch_next_channel), NotificationManager.IMPORTANCE_MIN).apply {
                    setSound(null, null)
                    enableVibration(false)
                    setShowBadge(false)
                },
            )
        }
        val notice: Notification = NotificationCompat.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_launcher_monochrome)
            .setContentTitle(getString(R.string.watch_next_notice))
            .setPriority(NotificationCompat.PRIORITY_MIN)
            .setOngoing(true)
            .build()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(NOTICE, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(NOTICE, notice)
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val account = signedIn()
        if (account == null) {
            scope.launch { signedOut() }
            return START_NOT_STICKY
        }
        val (key, api) = account
        asked.trySend(Unit)
        if (key != following) {
            following = key
            follow?.cancel()
            follow = scope.launch { keepUpTo(api) }
        }
        return START_STICKY
    }

    private suspend fun keepUpTo(api: Api) = coroutineScope {
        launch {
            for (ask in asked) {
                try {
                    readAgain(api)
                } catch (_: IOException) {
                    // Read again with the next word, or when the line is
                    // opened again.
                } catch (refused: Refusal) {
                    if (refused.signedOut) {
                        signedOut()
                    }
                }
                delay(AT_LEAST_BETWEEN_MS)
            }
        }
        while (true) {
            try {
                api.live(listeningOnly = true).collect { word ->
                    if (word.name in WORDS) {
                        asked.trySend(Unit)
                    }
                }
            } catch (refused: Refusal) {
                if (refused.signedOut) {
                    signedOut()
                    return@coroutineScope
                }
            } catch (_: IOException) {
                // Opened again below.
            }
            delay(AGAIN_AFTER_MS)
        }
    }

    /** Reads what the account shows, and places it in every row. */
    private suspend fun readAgain(api: Api) {
        val home = api.home()
        val libraries = api.libraries()
        val pictures = SystemPictures(applicationContext)
        WatchNext(applicationContext).refresh(api, home, pictures)
        HomeChannels(applicationContext).refresh(api, home, libraries, pictures)
        pictures.sweep()
    }

    /** Nobody is signed in with this session any more: what was shown of the
     *  account goes, and so does the service. */
    private suspend fun signedOut() {
        withContext(Dispatchers.IO) {
            WatchNext(applicationContext).clear()
            HomeChannels(applicationContext).clear()
            SystemPictures(applicationContext).clear()
        }
        stopSelf()
    }

    /** The account the television last opened on, with the client for it. */
    private fun signedIn(): Pair<String, Api>? {
        val server = KnownServers(this).current() ?: return null
        val origin = ServerOrigin(server.origin)
        val sessions = Sessions(this)
        val name = sessions.last(origin) ?: return null
        val kept = sessions.of(origin).firstOrNull { it.name == name } ?: return null
        return "${server.origin}/${kept.token}" to Api(origin, network, kept.token)
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    companion object {
        /** Sets the service going, or asks it to read the account again, on a
         *  television only. */
        fun start(context: Context) {
            if (context.isTelevision()) {
                ContextCompat.startForegroundService(context, Intent(context, WatchNextService::class.java))
            }
        }
    }
}

/** Sets the service going when the television starts, and after the
 *  application was updated, which stops it. */
class WatchNextStarts : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        WatchNextService.start(context)
    }
}
