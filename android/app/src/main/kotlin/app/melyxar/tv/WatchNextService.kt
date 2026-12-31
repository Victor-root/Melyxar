package app.melyxar.tv

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import app.melyxar.R
import app.melyxar.notes.Announcer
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
import java.util.concurrent.atomic.AtomicBoolean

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

/** What it says that the system's notifications follow: one arriving or read,
 *  and the line opening again. */
private val NOTED = setOf("open", "notification", "notification_recalled", "notifications_read", "notifications_missed")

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
 * with. The account's notifications are said by the system the same way, as
 * they arrive. Held in the foreground, for the system keeps no other kind of service
 * alive for long; its notice is the quietest there is.
 */
class WatchNextService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    /** The account being followed, by its server and session, with the
     *  client for it. */
    private var following: Pair<String, Api>? = null
    private var follow: Job? = null

    /** The screen coming on again: after a sleep, the line may lead nowhere
     *  without a word of it reaching here, while the launcher is looked at
     *  now. A line opened afresh reads the account the moment it opens. */
    private val awake = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            following?.let { followWith(it.second) }
        }
    }

    /** Asked for whenever the account should be read again; the latest ask
     *  stands for all those before it. */
    private val asked = Channel<Unit>(Channel.CONFLATED)

    /** Whether more than where somebody stands in a film moved since the last
     *  reading: the rows of the home screen are placed again only then, a
     *  position being said every few seconds. */
    private val moreMoved = AtomicBoolean(true)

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
        ContextCompat.registerReceiver(this, awake, IntentFilter(Intent.ACTION_SCREEN_ON), ContextCompat.RECEIVER_NOT_EXPORTED)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val account = televisionAccount(this)
        if (account == null) {
            scope.launch { signedOut() }
            return START_NOT_STICKY
        }
        moreMoved.set(true)
        asked.trySend(Unit)
        if (account.first != following?.first) {
            following = account
            followWith(account.second)
        }
        return START_STICKY
    }

    /** Opens the line afresh, on connections opened afresh too: those kept
     *  from before may lead nowhere just as the line did. */
    private fun followWith(api: Api) {
        follow?.cancel()
        follow = scope.launch {
            api.dropIdleConnections()
            keepUpTo(api)
        }
    }

    private suspend fun keepUpTo(api: Api) = coroutineScope {
        launch {
            for (ask in asked) {
                val everything = moreMoved.getAndSet(false)
                try {
                    readAgain(api, everything)
                } catch (_: IOException) {
                    // Read again with the next word, or when the line is
                    // opened again.
                    moreMoved.compareAndSet(false, everything)
                } catch (refused: Refusal) {
                    moreMoved.compareAndSet(false, everything)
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
                    if (word.name in NOTED) {
                        launch { Announcer.check(applicationContext, api) }
                    }
                    if (word.name in WORDS) {
                        if (word.name != "position") {
                            moreMoved.set(true)
                        }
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

    /** Reads what the account shows and places it in the Continue row, and
     *  in the rows of the home screen too when [everything] moved. */
    private suspend fun readAgain(api: Api, everything: Boolean) {
        val home = api.home()
        val pictures = SystemPictures(applicationContext)
        WatchNext(applicationContext).refresh(api, home, pictures)
        if (everything) {
            HomeChannels(applicationContext).refresh(api, home, api.libraries(), pictures)
        }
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

    override fun onDestroy() {
        unregisterReceiver(awake)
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

/** The account the television last opened on, by its server and session, with
 *  the client for it. */
fun televisionAccount(context: Context): Pair<String, Api>? {
    val server = KnownServers(context).current() ?: return null
    val origin = ServerOrigin(server.origin)
    val sessions = Sessions(context)
    val name = sessions.last(origin) ?: return null
    val kept = sessions.of(origin).firstOrNull { it.name == name } ?: return null
    return "${server.origin}/${kept.token}" to Api(origin, network, kept.token)
}

/** Sets the service going when the television starts, and after the
 *  application was updated, which stops it. */
class WatchNextStarts : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        try {
            WatchNextService.start(context)
        } catch (_: IllegalStateException) {
            // From Android 15, an application opened after it was stopped is
            // told that the television starts too, and is refused a service
            // before its first screen shows. The home page sets it going then.
        }
    }
}
