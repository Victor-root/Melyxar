package app.melyxar.tv.probe

import java.util.Locale
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

private const val NS_PER_MS = 1_000_000.0

internal fun ms(ns: Long): String = "%.0f".format(Locale.ROOT, ns / NS_PER_MS)

private fun tenths(ns: Long): String = "%.1f".format(Locale.ROOT, ns / NS_PER_MS)

/** What a frame's time goes to, in the order it is spent; the last, the
 *  graphics card's own, is only told from Android 12 on. */
internal enum class Phase { Delay, Input, Anim, Layout, Draw, Sync, Issue, Swap, Gpu }

/** A picture the window drew: the beat of the screen it was [wanted] for,
 *  how long it took from there, and what that went to, by [Phase]. */
internal class Frame(val wanted: Long, val total: Long, val phases: LongArray) {
    val done: Long get() = wanted + total
}

/** A stretch the main thread let beats of the screen go by, having [ran] on
 *  a core for so much of it: the rest it was made to wait. */
internal class Stall(val from: Long, val until: Long, val ran: Long)

/** How far something scrolled in one frame, down or across. */
internal class Step(val at: Long, val down: Boolean, val pixels: Float)

/** What the application did since it started being watched, read at both
 *  ends of an action to tell what went on during it. */
internal data class Tally(
    val cards: Int = 0,
    val cardsNs: Long = 0,
    val shadows: Int = 0,
    val shadowsNs: Long = 0,
    val fromMemory: Int = 0,
    val fetched: Int = 0,
    val fetchedMs: Long = 0,
    val collections: Long = 0,
    val collectingMs: Long = 0,
    val allocatedKb: Long = 0,
    val main: OnTheCore = OnTheCore(),
    val render: OnTheCore = OnTheCore(),
) {
    operator fun minus(before: Tally) = Tally(
        cards - before.cards, cardsNs - before.cardsNs, shadows - before.shadows, shadowsNs - before.shadowsNs,
        fromMemory - before.fromMemory, fetched - before.fetched, fetchedMs - before.fetchedMs,
        collections - before.collections, collectingMs - before.collectingMs, allocatedKb - before.allocatedKb,
        main - before.main, render - before.render,
    )
}

/** How long a thread ran, and how long it stood ready with no core to run
 *  on, taken by something else. */
internal data class OnTheCore(val ran: Long = 0, val waited: Long = 0) {
    operator fun minus(before: OnTheCore) = OnTheCore(ran - before.ran, waited - before.waited)
}

/** How a run of frames came out: the beats of the screen something should
 *  have moved on and did not, among [beats], the longest time one picture
 *  stood, and the frames it stood waiting for. */
internal class Smoothness(val missed: Int, val beats: Int, val worst: Long, val holes: List<Frame>)

/** How many beats without a frame end a movement: what is drawn next starts
 *  another, and is not late for having come after a rest. */
private const val RESTS_AFTER = 3

/** How far past its beat a frame may be done and still be shown on time: the
 *  system puts the screen together a little after it. */
private const val STILL_IN_TIME_NS = 1_000_000L

/**
 * How smooth [frames] were on a screen beating every [period]: each is shown
 * on the first beat after it is done, one to a beat, as the system does. A
 * beat is only missed for a frame that was late itself: pictures arriving
 * one by one leave long gaps nobody waited for anything in, where a frame
 * that took three beats left two without a picture.
 */
internal fun smoothnessOf(frames: List<Frame>, period: Long): Smoothness {
    val inOrder = frames.sortedBy { it.wanted }
    var missed = 0
    var beats = 0
    var worst = 0
    var shown = Int.MIN_VALUE
    val holes = ArrayList<Frame>()
    inOrder.forEach { frame ->
        val wanted = ((frame.wanted - inOrder.first().wanted).toDouble() / period).roundToInt()
        val ready = wanted + max(1, ((frame.total - STILL_IN_TIME_NS + period - 1) / period).toInt())
        val before = shown
        shown = if (before == Int.MIN_VALUE) ready else max(before + 1, ready)
        if (before == Int.MIN_VALUE || wanted - before > RESTS_AFTER) return@forEach
        val lost = min(shown - before, shown - wanted) - 1
        beats += 1 + lost
        if (lost > 0) {
            missed += lost
            worst = max(worst, 1 + lost)
            holes += frame
        }
    }
    return Smoothness(missed, beats, worst * period, holes)
}

/** A press of the remote, or what the screen did without one, from start to
 *  rest, with all that is known of it. */
