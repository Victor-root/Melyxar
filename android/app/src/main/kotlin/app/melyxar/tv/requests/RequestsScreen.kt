package app.melyxar.tv.requests

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.melyxar.R
import app.melyxar.server.Found
import app.melyxar.server.TitleRequest
import app.melyxar.server.searchTitles
import app.melyxar.server.titlesListed
import app.melyxar.theme.Palette
import app.melyxar.tv.inside.ArrivalLoader
import app.melyxar.tv.inside.BarTitle
import app.melyxar.tv.inside.FocusMemory
import app.melyxar.tv.inside.Listen
import app.melyxar.tv.inside.Loaded
import app.melyxar.tv.inside.LocalChrome
import app.melyxar.tv.inside.LocalFocusMemory
import app.melyxar.tv.inside.PageColumn
import app.melyxar.tv.inside.Place
import app.melyxar.tv.inside.ReadingColumn
import app.melyxar.tv.inside.RestoreFocus
import app.melyxar.tv.inside.ScrollingPage
import app.melyxar.tv.inside.StandInForTheGone
import app.melyxar.tv.inside.TopBar
import app.melyxar.tv.inside.head
import app.melyxar.tv.inside.leadsTo
import app.melyxar.tv.inside.listensOnItsKey
import app.melyxar.tv.inside.madeInTurn
import app.melyxar.tv.inside.ready
import app.melyxar.tv.inside.rememberLoaded
import app.melyxar.tv.inside.rememberPageList
import app.melyxar.tv.inside.rememberVoice
import app.melyxar.tv.inside.remembered
import app.melyxar.tv.instantOf
import app.melyxar.tv.look.AccentButton
import app.melyxar.tv.look.GlassBar
import app.melyxar.tv.look.GlassTab
import app.melyxar.tv.look.Gutter
import app.melyxar.tv.look.Icons
import app.melyxar.tv.look.LocalPalette
import app.melyxar.tv.look.PlainButton
import app.melyxar.tv.look.TvField
import app.melyxar.tv.look.listLine
import java.text.DateFormat
import java.util.Date
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.debounce

/** How long typing rests before the provider is asked, as the web's page
 *  waits. */
private const val ASKED_AFTER_MS = 450L

private const val ASK = "ask"
private const val MINE = "mine"

/** How wide the field a title is looked up in may be. */
private val FieldWidest = 560.dp

/**
 * The requests, as the web's page of them: titles chosen for this account to
 * ask for, or looked up under what it types, and the requests it made, each
 * with what became of it. The banner runs up behind the bar, the tabs and the
 * field standing over it.
 */
