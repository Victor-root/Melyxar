package app.melyxar.tv.look

import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.gestures.ScrollScope
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.KeyInputModifierNode
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.node.CompositionLocalConsumerModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.currentValueOf
import androidx.compose.ui.node.requireLayoutCoordinates
import androidx.compose.ui.platform.InspectorInfo
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.relocation.BringIntoViewModifierNode
import androidx.compose.ui.relocation.bringIntoView
import androidx.compose.ui.unit.toSize
import app.melyxar.tv.probe.Probe
import kotlin.math.abs
import kotlin.math.exp
import kotlinx.coroutines.Job
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.job
import kotlinx.coroutines.launch

/** How hard a page is pulled to where it goes, per second: most of the way is
 *  done in a sixth of a second, and it sets down over twice as long again. */
private const val PULL = 20f

/** How near its place a page is there, in pixels. */
private const val THERE = 0.5f

/** How much of the screen's height may be left to go for a key pressed again
 *  to be acted on: the next line is on the screen by then. */
private const val PRESS_WAITS_WITHIN = 0.2f

/** The same for a key held down, which moves on once the page has nearly
 *  caught up: a line at every repeat was ten screens a second. */
private const val HELD_WAITS_WITHIN = 0.1f

/** The keys that wait for their turn behind one that does. */
private val STEERING = setOf(Key.DirectionDown, Key.DirectionUp, Key.DirectionLeft, Key.DirectionRight, Key.DirectionCenter, Key.Enter)

/** How far above the screen the top of a page is taken to be until it shows,
 *  as a share of the screen's height. */
private const val UNSEEN_TOP = 0.6f

private const val NS_PER_SECOND = 1e9f

/**
 * What takes a page to the piece the remote comes to. It slows down all the
 * way in, and pressed again on its way it goes on from the speed it has.
 *
 * Ours rather than the lists' own, which heed neither the pace nor the place
 * asked of them: they go twice as fast, and stop dead as soon as the piece is
 * on the screen whole, which was seen as a jolt however many frames were
 * drawn.
 */
@Stable
class Glide(
    private val page: ScrollableState,
    /** How much of the page is above the screen, unknown until its top
     *  shows. */
    private val above: () -> Int?,
    /** How much of it is below, unknown until its end shows. */
    private val below: () -> Int?,
) {
    /** How far there is to go, asked again on every frame: what the page
     *  holds may change size on the way. */
    private var left: () -> Float? = { null }
    private var speed = 0f
    private var way: Job? = null
    private val waiting = ArrayDeque<() -> Unit>()
    private var reach = 0f

    /** Whether something waits for the page to come near its place. */
    val isAwaited: Boolean get() = waiting.isNotEmpty()

    /** How far the page still has to go, down when more than nothing. */
    val stillToGo: Float
        get() {
            val far = (if (way?.isActive == true) left() else null) ?: return 0f
            return if (far > 0f) minOf(far, below()?.toFloat() ?: far) else maxOf(far, above()?.let { -it.toFloat() } ?: far)
        }

    /** Goes until [left] is nothing or the page can scroll no further, from
     *  wherever it was already going. */
    suspend fun go(left: () -> Float?) {
        this.left = left
        way?.takeIf { it.isActive }?.let { return it.join() }
        try {
            page.scroll {
                way = currentCoroutineContext().job
                speed = 0f
                var before = withFrameNanos { it }
                var there = false
                while (!there) {
                    withFrameNanos { now ->
                        if (abs(stillToGo) <= reach) waiting.removeFirstOrNull()?.invoke()
                        there = step((now - before) / NS_PER_SECOND) && !isAwaited
                        before = now
                    }
                }
            }
        } finally {
            waiting.clear()
        }
    }

    /** Has [act] done once the page is [within] so many pixels of its place,
     *  after what already waits; not at all if it is sent elsewhere at once. */
    fun onceNear(within: Float, act: () -> Unit) {
        reach = within
        waiting += act
    }

    suspend fun toTheTop(screen: Int) = go { -(above()?.toFloat() ?: (screen * UNSEEN_TOP)) }

    /** Moves the page on by [seconds]; true once there is no further to go. */
    private fun ScrollScope.step(seconds: Float): Boolean {
        val far = stillToGo
        val near = abs(far) < THERE
        val move = if (near || Lighter.on) far else paceTo(far, speed, seconds).also { speed = it.speed }.move
        val moved = scrollBy(move)
        Probe.moved(down = true, moved)
        return abs(moved) < abs(move) - THERE || near
    }
}

