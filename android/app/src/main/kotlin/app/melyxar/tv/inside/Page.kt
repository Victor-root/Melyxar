package app.melyxar.tv.inside

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.melyxar.tv.look.CardGap
import app.melyxar.tv.look.Glide
import app.melyxar.tv.look.Gutter
import app.melyxar.tv.look.LeftToTheGlide
import app.melyxar.tv.look.glides
import kotlinx.coroutines.launch

/** The widest a page read line by line stands, in the middle of the
 *  screen. */
private val ReadingWidth = 820.dp

/** What stands in the middle of a page read line by line, as wide as such
 *  a page is. */
@Composable
fun ReadingColumn(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Box(modifier.fillMaxWidth().padding(horizontal = Gutter), contentAlignment = Alignment.TopCenter) {
        Column(Modifier.widthIn(max = ReadingWidth).fillMaxWidth()) { content() }
    }
}

/** Where the piece the remote is on stands once a page scrolls, as a share
 *  of the screen's height. */
private const val PAGE_STANDS_AT = 0.3f

/** Which parts of a page's head hold the remote. */
@Stable
class PageHead {
    private val holding = mutableStateMapOf<String, Unit>()

    val held: Boolean get() = holding.isNotEmpty()

    fun hold(part: String, holds: Boolean) {
        if (holds) holding[part] = Unit else holding.remove(part)
    }
}

/** Marks a part of a page's head, [part] naming it among the others. */
fun Modifier.head(page: PageHead, part: String): Modifier = onFocusChanged { page.hold(part, it.hasFocus) }

/** How many lines down its first visible one may be for a page to glide back
 *  to its top: from further down the list goes there its own way, which
 *  skips the most of it. */
private const val NEAR_THE_TOP = 2

/** Where a page laid out as a list stands. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun rememberPageList(): LazyListState = rememberLazyListState(KeptReady)

/** The same for a page laid out as a grid, back at its top once it is no
 *  longer the grid [of] the same thing. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun rememberPageGrid(of: Any? = null): LazyGridState = key(of) { rememberLazyGridState(KeptReady) }

/** A page laid out as a list, more of it than the screen shows staying laid
 *  out (see [PageRoom]). */
@Composable
fun PageColumn(list: LazyListState, bottom: Dp = 0.dp, modifier: Modifier = Modifier, content: LazyListScope.() -> Unit) {
    val room = checkNotNull(LocalPageRoom.current)
    LazyColumn(
        state = list,
        contentPadding = margins(room, bottom = bottom),
        modifier = modifier.fillMaxSize().reachesPast(room),
        content = content,
    )
}

/** The same for a page laid out as a grid, its lines [between] each other. */
@Composable
fun PageGrid(
    grid: LazyGridState,
    columns: GridCells,
    between: Dp,
    bottom: Dp = 40.dp,
    modifier: Modifier = Modifier,
    content: LazyGridScope.() -> Unit,
) {
    val room = checkNotNull(LocalPageRoom.current)
    LazyVerticalGrid(
        columns = columns,
        state = grid,
        contentPadding = margins(room, sides = Gutter, bottom = bottom),
        horizontalArrangement = Arrangement.spacedBy(CardGap),
        verticalArrangement = Arrangement.spacedBy(between),
        modifier = modifier.fillMaxSize().reachesPast(room),
        content = content,
    )
}

/**
 * How many of a page's [parts] are made so far: the first at once, and one
 * more with each frame from when the page [begins]. Made all together, they
 * held the television still for several. A page come back to is made whole,
 * as it must be to stand where it stood.
 */
@Composable
fun madeInTurn(parts: Int, begins: Boolean = true): Int {
    val memory = LocalFocusMemory.current
    var made by remember { mutableIntStateOf(if (memory.last == null) 1 else parts) }
    LaunchedEffect(begins) {
        while (begins && made < parts) {
            withFrameNanos {}
            made += 1
        }
    }
    return made
}

/**
 * A page that scrolls under the remote, the same on every screen: its head,
 * what fits on the first screen, stays shown whole from the top while the
 * remote is in it, and the page scrolls once the remote goes below it, each
 * piece then brought to the same height of the screen.
 *
 * A list that scrolls on its own inside the page says how itself, through
 * [LocalBringIntoViewSpec]: the page's scrolling is its [Glide]'s.
 */
@Composable
fun ScrollingPage(list: LazyListState, content: @Composable (PageHead) -> Unit) {
    val glide = remember(list) {
        Glide(
            list,
            above = { list.firstVisibleItemScrollOffset.takeIf { list.firstVisibleItemIndex == 0 } },
            below = {
                val shown = list.layoutInfo
                shown.visibleItemsInfo.lastOrNull()?.takeIf { it.index == shown.totalItemsCount - 1 }
                    ?.let { it.offset + it.size + shown.afterContentPadding - shown.viewportEndOffset }
            },
        )
    }
    ScrollingPage(glide, list, isNear = { list.firstVisibleItemIndex <= NEAR_THE_TOP }, jump = { list.animateScrollToItem(0) }, content)
}

/** The same for a page laid out as a grid. */
@Composable
fun ScrollingPage(grid: LazyGridState, content: @Composable (PageHead) -> Unit) {
    val glide = remember(grid) {
        Glide(
            grid,
            above = { grid.firstVisibleItemScrollOffset.takeIf { grid.firstVisibleItemIndex == 0 } },
            below = {
                val shown = grid.layoutInfo
                shown.visibleItemsInfo.lastOrNull()?.takeIf { it.index == shown.totalItemsCount - 1 }
                    ?.let { it.offset.y + it.size.height + shown.afterContentPadding - shown.viewportEndOffset }
            },
        )
    }
    ScrollingPage(
        glide,
        grid,
        isNear = {
            val first = grid.layoutInfo.visibleItemsInfo.firstOrNull { it.index == grid.firstVisibleItemIndex }
            (first?.row ?: 0) <= NEAR_THE_TOP
        },
        jump = { grid.animateScrollToItem(0) },
        content,
    )
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ScrollingPage(glide: Glide, page: ScrollableState, isNear: () -> Boolean, jump: suspend () -> Unit, content: @Composable (PageHead) -> Unit) {
    val head = remember { PageHead() }
    val held by remember { derivedStateOf { head.held } }
    val screen by rememberUpdatedState(LocalWindowInfo.current.containerSize.height)
    val goUp by rememberUpdatedState<suspend () -> Unit> { if (isNear()) glide.toTheTop(screen) else jump() }
    // Its own scope: the remote leaving the head on the way up sends the page
    // elsewhere, rather than stopping it there.
    val scope = rememberCoroutineScope()
    LaunchedEffect(held) {
        if (held) scope.launch { goUp() }
    }
    // How the key of more options brings the screen's own bar back.
    val pinned = LocalPinnedBar.current
    val here = LocalChrome.current.here
    DisposableEffect(pinned, here) {
        pinned.toTop[here] = { goUp() }
        onDispose { pinned.toTop.remove(here) }
    }
    val room = remember(page) { PageRoom() }
    val shown = LocalOnScreen.current
    LaunchedEffect(room, page) { room.drawsInTurn(page, shown) }
    CompositionLocalProvider(LocalBringIntoViewSpec provides LeftToTheGlide, LocalPageRoom provides room) {
        Box(Modifier.glides(glide, PAGE_STANDS_AT) { held }) { content(head) }
    }
}