@OptIn(FlowPreview::class)
@Composable
fun RequestsScreen() {
    val requests = LocalRequests.current
    var tab by rememberSaveable { mutableStateOf(ASK) }
    var tries by remember { mutableIntStateOf(0) }
    val words = rememberTextFieldState()
    val voice = rememberVoice { words.setTextAndPlaceCursorAtEnd(it) }
    var asked by rememberSaveable { mutableStateOf("") }
    LaunchedEffect(words) {
        snapshotFlow { words.text.toString().trim() }
            .debounce(ASKED_AFTER_MS)
            .collect { asked = it }
    }
    val memory = LocalFocusMemory.current
    val tabs = remember { FocusRequester() }
    val first = remember { FocusRequester() }
    val list = rememberPageList()
    val language = requestLanguage()
    val loaded = rememberLoaded("requests:showcase:$language", tries, followsRows = false) { requests.showcase(language) }.value
    // Told apart from the rest, which it would hold up: which films are out no
    // other way takes a question for each.
    val cinemas = rememberLoaded("requests:cinemas:$language", followsRows = false) { titlesListed("cinemas", 1, language) }.value.ready.orEmpty()
    val discovering = tab == ASK && asked.isEmpty()
    val leading = loaded.ready?.banner.orEmpty().filter { requests.asideOf(it.found) != true }
    val banner = discovering && leading.isNotEmpty()
    val made = madeInTurn(2, begins = loaded.ready != null)
    // Asked for from a title this account requested.
    LaunchedEffect(requests.mineWanted) {
        if (requests.mineWanted) {
            tab = MINE
            memory.pressed("tab/$MINE")
            withFrameNanos {}
            memory.requester("tab/$MINE").requestFocus()
            // Last: taken back, it ends what is under way here.
            requests.mineWanted = false
        }
    }
    ScrollingPage(list) { head ->
        PageColumn(list, bottom = 40.dp, modifier = Modifier.listensOnItsKey(voice)) {
            item("top") {
                Box(Modifier.head(head, "top")) {
                    if (banner) {
                        LeadingTitles(
                            leading,
                            memory,
                            first,
                            inSight = { list.firstVisibleItemIndex == 0 },
                            modifier = Modifier.leadsTo(up = tabs),
                        )
                    } else if (discovering && loaded is Loaded.Waiting) {
                        Box(Modifier.fillMaxWidth().height(LeadingHeight), contentAlignment = Alignment.Center) { ArrivalLoader() }
                    }
                    Column(if (banner) Modifier.shadedOver() else Modifier) {
                        TopBar { BarTitle(Icons.Request, stringResource(R.string.tv_requests)) }
                        Row(
                            modifier = Modifier
                                .padding(start = Gutter, end = Gutter, top = 16.dp, bottom = 18.dp)
                                .leadsTo(down = first.takeIf { banner }),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(16.dp),
                        ) {
                            Tabs(tab, onOpen = { tab = it }, memory, tabs)
                            if (tab == ASK) {
                                TvField(
                                    state = words,
                                    placeholder = stringResource(R.string.tv_requests_search_placeholder),
                                    onDone = {},
                                    modifier = Modifier.weight(1f, fill = false).widthIn(max = FieldWidest).remembered(memory, "field"),
                                )
                                Listen(voice)
                            }
                        }
                    }
                }
            }
            when {
                tab == MINE -> mine(requests.mine, memory)
                asked.isNotEmpty() -> item("found:$asked") { Found(asked, language, memory) }
                loaded is Loaded.Failed -> item("failed") { NotRead(memory, onRetry = { tries += 1 }) }
                made > 1 -> loaded.ready?.let { showcaseRows(it, cinemas, requests, memory) }
            }
        }
    }
    val gone = if (tab == MINE) requests.mine.orEmpty().filter { it.state != "accepted" }.map { "withdraw/${it.id}" } else emptyList()
    StandInForTheGone(memory, gone, orElse = "tab/$MINE")
    RestoreFocus(memory, first, ready = loaded !is Loaded.Waiting, orElse = tabs)
}

/** What there is to ask for, and the requests made. */
@Composable
private fun Tabs(tab: String, onOpen: (String) -> Unit, memory: FocusMemory, entry: FocusRequester) {
    val firstTab = remember { FocusRequester() }
    GlassBar(Modifier.focusRequester(entry).focusRestorer(firstTab)) {
        listOf(ASK to R.string.tv_requests_tab_ask, MINE to R.string.tv_requests_tab_mine).forEach { (name, said) ->
            GlassTab(
                stringResource(said),
                on = name == tab,
                onClick = { onOpen(name) },
                modifier = Modifier
                    .remembered(memory, "tab/$name")
                    .then(if (name == ASK) Modifier.focusRequester(firstTab) else Modifier),
            )
        }
    }
}

/** The ground coming down over the top of the banner, so that the name of the
 *  page reads over any picture. */
@Composable
private fun Modifier.shadedOver(): Modifier {
    val ground = LocalPalette.current.ground
    return drawWithCache {
        val shade = Brush.verticalGradient(0f to ground.copy(alpha = 0.72f), 0.5f to ground.copy(alpha = 0.42f), 1f to Color.Transparent)
        onDrawBehind { drawRect(shade) }
    }
}

/** Said in the place of the titles when they could not be read, with the way
 *  to ask again. */
@Composable
private fun NotRead(memory: FocusMemory, onRetry: () -> Unit) {
    ReadingColumn(Modifier.padding(top = 24.dp)) {
        Text(stringResource(R.string.tv_trouble), fontSize = 16.sp, color = LocalPalette.current.textSoft)
        PlainButton(stringResource(R.string.tv_retry), onRetry, Modifier.padding(top = 16.dp).remembered(memory, "retry"))
    }
}

