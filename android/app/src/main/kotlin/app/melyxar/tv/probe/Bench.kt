package app.melyxar.tv.probe

import android.os.Handler
import android.os.Looper
import android.view.Choreographer
import android.view.View
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.Locale

/** How many frames of each way of drawing are let by, then measured. */
private const val WARMUP = 20
private const val MEASURED = 90

/** How long the screen shown is left to settle before it is measured. */
private const val SETTLES_IN_MS = 4_000L

/**
 * What the parts of a screen cost it: the next one shown is drawn whole on
 * every frame, with each of [WAYS] left out in turn, and the journal told
 * how long the frames took each time.
 */
object Bench {
    private val WAYS = listOf<Pair<String, Set<Part>>>(
        "everything" to emptySet(),
        "no shadows" to setOf(Part.Shadows),
        "no banner" to setOf(Part.Banner),
        "no pictures" to setOf(Part.Pictures),
        "no titles" to setOf(Part.Titles),
        "no bar" to setOf(Part.Bar),
        "none of these" to setOf(Part.Shadows, Part.Banner, Part.Pictures, Part.Titles, Part.Bar),
        "everything again" to emptySet(),
    )

    private val main = Handler(Looper.getMainLooper())

    /** Whether the next screen shown is measured. */
    var armed by mutableStateOf(false)
        private set

    /** The frames gathered, under the name they are told under. */
    @Volatile
    private var measuring: Measure? = null

    private class Measure(val name: String, val most: Int = Int.MAX_VALUE, val full: () -> Unit = {}) {
        var seen = 0
        val totals = ArrayList<Long>()
        val phases = LongArray(Phase.entries.size)
    }

    fun arm() {
        armed = true
    }

    /** A screen is shown over [view]: measured if it is to be. */
    fun screenShown(view: View) {
        if (!armed) return
        armed = false
        val before = Probe.switches()
        main.postDelayed({
            measure(before, 0)
            drawOnEveryBeat(view)
        }, SETTLES_IN_MS)
    }

    private fun measure(before: Map<Part, Boolean>, at: Int) {
        val way = WAYS.getOrNull(at)
        Probe.leaveOut(way?.second.orEmpty(), before)
        measuring = way?.let { (name, _) -> Measure("bench, $name", MEASURED) { main.post { measure(before, at + 1) } } }
    }

    private fun drawOnEveryBeat(view: View) {
        Choreographer.getInstance().postFrameCallback {
            if (measuring != null) {
                view.invalidate()
                drawOnEveryBeat(view)
            }
        }
    }

    /** Gathers the frames drawn from now on under [name]. */
    internal fun gather(name: String) {
        measuring = Measure(name)
    }

    /** Tells the frames gathered since [gather]. */
    internal fun gathered() {
        measuring?.let(::tell)
        measuring = null
    }

    internal fun frame(total: Long, phases: LongArray) {
        val now = measuring ?: return
        now.seen += 1
        if (now.most != Int.MAX_VALUE && now.seen <= WARMUP) return
        now.totals += total
        phases.forEachIndexed { at, ns -> now.phases[at] += ns }
        if (now.totals.size == now.most) {
            tell(now)
            now.full()
        }
    }

    private fun tell(measure: Measure) {
        val sorted = measure.totals.sorted()
        val means = Phase.entries.joinToString(" ") { "${it.name.lowercase()} %.1f".format(Locale.ROOT, measure.phases[it.ordinal] / sorted.size.coerceAtLeast(1) / 1e6) }
        Journal.recorder?.note(
            if (sorted.isEmpty()) "${measure.name}: no frames"
            else "${measure.name}: ${sorted.size} frames, p50 ${ms(sorted[sorted.size / 2])} p90 ${ms(sorted[sorted.size * 9 / 10])} max ${ms(sorted.last())} ms, on average $means",
        )
    }
}
