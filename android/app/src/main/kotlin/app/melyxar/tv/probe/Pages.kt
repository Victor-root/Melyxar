package app.melyxar.tv.probe

import java.util.Locale

/** The most a journal copied holds, in characters: what the clipboard hands
 *  over at once, and what is still read whole. */
internal const val COPIED_AT_MOST = 100_000

/** How many lines are held between two copies. */
private const val LINES_KEPT = 6_000

/**
 * What the journal holds: a line for each action, those that went well and
 * follow one another alike told once with their count; the sum of them by
 * screen and by key, which counts even those whose line is gone; and where
 * the main thread was while a screen waited for it. Written on one thread
 * and read or cleared from another.
 */
internal class Pages {
    private class Line(val told: String, val alike: String?, var times: Int = 1)

    /** Everything done one way on one screen. */
    private class Sum {
        var times = 0
        var rough = 0
        var missed = 0
        var beats = 0
        var worst = 0L
        val answers = ArrayList<Long>()
        val lost = LongArray(Phase.entries.size)
    }

    private val lines = ArrayDeque<Line>()
    private val sums = LinkedHashMap<String, Sum>()
    private val stacks = LinkedHashMap<String, Stacks>()

    @Volatile
    var actions = 0
        private set

    @Synchronized
    fun add(action: Action) {
        actions += 1
        val alike = "${action.screen} ${action.what}"
        sums.getOrPut(alike) { Sum() }.apply {
            times += 1
            missed += action.smoothness.missed
            beats += action.smoothness.beats
            worst = maxOf(worst, action.smoothness.worst)
            if (action.smoothness.missed > 0) rough += 1
            if (answers.size < ANSWERS_KEPT) action.answeredIn?.let(answers::add)
            action.smoothness.holes.forEach { hole -> hole.phases.forEachIndexed { at, ns -> lost[at] += ns } }
        }
        val last = lines.lastOrNull()
        if (action.isClean && last?.alike == alike) last.times += 1 else put(Line(action.told(), alike.takeIf { action.isClean }))
    }

    /** The main thread was in [stack] for [spent] ms while [screen] waited. */
    @Synchronized
    fun stack(screen: String, stack: List<String>, spent: Int) = stacks.getOrPut(screen) { Stacks() }.add(stack, spent)

    /** Something worth telling that is no action. */
    @Synchronized
    fun note(told: String) = put(Line(told, null))

    private fun put(line: Line) {
        lines += line
        if (lines.size > LINES_KEPT) lines.removeFirst()
    }

    /** Everything at once, then each way of doing something on a screen, the
     *  roughest first. */
    @Synchronized
    fun summed(rate: Float): String {
        val beats = sums.values.sumOf { it.beats }
        val missed = sums.values.sumOf { it.missed }
        return "all: ${sums.values.sumOf { it.times }} actions, ${sums.values.sumOf { it.rough }} rough, missed $missed of $beats beats, ${paceTold(rate, missed, beats)}\n" + each(rate)
    }

    private fun paceTold(rate: Float, missed: Int, beats: Int) =
        if (beats == 0) "no movement" else "%.1f fps moving".format(Locale.ROOT, rate * (beats - missed) / beats)

    private fun each(rate: Float): String = sums.entries
        .sortedWith(compareByDescending<Map.Entry<String, Sum>> { it.value.missed }.thenByDescending { it.value.times })
        .joinToString("\n") { (alike, sum) ->
            val answer = sum.answers.sorted().let { if (it.isEmpty()) "" else ", answers p50 ${ms(it[it.size / 2])} p95 ${ms(it[it.size * 95 / 100])}ms" }
            val spent = sum.lost.sum()
            val lost = if (sum.missed == 0) "" else ", holes went to" + Phase.entries.filter { sum.lost[it.ordinal] * 20 >= spent }
                .sortedByDescending { sum.lost[it.ordinal] }
                .joinToString("") { " ${it.name.lowercase()} ${sum.lost[it.ordinal] * 100 / spent}%" }
            "$alike: ${sum.times} times, ${sum.rough} rough, missed ${sum.missed} of ${sum.beats} beats, ${paceTold(rate, sum.missed, sum.beats)}, worst hole ${ms(sum.worst)}ms$answer$lost"
        }

    /** Where the main thread was, the screen it kept waiting longest first. */
    @Synchronized
    fun stacksTold(room: Int): String = stacks.entries.sortedByDescending { it.value.spent }
        .joinToString("\n") { (screen, read) -> "$screen, ${read.spent}ms read\n${read.told()}" }.take(room)

    /** The lines in their order, within [room] characters: those that went
     *  well give way first, the oldest of them before the others. */
    @Synchronized
    fun told(room: Int): String {
        val kept = lines.map { line -> line to if (line.times > 1) "${line.told} (x${line.times})" else line.told }
        val left = HashSet<Line>()
        var size = kept.sumOf { it.second.length + 1 }
        (kept.filter { it.first.alike != null } + kept.filter { it.first.alike == null }).forEach { (line, told) ->
            if (size > room) {
                left += line
                size -= told.length + 1
            }
        }
        val shown = kept.filter { it.first !in left }.joinToString("\n") { it.second }
        return if (left.isEmpty()) shown else "(${left.size} lines left out for want of room, still counted above)\n$shown"
    }

    @Synchronized
    fun clear() {
        lines.clear()
        sums.clear()
        stacks.clear()
        actions = 0
    }

    private companion object {
        const val ANSWERS_KEPT = 2_000
    }
}