/** What the words [asked] find. */
@Composable
private fun Found(asked: String, language: String, memory: FocusMemory) {
    val palette = LocalPalette.current
    val loaded = rememberLoaded("requests:search:$language:$asked") { searchTitles(asked, language) }.value
    val found = loaded.ready
    when {
        found != null && found.isEmpty() || loaded is Loaded.Failed -> ReadingColumn {
            Text(stringResource(R.string.tv_requests_nothing_found), fontSize = 16.sp, color = palette.textSoft)
        }
        found != null -> Titles("found", found, memory) {}
    }
}

/** The requests this account made, newest first. */
private fun LazyListScope.mine(mine: List<TitleRequest>?, memory: FocusMemory) {
    if (mine == null) {
        return
    }
    if (mine.isEmpty()) {
        item("none") {
            ReadingColumn {
                Text(
                    stringResource(R.string.tv_requests_none_yet),
                    fontSize = 16.sp,
                    color = LocalPalette.current.textSoft,
                    modifier = Modifier.padding(top = 10.dp),
                )
            }
        }
        return
    }
    items(mine, key = { it.id }) { request ->
        ReadingColumn { MyRequest(request, memory) }
    }
}

/** The colour a request's state wears. */
fun Palette.ofState(state: String): Color = when (state) {
    "pending" -> news
    "refused" -> trouble
    else -> ok
}

@Composable
private fun stateName(state: String): String = stringResource(
    when (state) {
        "pending" -> R.string.tv_requests_state_pending
        "accepted" -> R.string.tv_requests_state_accepted
        "refused" -> R.string.tv_requests_state_refused
        else -> R.string.tv_requests_state_added
    },
)

/** What a season is called, the one of what stands outside of them too. */
@Composable
fun seasonNamed(number: Int): String = if (number == 0) stringResource(R.string.tv_specials) else stringResource(R.string.tv_season, number)

/** The names of [seasons], one after the other. */
@Composable
fun seasonsNamed(seasons: List<Int>): String = seasons.map { seasonNamed(it) }.joinToString(", ")

/** One request, with what became of it: one that waits can be cancelled,
 *  one refused or added cleared from the list, one added opened. */
@Composable
private fun MyRequest(request: TitleRequest, memory: FocusMemory) {
    val chrome = LocalChrome.current
    val requests = LocalRequests.current
    val palette = LocalPalette.current
    val shape = RoundedCornerShape(8.dp)
    Row(
        modifier = Modifier
            .padding(top = 10.dp)
            .fillMaxWidth()
            .listLine { 0f }
            .padding(14.dp),
        horizontalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        Box(Modifier.size(72.dp, 108.dp).clip(shape)) { TitlePoster(request.poster, 72.dp) }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(
                listOfNotNull(request.title, request.year?.toString()).joinToString(" · "),
                fontSize = 17.sp,
                fontWeight = FontWeight.SemiBold,
                color = palette.text,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                StatePill(stateName(request.state), palette.ofState(request.state))
                Text(catalogueName(request.catalogue), fontSize = 13.sp, color = palette.textFaint)
                instantOf(request.createdAt)?.let { at ->
                    Text(DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(at)), fontSize = 13.sp, color = palette.textFaint)
                }
            }
            if (request.seasons.isNotEmpty()) {
                Text(seasonsNamed(request.seasons), fontSize = 14.sp, color = palette.textSoft)
            }
            if (request.note.isNotEmpty()) {
                Text(request.note, fontSize = 14.sp, fontStyle = FontStyle.Italic, color = palette.textSoft)
            }
            if (request.state == "refused" && request.answer.isNotEmpty()) {
                Text(stringResource(R.string.tv_requests_answer, request.answer), fontSize = 14.sp, color = palette.textSoft)
            }
            Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                val workId = request.workId
                if (request.state == "added" && workId != null) {
                    AccentButton(
                        stringResource(R.string.tv_requests_open),
                        onClick = { chrome.go(Place.Opened(workId)) },
                        modifier = Modifier.remembered(memory, "open/${request.id}"),
                        icon = null,
                    )
                }
                when (request.state) {
                    "pending" -> PlainButton(
                        stringResource(R.string.tv_requests_cancel),
                        onClick = { requests.withdraw(request.id) },
                        modifier = Modifier.remembered(memory, "withdraw/${request.id}"),
                    )
                    "refused", "added" -> PlainButton(
                        stringResource(R.string.tv_requests_clear),
                        onClick = { requests.withdraw(request.id) },
                        modifier = Modifier.remembered(memory, "withdraw/${request.id}"),
                    )
                }
            }
        }
    }
}
