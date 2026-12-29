package app.melyxar.tv.probe

import android.os.Build
import android.os.Debug
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.Choreographer
import android.view.FrameMetrics
import android.view.KeyEvent
import android.view.Window
import app.melyxar.BuildConfig
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.locks.LockSupport

private const val TAG = "MlxJournal"

private const val NS_PER_MS = 1_000_000L

/** How long the screen must have stood still for an action to be over. */
private const val AT_REST_AFTER_NS = 600 * NS_PER_MS

/** The longest an action is told as one: a movement that goes on is another. */
private const val ONE_ACTION_NS = 8_000 * NS_PER_MS

/** How often it is kept, while the screen is at rest. */
private const val KEPT_EVERY_NS = 60_000 * NS_PER_MS

/** How long after an action its last frames are waited for. */
private const val LAST_FRAMES_MS = 300L

private const val LOOKED_AT_EVERY_MS = 250L

/** How long the main thread may be at one thing before its stack is read,
 *  and how often it is from then on. */
private const val BUSY_NS = 10 * NS_PER_MS
private const val READ_EVERY_MS = 4L

/** How long it is left alone at a time while the screen is at rest. */
private const val AT_REST_LOOKED_AT_NS = 20 * NS_PER_MS

/** How many times one stretch has its stack read. */
private const val READINGS = 25

/** How many frames, stretches and steps are held for the actions that wait
 *  to be told: more than the longest of them has. */
private const val HELD = 2_000

/**
 * Watches the screen while the journal is on: what the remote presses, every
 * frame the windows draw, the beats the main thread lets by and where it was
 * then, and what the application was doing meanwhile. Each action is told to
 * [pages] once the screen is at rest again.
 *
 * Told on a thread of its own, and the main thread's stack only read while
 * it is already late, so that watching costs the screen next to nothing.
 */
