package app.melyxar.tv.probe

/** The innermost frames of a stack always kept: what was being done. */
private const val INNERMOST = 3

/** The share of a screen's time, in hundredths, under which a branch is not
 *  told. */
private const val TOLD_FROM = 3

/** What every stack of the main thread starts with, which says nothing. */
private val PLUMBING = listOf(
    "com.android.internal.os.", "java.lang.reflect.", "android.app.ActivityThread", "android.os.Looper", "android.os.Handler",
    "android.view.Choreographer",
)

private const val OURS = "app.melyxar."

/** The names of [stack] from the outside in, short: every frame of ours, the
 *  innermost ones, and of each run of anybody else's its two ends. Their
 *  lines are what the build's mapping finds the true names by, where it put
 *  several classes into one. */
internal fun shortened(stack: List<StackTraceElement>): List<String> {
    val outsideIn = stack.asReversed().dropWhile { frame -> PLUMBING.any(frame.className::startsWith) }
    return outsideIn.filterIndexed { at, frame ->
        frame.isOurs || at >= outsideIn.size - INNERMOST ||
            outsideIn.getOrNull(at - 1)?.isOurs != false || outsideIn.getOrNull(at + 1)?.isOurs != false
    }.map { it.short }
}

private val StackTraceElement.isOurs get() = className.startsWith(OURS)

private val StackTraceElement.short: String
    get() = "${className.removePrefix(OURS).removePrefix("androidx.compose.")}.$methodName:$lineNumber"

/**
 * Where the main thread was while it kept the screen waiting: its stacks
 * read over and over, laid over one another as a tree, each branch with the
 * milliseconds spent in it.
 */
internal class Stacks {
    private class Branch(val name: String) {
        var spent = 0
        val under = LinkedHashMap<String, Branch>()
    }

    private val root = Branch("")

    val spent: Int get() = root.spent

    /** Adds a stack the thread was in for [spent] ms, from the outside in. */
    fun add(stack: List<String>, spent: Int) {
        var here = root
        here.spent += spent
        stack.forEach { name ->
            here = here.under.getOrPut(name) { Branch(name) }
            here.spent += spent
        }
    }

    /** The tree, one line to each branching. */
    fun told(): String = buildString { tell(root, 0) }.trimEnd()

    private fun StringBuilder.tell(branch: Branch, depth: Int) {
        branch.under.values.filter { it.spent * 100 >= root.spent * TOLD_FROM }.sortedByDescending { it.spent }.forEach { first ->
            var last = first
            val names = StringBuilder(first.name)
            while (true) {
                last = last.under.values.singleOrNull()?.takeIf { it.spent == last.spent } ?: break
                names.append(" > ").append(last.name)
            }
            append(" ".repeat(depth)).append(first.spent).append("ms ").append(names).append('\n')
            tell(last, depth + 1)
        }
    }
}
