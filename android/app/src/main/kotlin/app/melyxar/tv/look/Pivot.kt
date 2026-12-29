package app.melyxar.tv.look

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalDensity

/** How a row laid out whole goes to the piece the remote comes to: softly,
 *  or in one frame drawn [Lighter]. A lazy one keeps its own pace, whatever
 *  it is asked. */
private val Softly: AnimationSpec<Float> = spring(stiffness = Spring.StiffnessMediumLow)
private val AtOnce: AnimationSpec<Float> = snap()

/**
 * Where a list in a window of its own scrolls the piece the remote comes to:
 * always [share] of the way down it, whatever page the window opened over.
 */
class Pivot(private val share: Float) : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float =
        offset - containerSize * share
}

/**
 * Where a row scrolls the piece the remote comes to: only as far as it takes
 * to show it whole, [margin] points from the edge, and not at all while it
 * is, so a row only moves once the remote reaches its end.
 */
class Nearest(private val margin: Float) : BringIntoViewSpec {
    @Suppress("OVERRIDE_DEPRECATION")
    override val scrollAnimationSpec: AnimationSpec<Float> get() = if (Lighter.on) AtOnce else Softly

    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float {
        val before = offset - margin
        val after = offset + size - (containerSize - margin)
        return when {
            before < 0f -> before
            after > 0f -> minOf(after, before)
            else -> 0f
        }
    }
}

/** How every row of the inside scrolls, keeping the page's margin. */
@Composable
fun rememberRowScrolling(): Nearest {
    val margin = with(LocalDensity.current) { Gutter.toPx() }
    return remember(margin) { Nearest(margin) }
}