internal class Recorder(
    private val pages: Pages,
    @Volatile private var screen: String,
    /** Keeps what is told so far, should the application end at once. */
    private val keep: () -> Unit,
) {
    /** An action under way: what had been counted as it began, the memory
     *  and the cores read a moment later, away from the main thread. */
    private class Going(val what: String, val screen: String, val from: Long, val counted: Tally) {
        var machine = Tally()
        var heldMs = 0L
        val said = ArrayList<Pair<Long, String>>()
    }

    private val main = Handler(Looper.getMainLooper())
    private val mainThread = Looper.getMainLooper().thread
    private val thread = HandlerThread("journal").apply { start() }
    private val teller = Handler(thread.looper)
    private val clock = SimpleDateFormat("HH:mm:ss.SSS", Locale.ROOT)

    private val frames = ArrayDeque<Frame>()
    private val stalls = ArrayDeque<Stall>()
    private val steps = ArrayDeque<Step>()
    private var tally = Tally()
    private var going: Going? = null
    private var lastKey = 0L
    private var keptAt = System.nanoTime()
    private var keptWith = 0

    @Volatile
    private var period = 1_000_000_000L / 60
    @Volatile
    private var busySince = 0L
    @Volatile
    private var isBusy = false
    @Volatile
    private var watching = false
    private var beating = false

    private val beat = object : Choreographer.FrameCallback {
        private var ran = 0L

        override fun doFrame(atNs: Long) {
            val now = System.nanoTime()
            val ranBefore = ran
            ran = Debug.threadCpuTimeNanos()
            if (busySince != 0L && now - busySince > period * 3 / 2) {
                synchronized(this@Recorder) { stalls.hold(Stall(busySince, now, ran - ranBefore)) }
            }
            // At rest nothing is late, and nothing needs to beat for it.
            beating = watching && going != null
            busySince = if (beating) now else 0L
            if (!beating) return
            isBusy = true
            main.post(over)
            Choreographer.getInstance().postFrameCallback(this)
        }
    }
    private val over = Runnable { isBusy = false }

    /** Follows the beats of the screen until the next rest. */
    private val follow = Runnable {
        if (watching && !beating) {
            beating = true
            Choreographer.getInstance().postFrameCallback(beat)
        }
    }

    private val drawn = Window.OnFrameMetricsAvailableListener { _, metrics, _ ->
        if (metrics.getMetric(FrameMetrics.FIRST_DRAW_FRAME) != 1L) hold(metrics)
    }

    private val look = object : Runnable {
        override fun run() {
            synchronized(this@Recorder) {
                val now = System.nanoTime()
                going?.let {
                    val moved = maxOf(it.from, frames.lastOrNull()?.done ?: 0, steps.lastOrNull()?.at ?: 0)
                    if (now - moved > AT_REST_AFTER_NS) end(moved + 1) else if (now - it.from > ONE_ACTION_NS) end(now)
                }
                if (going == null && now - keptAt > KEPT_EVERY_NS && pages.actions != keptWith) {
                    keptAt = now
                    keptWith = pages.actions
                    keep()
                }
            }
            if (watching) teller.postDelayed(this, LOOKED_AT_EVERY_MS)
        }
    }

    /** Watches while the application is on the screen, and not otherwise. */
    fun start() {
        if (watching) return
        watching = true
        teller.post(look)
        Thread(::readStacks, "journal-stacks").start()
    }

    fun pause() {
        watching = false
        synchronized(this) { going?.let { end(System.nanoTime()) } }
    }

    fun quit() {
        pause()
        teller.postDelayed({ thread.quit() }, 2 * LAST_FRAMES_MS)
    }

    /** The frames [window] draws, a dialog's as well as the application's. */
    fun watch(window: Window) = window.addOnFrameMetricsAvailableListener(drawn, teller)

    fun forget(window: Window) = try {
        window.removeOnFrameMetricsAvailableListener(drawn)
    } catch (_: IllegalArgumentException) {
        // Never watched: opened before the journal was.
    }

    fun beatsEvery(rate: Float) {
        period = (1_000_000_000f / rate).toLong()
    }

    /** Has [act] done on the journal's thread, once all said before is told. */
    fun afterAll(act: () -> Unit) {
        teller.postDelayed({ synchronized(this) { act() } }, LAST_FRAMES_MS + 1)
    }

    /** A key, heard once however many windows are handed it. */
    fun key(event: KeyEvent) = synchronized(this) {
        val down = event.action == KeyEvent.ACTION_DOWN
        when {
            down && event.repeatCount == 0 -> {
                val at = event.eventTime * NS_PER_MS
                if (at != lastKey) {
                    lastKey = at
                    begin(nameOf(event), at)
                }
            }
            going?.what == nameOf(event) -> going?.heldMs = event.eventTime - event.downTime
        }
    }

    fun shown(name: String) = synchronized(this) {
        screen = name
        say("shows $name")
    }

    /** Something worth knowing, told with the action it happened in, or on a
     *  line of its own when the screen is at rest. */
    fun say(what: String) = synchronized(this) {
        going?.said?.add(System.nanoTime() to what) ?: note("${clock.format(Date())} $screen $what")
    }

    fun note(told: String) = synchronized(this) {
        pages.note(told)
        echo(told)
    }

    fun moved(down: Boolean, pixels: Float) = synchronized(this) { steps.hold(Step(System.nanoTime(), down, pixels)) }

    fun count(more: Tally.() -> Tally) = synchronized(this) { tally = tally.more() }

    private fun begin(what: String, at: Long) {
        going?.let { end(at) }
        val begun = Going(what, screen, at, tally)
        going = begun
        if (Looper.myLooper() == main.looper) follow.run() else main.post(follow)
        teller.post { begun.machine = machine() }
    }

    /** Ends the action under way at [until], told once its last frames are in. */
    private fun end(until: Long) {
        val over = going ?: return
        going = null
        val counted = tally - over.counted
        var machine = Tally()
        teller.post { machine = machine() - over.machine }
        teller.postDelayed({
            synchronized(this) {
                val action = Action(
                    at = clock.format(Date(System.currentTimeMillis() - (System.nanoTime() - over.from) / NS_PER_MS)),
                    screen = over.screen,
                    what = over.what,
                    from = over.from,
                    until = until,
                    heldMs = over.heldMs,
                    frames = frames.filter { it.wanted in over.from..<until },
                    stalls = stalls.filter { it.until > over.from && it.from < until },
                    steps = steps.filter { it.at in over.from..<until },
                    spent = counted + machine,
                    said = over.said,
                    period = period,
                )
                pages.add(action)
                if (!action.isClean || BuildConfig.TRACES) echo(action.told())
            }
        }, LAST_FRAMES_MS)
    }

    private fun hold(metrics: FrameMetrics) {
        val phases = LongArray(Phase.entries.size) { at -> Phase.entries[at].metric?.let(metrics::getMetric)?.coerceAtLeast(0) ?: 0 }
        val total = metrics.getMetric(FrameMetrics.TOTAL_DURATION)
        val wanted = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) metrics.getMetric(FrameMetrics.INTENDED_VSYNC_TIMESTAMP) else System.nanoTime() - total
        synchronized(this) {
            frames.hold(Frame(wanted, total, phases))
            if (going == null) begin(BY_ITSELF, wanted)
        }
        Bench.frame(total, phases)
    }

    /** The application's memory and cores, as they stand. */
    private fun machine() = Tally(
        collections = Debug.getRuntimeStat("art.gc.gc-count").toLongOrNull() ?: 0,
        collectingMs = Debug.getRuntimeStat("art.gc.gc-time").toLongOrNull() ?: 0,
        allocatedKb = (Debug.getRuntimeStat("art.gc.bytes-allocated").toLongOrNull() ?: 0) / 1024,
        main = onTheCore(android.os.Process.myPid()),
        render = drawingThread?.let(::onTheCore) ?: OnTheCore(),
    )

    private val drawingThread: Int? by lazy {
        File("/proc/self/task").listFiles()?.firstOrNull { readOrNull(File(it, "comm"))?.trim() == "RenderThread" }?.name?.toIntOrNull()
    }

    private fun onTheCore(thread: Int): OnTheCore {
        val read = readOrNull(File("/proc/self/task/$thread/schedstat"))?.trim()?.split(' ')?.mapNotNull(String::toLongOrNull)
        return if (read != null && read.size >= 2) OnTheCore(read[0], read[1]) else OnTheCore()
    }

    /** Reads the main thread's stack over and over whenever it has been at
     *  one thing for too long, in a frame or between two. */
    private fun readStacks() {
        var readings = 0
        var stretch = 0L
        while (watching) {
            val since = busySince
            if (since != stretch) {
                stretch = since
                readings = 0
            }
            val late = System.nanoTime() - since
            // At rest between two beats, it is only late once the next is.
            val allowed = if (isBusy) BUSY_NS else period + BUSY_NS
            if (since == 0L || late < allowed || readings >= READINGS) {
                LockSupport.parkNanos(if (since == 0L) AT_REST_LOOKED_AT_NS else if (late < allowed) allowed - late else READ_EVERY_MS * NS_PER_MS)
                continue
            }
            readings += 1
            val stack = mainThread.stackTrace
            if (busySince == since && stack.firstOrNull()?.methodName != "nativePollOnce") {
                pages.stack(screen, shortened(stack.asList()), READ_EVERY_MS.toInt())
            }
            SystemClock.sleep(READ_EVERY_MS)
        }
    }

    private fun echo(told: String) {
        if (BuildConfig.TRACES) told.lines().forEach { Log.d(TAG, it) }
    }

    private fun <T> ArrayDeque<T>.hold(one: T) {
        addLast(one)
        if (size > HELD) removeFirst()
    }

    companion object {
        /** What the screen did with nobody pressing anything. */
        const val BY_ITSELF = "(by itself)"

        /** What a key is called. What is typed is not told: a figure or a
         *  letter may be a code or a password. */
        private fun nameOf(event: KeyEvent): String = when {
            event.unicodeChar != 0 && event.keyCode != KeyEvent.KEYCODE_ENTER -> "(typed)"
            else -> KeyEvent.keyCodeToString(event.keyCode).removePrefix("KEYCODE_").removePrefix("DPAD_")
        }
    }
}

private operator fun Tally.plus(machine: Tally) =
    copy(collections = machine.collections, collectingMs = machine.collectingMs, allocatedKb = machine.allocatedKb, main = machine.main, render = machine.render)

/** What Android calls this part of a frame's time, on a version that has it. */
private val Phase.metric: Int?
    get() = when (this) {
        Phase.Delay -> FrameMetrics.UNKNOWN_DELAY_DURATION
        Phase.Input -> FrameMetrics.INPUT_HANDLING_DURATION
        Phase.Anim -> FrameMetrics.ANIMATION_DURATION
        Phase.Layout -> FrameMetrics.LAYOUT_MEASURE_DURATION
        Phase.Draw -> FrameMetrics.DRAW_DURATION
        Phase.Sync -> FrameMetrics.SYNC_DURATION
        Phase.Issue -> FrameMetrics.COMMAND_ISSUE_DURATION
        Phase.Swap -> FrameMetrics.SWAP_BUFFERS_DURATION
        Phase.Gpu -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) FrameMetrics.GPU_DURATION else null
    }

internal fun readOrNull(file: File): String? = try {
    file.readText()
} catch (_: java.io.IOException) {
    null
}
