package app.melyxar.tv.probe

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.SharedPreferences
import android.hardware.display.DisplayManager
import android.os.Handler
import android.os.Looper
import android.view.Window
import androidx.activity.ComponentActivity
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** How to read what follows, for whoever is handed a journal. */
private const val LEGEND = """How to read it: one paragraph for each press of the remote, from the press until the screen is at rest.
answer: from the press to the first picture that shows it. missed: beats of the screen with no new picture while something moved.
p50 p95 max: how long the frames took. hole: a frame that made the screen wait, in ms by phase. delay: the main thread was not
there yet; anim: composing and what moves; layout; draw: recording; sync: handing pictures over; issue and swap: the graphics card.
ran and waited: on a core, and ready with none free. (xN): N alike in a row that went well."""

/**
 * The journal of how smooth this television's screens are, kept on it while
 * it is asked for in the settings, off otherwise, when it costs nothing: what
 * the remote presses and what the screen makes of it. It holds no title, no
 * name, no address and nothing typed, and leaves the television only by
 * being copied.
 */
object Journal {
    private const val KEPT = "television"
    private const val WANTED = "smoothness_journal"
    private const val FILE = "smoothness.txt"

    /** How much of a journal is what the one before it held. */
    private const val FROM_BEFORE = 30_000

    /** How much of it is where the main thread was. */
    private const val FROM_STACKS = 25_000

    private var kept: SharedPreferences? = null
    private val pages = Pages()
    private val windows = LinkedHashSet<Window>()
    private val about = LinkedHashMap<String, String>()
    private var activity: ComponentActivity? = null

    /** The kind of screen shown, known when the journal is turned on over it. */
    private var screen = "door"

    /** How many times a second this television's screen beats. */
    private var rate = 60f

    /** What the journal held when the application was last left, read as it
     *  is opened again: closing it lost everything else. */
    private var before = ""

    @Volatile
    internal var recorder: Recorder? = null
        private set

    /** Read where it draws, so choosing it shows at once. */
    var on by mutableStateOf(false)
        private set

    val actions: Int get() = pages.actions

    val isEmpty: Boolean get() = pages.actions == 0 && before.isEmpty()

    /** Follows [activity], from its first frame when the journal is on. */
    fun keep(activity: ComponentActivity) {
        this.activity = activity
        windows += activity.window
        if (kept == null) {
            kept = activity.getSharedPreferences(KEPT, Context.MODE_PRIVATE).also { on = it.getBoolean(WANTED, false) }
            before = readOrNull(File(activity.filesDir, FILE)).orEmpty()
        }
        if (on && recorder == null) begin(activity)
        val displays = activity.getSystemService(DisplayManager::class.java)
        val screens = object : DisplayManager.DisplayListener {
            override fun onDisplayAdded(display: Int) = Unit
            override fun onDisplayRemoved(display: Int) = Unit
            override fun onDisplayChanged(display: Int) = readScreen(activity)
        }
        activity.lifecycle.addObserver(object : DefaultLifecycleObserver {
            override fun onStart(owner: LifecycleOwner) {
                displays.registerDisplayListener(screens, null)
                recorder?.start()
            }

            override fun onStop(owner: LifecycleOwner) {
                displays.unregisterDisplayListener(screens)
                rest(activity)
            }

            override fun onDestroy(owner: LifecycleOwner) {
                recorder?.forget(activity.window)
                windows -= activity.window
                if (this@Journal.activity === activity) this@Journal.activity = null
            }
        })
        recorder?.watch(activity.window)
    }

    fun choose(wanted: Boolean) {
        on = wanted
        kept?.edit { putBoolean(WANTED, wanted) }
        val activity = activity ?: return
        if (wanted && recorder == null) {
            begin(activity)
            windows.forEach { recorder?.watch(it) }
            recorder?.start()
        } else if (!wanted) {
            windows.forEach { recorder?.forget(it) }
            rest(activity)
            recorder?.quit()
            recorder = null
        }
    }

    /** Stops watching, and keeps what is told once the last of it is. */
    private fun rest(context: Context) {
        val folder = context.applicationContext
        recorder?.run {
            pause()
            afterAll { save(folder) }
        }
    }

    /** Puts the whole of it in the clipboard, and says how many characters
     *  that is once it is there. */
    fun copy(done: (Int) -> Unit) {
        val activity = activity ?: return
        val machine = activity.machineTold()
        val put = {
            val text = told(machine)
            Handler(Looper.getMainLooper()).post {
                activity.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Melyxar", text))
                done(text.length)
            }
            Unit
        }
        recorder?.afterAll(put) ?: put()
    }

    fun clear() {
        pages.clear()
        before = ""
        activity?.let { File(it.filesDir, FILE).delete() }
    }

    /** The kind of screen now shown, never whose or which. */
    internal fun shows(name: String) {
        screen = name
        recorder?.shown(name)
    }

    /** Said of the application as a whole, at the head of the journal, and
     *  where it changes along the way. */
    fun about(what: String, now: String) {
        if (about.put(what, now) != now) recorder?.say("$what: $now")
    }

    /** A window over the application's own, a dialog's, while it is open. */
    internal fun watch(window: Window) {
        windows += window
        recorder?.watch(window)
    }

    internal fun forget(window: Window) {
        windows -= window
        recorder?.forget(window)
    }

    private fun begin(activity: ComponentActivity) {
        val folder = activity.applicationContext
        recorder = Recorder(pages, screen) { save(folder) }
        recorder?.note("--- ${now()}: the journal begins")
        readScreen(activity)
    }

    private fun readScreen(activity: ComponentActivity) {
        @Suppress("DEPRECATION")
        val display = activity.windowManager.defaultDisplay
        rate = display.refreshRate
        recorder?.beatsEvery(rate)
        about("screen", screenTold(display.mode.physicalWidth, display.mode.physicalHeight, display.refreshRate))
    }

    private fun save(context: Context) {
        try {
            File(context.filesDir, FILE).writeText(told(machine = null).take(FROM_BEFORE))
        } catch (_: java.io.IOException) {
            // No room left: the journal goes on without it.
        }
    }

    /** All of it, what is summed first and what is oldest last. */
    private fun told(machine: String?): String {
        val head = listOfNotNull(
            "Melyxar, journal of smoothness, ${now()}, ${pages.actions} actions",
            machine,
            about.entries.joinToString(", ") { "${it.key}: ${it.value}" }.ifEmpty { null },
            LEGEND.takeIf { machine != null },
            "## By screen and key\n${pages.summed(rate)}",
        ).joinToString("\n\n")
        val stacks = pages.stacksTold(if (machine == null) FROM_STACKS / 4 else FROM_STACKS).ifEmpty { null }?.let { "\n\n## Where the main thread was when late\n$it" }.orEmpty()
        val older = before.takeIf { machine != null && it.isNotEmpty() }?.let { "\n\n## Before the application was last opened\n$it" }.orEmpty()
        val lines = "\n\n## Press by press\n"
        val room = (if (machine == null) FROM_BEFORE else COPIED_AT_MOST) - head.length - stacks.length - older.length - lines.length
        return head + stacks + lines + pages.told(room.coerceAtLeast(0)) + older
    }

    private fun now() = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.ROOT).format(Date())
}