/** How far to move, and the speed that leaves, per second. */
internal class Pace(val move: Float, val speed: Float)

/** What brings a page [far] from its place nearer to it over [seconds], as a
 *  spring that never swings past its rest, from the [speed] it goes at. */
internal fun paceTo(far: Float, speed: Float, seconds: Float): Pace {
    val fading = exp(-PULL * seconds)
    val drawn = PULL * far - speed
    return Pace(far - (far + drawn * seconds) * fading, (speed + PULL * drawn * seconds) * fading)
}

/** For the list a page is made of, whose scrolling is left to its [Glide]. */
object LeftToTheGlide : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float = 0f
}

/**
 * Has [glide] take the page this holds to the piece the remote comes to,
 * always to the same place, [share] of the way down the screen, as every
 * television interface does, rather than just inside the nearest edge, where
 * the eye would have to chase it. Nowhere while the piece is on the screen
 * whole, nor while [stays] says the remote is in a part of the page that is
 * shown whole.
 */
fun Modifier.glides(glide: Glide, share: Float, stays: () -> Boolean): Modifier = this then GlideElement(glide, share, stays)

private data class GlideElement(val glide: Glide, val share: Float, val stays: () -> Boolean) : ModifierNodeElement<GlideNode>() {
    override fun create() = GlideNode(glide, share, stays)

    override fun update(node: GlideNode) {
        node.glide = glide
        node.share = share
        node.stays = stays
    }

    override fun InspectorInfo.inspectableProperties() {
        name = "glides"
    }
}

/** Has the whole of this brought into view when the remote comes to a part of
 *  it, rather than that part alone. */
fun Modifier.broughtWhole(): Modifier = this then WholeElement

private object WholeElement : ModifierNodeElement<WholeNode>() {
    override fun create() = WholeNode()

    override fun update(node: WholeNode) = Unit

    override fun hashCode() = 0

    override fun equals(other: Any?) = other === this

    override fun InspectorInfo.inspectableProperties() {
        name = "broughtWhole"
    }
}

private class WholeNode : Modifier.Node(), BringIntoViewModifierNode {
    override suspend fun bringIntoView(childCoordinates: LayoutCoordinates, boundsProvider: () -> Rect?) =
        bringIntoView { if (isAttached) Rect(Offset.Zero, requireLayoutCoordinates().size.toSize()) else null }
}

private class GlideNode(var glide: Glide, var share: Float, var stays: () -> Boolean) :
    Modifier.Node(), BringIntoViewModifierNode, KeyInputModifierNode, CompositionLocalConsumerModifierNode {
    private var doneInTurn = false

    override suspend fun bringIntoView(childCoordinates: LayoutCoordinates, boundsProvider: () -> Rect?) {
        fun piece(): Rect? {
            if (!isAttached || !childCoordinates.isAttached) return null
            return boundsProvider()?.translate(requireLayoutCoordinates().localPositionOf(childCoordinates))
        }
        val screen = requireLayoutCoordinates().size.height
        piece()?.takeUnless { stays() }?.let {
            // Where it will stand once the page is where it is going.
            val top = it.top - glide.stillToGo
            if (top < 0f || top + it.height > screen) {
                coroutineScope.launch { glide.go { piece()?.let { now -> now.top - screen * share } } }
            }
        }
        bringIntoView(::piece)
    }

    /**
     * A key pressed again while the page is still far from where the last one
     * sent it waits for its turn, with all that is pressed after it. The line
     * it leads to is not laid out yet: the remote found but the first card
     * laid out there, at the other end of the line from its own column.
     */
    override fun onPreKeyEvent(event: KeyEvent): Boolean {
        if (doneInTurn || event.key !in STEERING) return false
        val pressed = event.nativeKeyEvent
        val screen = requireLayoutCoordinates().size.height
        val ahead = when (event.key) {
            Key.DirectionDown -> glide.stillToGo
            Key.DirectionUp -> -glide.stillToGo
            else -> 0f
        }
        return when {
            pressed.repeatCount > 0 -> glide.isAwaited || ahead > screen * HELD_WAITS_WITHIN
            glide.isAwaited || (event.type == KeyEventType.KeyDown && ahead > screen * PRESS_WAITS_WITHIN) -> {
                val view = currentValueOf(LocalView)
                glide.onceNear(screen * PRESS_WAITS_WITHIN) {
                    doneInTurn = true
                    try {
                        view.dispatchKeyEvent(pressed)
                    } finally {
                        doneInTurn = false
                    }
                }
                true
            }
            else -> false
        }
    }

    override fun onKeyEvent(event: KeyEvent): Boolean = false
}
