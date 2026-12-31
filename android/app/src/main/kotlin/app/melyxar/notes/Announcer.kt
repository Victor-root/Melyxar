package app.melyxar.notes

import android.Manifest
import android.annotation.SuppressLint
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.core.content.edit
import app.melyxar.R
import app.melyxar.connect.ConnectActivity
import app.melyxar.server.Api
import app.melyxar.server.Note
import app.melyxar.server.PageSession
import app.melyxar.server.Picture
import app.melyxar.server.fitting
import app.melyxar.server.markNotesRead
import app.melyxar.server.noteChoices
import app.melyxar.server.notes
import app.melyxar.tv.TvActivity
import app.melyxar.tv.instantOf
import app.melyxar.tv.isTelevision
import app.melyxar.tv.televisionAccount
import app.melyxar.web.Shortcuts
import app.melyxar.web.WebActivity
import java.io.IOException
import java.text.DateFormat
import java.util.Calendar
import java.util.Date
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import okhttp3.Request

private const val CHANNEL = "notes"

/** Every notification of an account is posted under this number, and told
 *  from the others by its identifier. */
private const val POSTED = 11

/** The most said at once: a phone that was off for a week says the latest,
 *  the bell holds the rest. */
private const val AT_ONCE = 6

/** How wide a poster is fetched, in pixels. */
private const val POSTER_PIXELS = 256

/** How long before its day a maintenance is recalled, as the server does. */
private const val RECALLED_BEFORE_MS = 60 * 60_000L

/**
 * The account's notifications, said by the system while Melyxar is not in
 * front: on a phone and on a television, with no service of anybody else's.
 *
 * Whatever brings it here, a word of the server's line or the hour, it reads
 * the account's own history and says what it has not said yet: nothing is
 * told twice, and nothing is lost when a word was missed.
 */
object Announcer {
    /** What the system asks somebody for before anything may be said. */
    const val PERMISSION = Manifest.permission.POST_NOTIFICATIONS

    /** The extra naming the notification that was pressed. */
    private const val PRESSED = "app.melyxar.NOTE"

    /** Whether Melyxar is on the screen, which then says them itself. */
    @Volatile
    var inFront = false

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val oneAtATime = Mutex()

    private fun kept(context: Context) = context.getSharedPreferences("notes", Context.MODE_PRIVATE)

    /** Whether this device is to say them, which it is until told not to. */
    fun isWanted(context: Context): Boolean = kept(context).getBoolean(WANTED, true)

    fun want(context: Context, wanted: Boolean) {
        kept(context).edit { putBoolean(WANTED, wanted) }
        if (!wanted) NotificationManagerCompat.from(context).takeAllBack()
    }

    fun isAllowed(context: Context): Boolean = NotificationManagerCompat.from(context).areNotificationsEnabled()

