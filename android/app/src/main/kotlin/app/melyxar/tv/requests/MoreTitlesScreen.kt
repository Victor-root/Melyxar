package app.melyxar.tv.requests

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import app.melyxar.R
import app.melyxar.server.Api
import app.melyxar.server.Found
import app.melyxar.server.Refusal
import app.melyxar.server.popularTitles
import app.melyxar.server.titlesAlike
import app.melyxar.server.titlesListed
import app.melyxar.tv.inside.BarTitle
import app.melyxar.tv.inside.LocalFocusMemory
import app.melyxar.tv.inside.LocalSignedOut
import app.melyxar.tv.inside.PageGrid
import app.melyxar.tv.inside.RestoreFocus
import app.melyxar.tv.inside.ScrollingPage
import app.melyxar.tv.inside.TopBar
import app.melyxar.tv.inside.head
import app.melyxar.tv.inside.rememberPageGrid
import app.melyxar.tv.inside.rememberReaching
import app.melyxar.tv.inside.remembered
import app.melyxar.tv.look.Gutter
import app.melyxar.tv.look.Icons
import app.melyxar.tv.look.LocalServer
import app.melyxar.tv.look.PosterWidth
import java.io.IOException

/** How near the end of what is read the remote comes before the next page
 *  is read, in titles. */
private const val READ_AHEAD = 12

/** The longer list behind a row of the page of requests. */
sealed interface TitleList {
    /** Its name in the trail of screens. */
    val key: String

    data object Recommended : TitleList {
        override val key = "recommended"
    }

    data object Week : TitleList {
        override val key = "week"
    }

    data object Cinemas : TitleList {
        override val key = "cinemas"
    }

    data class Popular(val catalogue: String) : TitleList {
        override val key = "popular:$catalogue"
    }

    /** What goes with the title called [title]. */
    data class Alike(val catalogue: String, val tmdbId: String, val title: String) : TitleList {
        override val key = "alike:$catalogue:$tmdbId"
    }
}

private suspend fun Api.pageOf(list: TitleList, page: Int, language: String): List<Found> = when (list) {
    TitleList.Recommended -> titlesListed("recommended", page, language)
    TitleList.Week -> titlesListed("week", page, language)
    TitleList.Cinemas -> titlesListed("cinemas", page, language)
    is TitleList.Popular -> popularTitles(list.catalogue, page, language)
    is TitleList.Alike -> titlesAlike(list.catalogue, list.tmdbId, here = false, page, language)
}

@Composable
private fun NameOf(list: TitleList) = when (list) {
    TitleList.Recommended -> BarTitle(Icons.Star, stringResource(R.string.tv_requests_because_taste))
    TitleList.Week -> BarTitle(Icons.Flame, stringResource(R.string.tv_requests_week_all))
    TitleList.Cinemas -> BarTitle(Icons.Cinema, stringResource(R.string.tv_requests_in_cinemas))
    is TitleList.Popular -> BarTitle(catalogueIcon(list.catalogue), stringResource(R.string.tv_requests_suggested_popular))
    is TitleList.Alike -> BarTitle(catalogueIcon(list.catalogue), stringResource(R.string.tv_requests_alike_to, list.title))
}

/**
 * Many more titles of one row of the page of requests, a page at a time as
 * far as the provider goes, the next one read as the remote comes near the
 * end.
 */
@Composable
fun MoreTitlesScreen(list: TitleList) {
    val api = LocalServer.current
    val signedOut = LocalSignedOut.current
    val language = requestLanguage()
    val titles = remember { mutableStateListOf<Found>() }
    var page by remember { mutableIntStateOf(1) }
    var ended by remember { mutableStateOf(false) }
    var reading by remember { mutableStateOf(true) }
    val memory = LocalFocusMemory.current
    val first = remember { FocusRequester() }
    val grid = rememberPageGrid()
    LaunchedEffect(page) {
        reading = true
        try {
            val more = api.pageOf(list, page, language)
            val known = titles.map { it.key }.toSet()
            titles.addAll(more.filter { it.key !in known })
            ended = more.isEmpty()
        } catch (refused: Refusal) {
            if (refused.signedOut) signedOut()
            ended = true
        } catch (_: IOException) {
            ended = true
        }
        reading = false
    }
    // One page at a time: the next is asked once this one is in.
    val reach = rememberReaching(Unit, reading to ended) { at ->
        if (!reading && !ended && at >= titles.size - READ_AHEAD) {
            reading = true
            page += 1
        }
    }
    ScrollingPage(grid) { head ->
        PageGrid(grid, columns = GridCells.Adaptive(PosterWidth), between = 22.dp) {
            item(key = "top", span = { GridItemSpan(maxLineSpan) }) {
                Column(Modifier.head(head, "top")) {
                    TopBar(inset = Gutter) { NameOf(list) }
                    Spacer(Modifier.height(18.dp))
                }
            }
            itemsIndexed(titles, key = { _, one -> one.key }) { at, one ->
                TitleTile(
                    one,
                    Modifier
                        .remembered(memory, one.key)
                        .then(if (at == 0) Modifier.focusRequester(first) else Modifier)
                        .onFocusChanged { if (it.hasFocus) reach(at) },
                )
            }
        }
    }
    RestoreFocus(memory, first, ready = titles.isNotEmpty())
}