internal class Action(
    val at: String,
    val screen: String,
    val what: String,
    private val from: Long,
    private val until: Long,
    /** How long the key was held, when it was. */
    private val heldMs: Long,
    val frames: List<Frame>,
    private val stalls: List<Stall>,
    private val steps: List<Step>,
    private val spent: Tally,
    /** What was said while it went on. */
    private val said: List<Pair<Long, String>>,
    private val period: Long,
) {
    val smoothness = smoothnessOf(frames, period)

    /** From the press to the first picture that answers it. */
    val answeredIn: Long? = frames.minOfOrNull { it.done }?.let { it - from }

    /** Whether there is nothing to look into: every beat had its picture,
     *  the answer came fast, and nothing was said. */
    val isClean: Boolean
        get() = smoothness.missed == 0 && said.isEmpty() && (answeredIn ?: 0) <= ANSWERS_WITHIN_BEATS * period

    /** On one line, all that is worth telling: how it went, then what the
     *  time went to when it did not go well. */
    fun told(): String = buildString {
        append("$at $screen $what")
        if (heldMs >= HELD_FROM_MS) append(" held ${heldMs}ms")
        append(" |")
        if (frames.isEmpty()) {
            append(" nothing drawn")
        } else {
            answeredIn?.let { append(" answer ${ms(it)}ms") }
            append(", ${frames.size} frames")
            append(if (smoothness.missed == 0) ", none missed" else ", MISSED ${smoothness.missed} of ${smoothness.beats} beats, worst hole ${ms(smoothness.worst)}ms")
            val sorted = frames.map { it.total }.sorted()
            append(", p50 ${ms(sorted[sorted.size / 2])} p95 ${ms(sorted[sorted.size * 95 / 100])} max ${ms(sorted.last())}")
        }
        moved("page", steps.filter { it.down })
        moved("row", steps.filter { !it.down })
        if (!isClean) {
            smoothness.holes.sortedByDescending { it.total }.take(HOLES_TOLD).sortedBy { it.wanted }.forEach { append("\n    hole ").append(told(it)) }
            stalls.sortedByDescending { it.until - it.from }.take(AWAY_TOLD).sortedBy { it.from }.forEach {
                append("\n    main thread away ${ms(it.until - it.from)}ms at +${ms(it.from - from)}, on a core for ${ms(it.ran)}")
            }
            append(spentTold())
        }
        said.forEach { (at, what) -> append("\n    +${ms(at - from)} $what") }
    }

    private fun StringBuilder.moved(name: String, steps: List<Step>) {
        val far = steps.sumOf { abs(it.pixels).toDouble() }
        if (far >= 1) append(" | $name ${far.roundToInt()}px in ${steps.size}, fastest ${steps.maxOf { abs(it.pixels) }.roundToInt()}px")
    }

    /** Where in the action [frame] fell and what it spent its time on, what
     *  took no time left out. */
    private fun told(frame: Frame) = "at +${ms(frame.wanted - from)}: ${tenths(frame.total)}ms =" +
        Phase.entries.filter { frame.phases[it.ordinal] >= WORTH_TELLING_NS }
            .joinToString("") { " ${it.name.lowercase()} ${tenths(frame.phases[it.ordinal])}" }

    private fun spentTold() = buildString {
        val parts = listOfNotNull(
            "cards made ${spent.cards} in ${ms(spent.cardsNs)}ms".takeIf { spent.cards > 0 },
            "shadows made ${spent.shadows} in ${ms(spent.shadowsNs)}ms".takeIf { spent.shadows > 0 },
            "pictures ${spent.fromMemory} from memory, ${spent.fetched} fetched, ${spent.fetchedMs / max(1, spent.fetched)}ms each"
                .takeIf { spent.fromMemory + spent.fetched > 0 },
            "memory collected ${spent.collections} times, ${spent.collectingMs}ms".takeIf { spent.collections > 0 },
            "${spent.allocatedKb}KB allocated".takeIf { spent.allocatedKb > 0 },
            "main ran ${ms(spent.main.ran)} waited ${ms(spent.main.waited)}".takeIf { spent.main.ran > 0 },
            "render ran ${ms(spent.render.ran)} waited ${ms(spent.render.waited)}".takeIf { spent.render.ran > 0 },
            "over ${ms(until - from)}ms",
        )
        append("\n    ").append(parts.joinToString(", "))
    }

    private companion object {
        /** The answer to a press is late past so many beats. */
        const val ANSWERS_WITHIN_BEATS = 5
        const val HOLES_TOLD = 3
        const val AWAY_TOLD = 2
        /** A key let go sooner was only pressed: Android repeats it from there. */
        const val HELD_FROM_MS = 400
        const val WORTH_TELLING_NS = 500_000L
    }
}
