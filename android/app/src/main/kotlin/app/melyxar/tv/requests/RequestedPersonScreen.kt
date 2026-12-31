package app.melyxar.tv.requests

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import app.melyxar.R
import app.melyxar.server.Found
import app.melyxar.server.Person
import app.melyxar.server.Picture
import app.melyxar.server.somebody
import app.melyxar.tv.inside.AboutThem
import app.melyxar.tv.inside.FocusMemory
import app.melyxar.tv.inside.Loaded
import app.melyxar.tv.inside.LocalFocusMemory
import app.melyxar.tv.inside.PageColumn
import app.melyxar.tv.inside.RestoreFocus
import app.melyxar.tv.inside.RowHead
import app.melyxar.tv.inside.ScrollingPage
import app.melyxar.tv.inside.TopBar
import app.melyxar.tv.inside.Trouble
import app.melyxar.tv.inside.head
import app.melyxar.tv.inside.madeInTurn
import app.melyxar.tv.inside.ready
import app.melyxar.tv.inside.rememberLoaded
import app.melyxar.tv.inside.rememberPageList

/**
 * Somebody credited on a title that may not be here, read as the page of
 * somebody of the library: who they are, then everything they made, films
 * and series apart, each with where it stands.
 */
@Composable
fun RequestedPersonScreen(id: String) {
    var tries by remember { mutableIntStateOf(0) }
    val language = requestLanguage()
    val loaded = rememberLoaded("request-person:$language:$id", tries, followsRows = false) { somebody(id, language) }.value
    val memory = LocalFocusMemory.current
    val biography = remember { FocusRequester() }
    val top = remember { FocusRequester() }
    val list = rememberPageList()
    val made = madeInTurn(2, begins = loaded.ready != null)
    Box(Modifier.fillMaxSize()) {
        val them = loaded.ready
        when {
            them != null -> ScrollingPage(list) { head ->
                PageColumn(list, bottom = 40.dp) {
                    item("top") {
                        Column(Modifier.head(head, "top")) {
                            TopBar()
                            AboutThem(
                                Person(id, them.name, them.biography, them.bornOn, them.diedOn, them.birthplace, listOfNotNull(them.photo).map(::Picture)),
                                memory,
                                biography,
                                top,
                            )
                        }
                    }
                    if (made < 2) return@PageColumn
                    career("films", R.string.tv_person_films, them.works, memory)
                    career("series", R.string.tv_person_series, them.works, memory)
                }
            }
            loaded is Loaded.Failed -> Trouble(onRetry = { tries += 1 })
            else -> TopBar()
        }
    }
    RestoreFocus(memory, biography, ready = loaded.ready != null, orElse = top)
}

/** What they made of one [catalogue]. */
private fun LazyListScope.career(catalogue: String, name: Int, works: List<Found>, memory: FocusMemory) {
    val made = works.filter { it.catalogue == catalogue }
    if (made.isNotEmpty()) {
        item(catalogue) {
            Titles(catalogue, made, memory) { RowHead(stringResource(name), catalogueIcon(catalogue)) }
        }
    }
}