    /** Whether the system is to be asked for its permission: once, and only
     *  where it has to be. */
    fun shouldAsk(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU || !isWanted(context) || kept(context).getBoolean(ASKED, false)) {
            return false
        }
        kept(context).edit { putBoolean(ASKED, true) }
        return ContextCompat.checkSelfPermission(context, PERMISSION) != PackageManager.PERMISSION_GRANTED
    }

    /** Checks away from whoever asks. */
    fun checkSoon(context: Context) {
        scope.launch { check(context.applicationContext) }
    }

    /** Says what the account was told since the last time, and takes back
     *  what was read elsewhere meanwhile. */
    suspend fun check(context: Context, api: Api? = accountOf(context)) = oneAtATime.withLock {
        if (inFront) return@withLock
        val manager = NotificationManagerCompat.from(context)
        if (api == null) {
            manager.takeAllBack()
            return@withLock
        }
        val server = api.origin.value
        if (!isWanted(context) || !isAllowed(context)) {
            // Begins from then on once allowed, rather than with all it missed.
            kept(context).edit { remove(TOLD + server) }
            return@withLock
        }
        try {
            val page = api.notes().notifications
            manager.takeBack(page.filter { it.read })
            val told = kept(context).getString(TOLD + server, null)
            val recalled = kept(context).getStringSet(RECALLED, null).orEmpty()
            val now = System.currentTimeMillis()
            if (told != null) {
                val news = untold(page, told, recalled, now)
                if (news.isNotEmpty()) say(context, api, news)
            }
            kept(context).edit {
                putString(TOLD + server, maxOf(told.orEmpty(), page.firstOrNull()?.id.orEmpty()))
                putStringSet(RECALLED, page.filter { it.isDueSoon(now) }.map { it.id }.toSet())
            }
        } catch (_: IOException) {
            // Away from the server, or signed out: asked again next time.
        }
    }

    /** What the screen has shown of the account's history on [server]: not to
     *  be said again, and taken back once read. */
    fun seen(context: Context, server: String, notes: List<Note>) {
        notes.firstOrNull()?.let { seen(context, server, it.id) }
        NotificationManagerCompat.from(context).takeBack(notes.filter { it.read })
    }

    fun seen(context: Context, server: String, newest: String) {
        if (inFront && newest > kept(context).getString(TOLD + server, null).orEmpty()) {
            kept(context).edit { putString(TOLD + server, newest) }
        }
    }

    /** Takes [ids] back, read on the page, or every one when none is named. */
    fun read(context: Context, ids: List<String>?) {
        val manager = NotificationManagerCompat.from(context)
        ids?.forEach { manager.cancel(it, POSTED) } ?: manager.takeAllBack()
    }

    /** Marks the notification [intent] was sent by as read, if one sent it. */
    fun pressed(context: Context, intent: Intent) {
        val id = intent.getStringExtra(PRESSED) ?: return
        val application = context.applicationContext
        scope.launch {
            try {
                accountOf(application)?.markNotesRead(listOf(id))
            } catch (_: IOException) {
                // Still unread in the bell.
            }
        }
    }

    private suspend fun say(context: Context, api: Api, news: List<Note>) {
        val choices = api.noteChoices()
        val silent = choices.kinds.filter { !it.screen }.map { it.kind }.toSet()
        val clock = Calendar.getInstance()
        val minute = clock.get(Calendar.HOUR_OF_DAY) * 60 + clock.get(Calendar.MINUTE)
        val format = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT)
        val wording = ResourceWording(context.resources) { written -> instantOf(written)?.let { format.format(Date(it)) } }
        openChannel(context)
        news.filter { (it.mandatory || it.kind !in silent) && showsNow(it, choices.settings, filmOnScreen = false, minute) }
            .takeLast(AT_ONCE)
            .forEach { note ->
                val said = wording.say(note)
                post(context, note, said, api.picture(said.poster))
            }
    }

    private fun openChannel(context: Context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            // High, for them to show over what is on the screen: what is told
            // is rare, and each kind can be switched off.
            context.getSystemService(NotificationManager::class.java).createNotificationChannel(
                NotificationChannel(CHANNEL, context.getString(R.string.tv_notes), NotificationManager.IMPORTANCE_HIGH),
            )
        }
    }

    // Asked by [isAllowed] before anything is read.
    @SuppressLint("MissingPermission")
    private fun post(context: Context, note: Note, said: NoteSaid, poster: Bitmap?) {
        val opens = PendingIntent.getActivity(
            context,
            note.id.hashCode(),
            opening(context, said.leads).putExtra(PRESSED, note.id),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val shown = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_launcher_monochrome)
            .setContentTitle(said.title)
            .setContentText(said.detail)
            .setStyle(NotificationCompat.BigTextStyle().bigText(said.detail))
            .setLargeIcon(poster)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setAutoCancel(true)
            .setContentIntent(opens)
        instantOf(note.createdAt)?.let { shown.setWhen(it).setShowWhen(true) }
        NotificationManagerCompat.from(context).notify(note.id, POSTED, shown.build())
    }

    private fun opening(context: Context, leads: Leads?): Intent =
        if (context.isTelevision()) {
            TvActivity.fromTheHomeScreen(
                context,
                when (leads) {
                    is Leads.Work -> leads.id
                    is Leads.Library -> TvActivity.LIBRARY_OPENING + leads.id
                    Leads.MyRequests -> TvActivity.REQUESTS_OPENING
                    Leads.EveryRequest, Leads.Accounts, null -> TvActivity.NOTIFICATIONS_OPENING
                },
            )
        } else {
            Intent(context, ConnectActivity::class.java)
                .setAction(Shortcuts.OPEN_A_PAGE)
                .putExtra(WebActivity.PATH, pageOf(leads))
        }

    /** The account this device is signed in as. */
    private fun accountOf(context: Context): Api? =
        if (context.isTelevision()) televisionAccount(context)?.second else PageSession.api(context)

    private suspend fun Api.picture(pictures: List<Picture>): Bitmap? = withContext(Dispatchers.IO) {
        val address = pictures.fitting(POSTER_PIXELS)?.let { address(it.url) } ?: return@withContext null
        try {
            http.newCall(Request.Builder().url(address).build()).execute().use { answer ->
                if (answer.isSuccessful) BitmapFactory.decodeStream(answer.body.byteStream()) else null
            }
        } catch (_: IOException) {
            // Said without its poster.
            null
        }
    }

    private fun NotificationManagerCompat.takeBack(notes: List<Note>) = notes.forEach { cancel(it.id, POSTED) }

    private fun NotificationManagerCompat.takeAllBack() =
        activeNotifications.filter { it.id == POSTED }.forEach { cancel(it.tag, POSTED) }

    private const val WANTED = "wanted"
    private const val ASKED = "asked"

    /** The newest notification a server's account was told of, by server. */
    private const val TOLD = "told:"

    /** The maintenances recalled already. */
    private const val RECALLED = "recalled"
}

/** Whether a maintenance is due within the hour, when it is said again. */
internal fun Note.isDueSoon(now: Long): Boolean =
    dueAt?.let(::instantOf)?.let { due -> now < due && due - now <= RECALLED_BEFORE_MS } == true

/** Those of [page], newest first, to be said now, the oldest first: unread,
 *  and either newer than the last one [told] or due within the hour and not
 *  [recalled] yet. */
internal fun untold(page: List<Note>, told: String, recalled: Set<String>, now: Long): List<Note> =
    page.filter { !it.read && (it.id > told || (it.isDueSoon(now) && it.id !in recalled)) }.asReversed()

/** The page of the interface a notification leads to. */
internal fun pageOf(leads: Leads?): String = when (leads) {
    is Leads.Work -> "/work/${leads.id}"
    is Leads.Library -> "/library/${leads.id}"
    Leads.MyRequests -> "/requests/mine"
    Leads.EveryRequest -> "/admin/requests"
    Leads.Accounts -> "/admin/users"
    null -> "/notifications"
}
