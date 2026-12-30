package app.melyxar.tv.inside

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.lazy.layout.LazyLayoutCacheWindow
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.UnplacedAwareModifierNode
import androidx.compose.ui.node.invalidateDraw
import androidx.compose.ui.node.requireLayoutCoordinates
import androidx.compose.ui.platform.InspectorInfo
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.withTimeoutOrNull

/** How far past the top and the foot of the screen a page is laid out, as a
 *  share of the screen: what it goes in four frames at its fastest. Each
 *  piece laid out costs every frame of the page moving, so no further. */
private const val PAST_THE_SCREEN = 0.3f

/** How much of a page is kept composed beyond that, as shares of all that is
 *  laid out: made while nothing moves, rather than as it is laid out. */
@OptIn(ExperimentalFoundationApi::class)
internal val KeptReady = LazyLayoutCacheWindow(aheadFraction = 0.65f, behindFraction = 1.2f)

/** How long a page rests before what waits off its screen is drawn: what the
 *  remote lit is done lighting, and a page just opened has its pictures. */
private const val RESTS_FOR_MS = 350L

/** How many frames apart the pieces that wait are drawn. */
private const val FRAMES_APART = 2

/** How much is drawn in a frame of the page moving, in cards. */
private const val AT_ONCE = 3

/** How near the screen a piece is drawn without waiting any longer, as a
 *  share of the screen: as far as a page goes in a frame at its fastest. */
private const val NEARLY_IN = 0.09f

/**
 * What a page has laid out past its screen, on both sides, so that a row is
 * drawn over the few frames before it comes in. A piece off the page loses
 * its drawing, down to the pictures its cards are kept as: a row scrolled
 * back in was drawn anew, whole, in the one frame that brought it.
 *
 * A piece laid out off the screen while the page moves, or before it has
 * rested, waits for its turn: a few are drawn with each frame the page moves
 * by, those about to come in whatever happens, and the rest one after the
 * other once the page rests.
 */
@Stable
class PageRoom {
    private val waiting = ArrayList<InTurnNode>()
    private var rested = false

    /** Whether the page has rested since it was shown. Until then it is laid
     *  out no further than its screen, which has enough to do. */
    private var opened by mutableStateOf(false)

    /** The screen's height, in pixels. */
    internal var screen = 0

    /** How far past each edge of the screen the page is laid out. */
    internal val past: Int get() = if (opened) (screen * PAST_THE_SCREEN).toInt() else 0

    internal fun lets(piece: InTurnNode): Boolean {
        if (rested || isComing(piece)) return true
        if (piece !in waiting) waiting += piece
        return false
    }

    internal fun forget(piece: InTurnNode) {
        waiting -= piece
    }

    /** Draws what waits in its turn, as [page] moves then as it rests, while
     *  it is the one [shown]. */
    suspend fun drawsInTurn(page: ScrollableState, shown: State<Boolean>) =
        snapshotFlow { shown.value to page.isScrollInProgress }.collectLatest { (shows, moving) ->
            rested = false
            if (!shows) {
                opened = false
                return@collectLatest
            }
            if (moving) drawsWithEachFrame(AT_ONCE)
            withTimeoutOrNull(RESTS_FOR_MS) { drawsWithEachFrame(0) }
            if (!opened) {
                opened = true
                // Laid out in this frame, and what is new of it then waits.
                withFrameNanos {}
            }
            while (waiting.isNotEmpty()) {
                draw(waiting.firstOrNull(::isComing) ?: waiting.first())
                repeat(FRAMES_APART) { withFrameNanos {} }
            }
            rested = true
        }

    /** Draws what is about to come in, and of the rest as much as makes
     *  [atOnce] cards in all. */
    private suspend fun drawsWithEachFrame(atOnce: Int): Nothing {
        while (true) {
            withFrameNanos {
                val (coming, others) = waiting.partition(::isComing)
                coming.forEach(::draw)
                var drawn = coming.sumOf { it.weight }
                for (piece in others) {
                    if (drawn >= atOnce) break
                    draw(piece)
                    drawn += piece.weight
                }
            }
        }
    }

    private fun isComing(piece: InTurnNode) = piece.isWithin(screen, screen * NEARLY_IN)

    private fun draw(piece: InTurnNode) {
        waiting -= piece
        piece.drawNow()
    }
}

/** The room of the page a piece is part of, if it is part of one. */
val LocalPageRoom = staticCompositionLocalOf<PageRoom?> { null }

/** The page's own margins, with its [room] past the top and the foot of the
 *  screen: where a list says it stands is told from under its margin, so from
 *  the top of the screen still. */
@Composable
internal fun margins(room: PageRoom, sides: Dp = 0.dp, bottom: Dp = 0.dp): PaddingValues {
    room.screen = LocalWindowInfo.current.containerSize.height
    val density = LocalDensity.current
    return remember(room, density, sides, bottom) { Margins(room, density, sides, bottom) }
}

/** Read as the page is laid out, so that its room does not compose it again. */
private class Margins(private val room: PageRoom, private val density: Density, private val sides: Dp, private val bottom: Dp) : PaddingValues {
    private val past: Dp get() = with(density) { room.past.toDp() }

    override fun calculateLeftPadding(layoutDirection: LayoutDirection) = sides
    override fun calculateRightPadding(layoutDirection: LayoutDirection) = sides
    override fun calculateTopPadding() = past
    override fun calculateBottomPadding() = past + bottom
}

/** Lays the page out past the top and the foot of the screen by its [room]. */
internal fun Modifier.reachesPast(room: PageRoom): Modifier = layout { measurable, constraints ->
    val height = constraints.maxHeight + 2 * room.past
    val page = measurable.measure(constraints.copy(minHeight = height, maxHeight = height))
    layout(page.width, constraints.maxHeight) { page.place(0, -room.past) }
}

/** A piece of a page heavy enough to be drawn in its turn, as much as
 *  [weight] cards are. */
@Composable
fun Modifier.drawnInTurn(weight: Int = 1): Modifier = LocalPageRoom.current?.let { this then InTurnElement(it, weight) } ?: this

private data class InTurnElement(val room: PageRoom, val weight: Int) : ModifierNodeElement<InTurnNode>() {
    override fun create() = InTurnNode(room, weight)

    override fun update(node: InTurnNode) {
        node.room = room
        node.weight = weight
    }

    override fun InspectorInfo.inspectableProperties() {
        name = "drawnInTurn"
    }
}

internal class InTurnNode(var room: PageRoom, var weight: Int) : Modifier.Node(), DrawModifierNode, UnplacedAwareModifierNode {
    private var drawn = false

    /** Whether any of it stands within so many pixels of the screen. */
    fun isWithin(screen: Int, within: Float): Boolean {
        val piece = requireLayoutCoordinates()
        val top = piece.positionInWindow().y
        return top < screen + within && top + piece.size.height > -within
    }

    fun drawNow() {
        drawn = true
        invalidateDraw()
    }

    override fun ContentDrawScope.draw() {
        if (!drawn) drawn = room.lets(this@InTurnNode)
        if (drawn) drawContent()
    }

    override fun onUnplaced() {
        drawn = false
        room.forget(this)
    }

    override fun onDetach() = onUnplaced()
}
