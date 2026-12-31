package app.melyxar.tv.requests

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.melyxar.R
import app.melyxar.server.Because
import app.melyxar.server.Found
import app.melyxar.server.Picture
import app.melyxar.server.PutForward
import app.melyxar.tv.inside.Banner
import app.melyxar.tv.inside.BannerAcross
import app.melyxar.tv.inside.BannerTitle
import app.melyxar.tv.inside.FocusMemory
import app.melyxar.tv.inside.LocalChrome
import app.melyxar.tv.inside.LogoAcross
import app.melyxar.tv.inside.LogoTall
import app.melyxar.tv.inside.Place
import app.melyxar.tv.inside.TmdbMark
import app.melyxar.tv.inside.drawnInTurn
import app.melyxar.tv.inside.howLong
import app.melyxar.tv.inside.remembered
import app.melyxar.tv.look.Drawn
import app.melyxar.tv.look.Glyph
import app.melyxar.tv.look.Gutter
import app.melyxar.tv.look.Icons
import app.melyxar.tv.look.LocalPalette
import app.melyxar.tv.look.PillShape
import app.melyxar.tv.look.PlainButton
import app.melyxar.tv.look.RoundMark
import app.melyxar.tv.look.SectionGap
import app.melyxar.tv.look.ServerPicture
import app.melyxar.tv.look.WhereABandIsCut
import app.melyxar.tv.look.WindowShape
import app.melyxar.tv.look.broughtWhole
import app.melyxar.tv.trailer.TrailerButton
import app.melyxar.tv.trailer.trailerOfLinks

/** The height of the banner, taller than the home screen's by the line of
 *  the tabs and the field, which stand over it. */
val LeadingHeight = 470.dp

private val GemHeight = 345.dp

/** How wide the overview of a title put forward is written. */
private val WordsAcross = 470.dp

/** How many genres are named beside a title. */
private const val GENRES_NAMED = 2

/** What is drawn of a title put forward: its picture, and its logo. */
private fun drawnOf(title: PutForward): List<Drawn> =
    listOf(Drawn(listOfNotNull(title.backdrop).map(::Picture), BannerAcross), Drawn(listOfNotNull(title.logo).map(::Picture), LogoAcross))

/** The banner the page of requests opens on: titles chosen for this account,
 *  each with why it is there and the way to ask for it. */
@Composable
fun LeadingTitles(titles: List<PutForward>, memory: FocusMemory, first: FocusRequester, inSight: () -> Boolean, modifier: Modifier = Modifier) {
    val acts = rememberTitleActs()
    var asking by remember { mutableStateOf<Found?>(null) }
    Banner(titles, ::drawnOf, first, inSight, modifier, LeadingHeight, deep = true) { title, steps ->
        Column(
            Modifier.align(Alignment.BottomStart).padding(start = Gutter, bottom = 14.dp),
            verticalArrangement = Arrangement.spacedBy(9.dp),
        ) {
            Why(title.because)
            BannerTitle(title.found.title, listOfNotNull(title.logo).map(::Picture))
            Facts(title)
            Overview(title, lines = 3)
            Buttons(
                title,
                memory,
                under = "leading",
                first = first,
                onAsk = { asking = title.found },
                onNotWanted = { acts.putAside(title.found) },
                back = steps.back,
                on = steps.on,
            )
            ReleaseLine(title.found)
        }
    }
    asking?.let { AskSheet(it, onClose = { asking = null }) }
}

/** The gem: well rated and little known, on a panel of its own picture. */
@Composable
fun Gem(gem: PutForward, memory: FocusMemory) {
    val palette = LocalPalette.current
    val acts = rememberTitleActs()
    val focus = LocalFocusManager.current
    val first = remember { FocusRequester() }
    var asking by remember { mutableStateOf(false) }
    Box(
        Modifier
            .padding(start = Gutter, end = Gutter, bottom = SectionGap)
            .fillMaxWidth()
            .height(GemHeight)
            .broughtWhole()
            .drawnInTurn(weight = 3)
            .clip(WindowShape)
            .background(palette.surfaceRaised),
    ) {
        ServerPicture(
            listOfNotNull(gem.backdrop).map(::Picture),
            BannerAcross,
            Modifier.matchParentSize().drawWithCache {
                val words = Brush.horizontalGradient(
                    0f to palette.ground.copy(alpha = 0.94f),
                    0.42f to palette.ground.copy(alpha = 0.74f),
                    0.85f to Color.Transparent,
                )
                onDrawWithContent {
                    drawContent()
                    drawRect(words)
                }
            },
            alignment = WhereABandIsCut,
        )
        Box(Modifier.matchParentSize().border(1.dp, palette.border, WindowShape))
        Column(
            Modifier.align(Alignment.CenterStart).padding(horizontal = 28.dp),
            verticalArrangement = Arrangement.spacedBy(9.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Glyph(Icons.Star, palette.attention, 17.dp)
                Text(stringResource(R.string.tv_requests_gem), fontSize = 15.sp, fontWeight = FontWeight.SemiBold, color = palette.attention)
            }
            BannerTitle(gem.found.title, listOfNotNull(gem.logo).map(::Picture), Modifier.height(LogoTall))
            Facts(gem)
            Overview(gem, lines = 3)
            Text(
                gem.genre?.let { stringResource(R.string.tv_requests_gem_in, it) } ?: stringResource(R.string.tv_requests_gem_why),
                fontSize = 13.sp,
                color = palette.textSoft,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Buttons(
                gem,
                memory,
                under = "gem",
                first = first,
                onAsk = { asking = true },
                onNotWanted = {
                    // The whole panel goes, the remote on it.
                    if (!focus.moveFocus(FocusDirection.Down)) focus.moveFocus(FocusDirection.Up)
                    acts.putAside(gem.found)
                },
            )
            ReleaseLine(gem.found)
        }
    }
    if (asking) {
        AskSheet(gem.found, onClose = { asking = false })
    }
}

/** Why a title is there, with the poster of the one it comes from. */
@Composable
private fun Why(because: Because) {
    val palette = LocalPalette.current
    val poster = because.poster.isNotEmpty()
    val words = stringResource(becauseSaid(because.of))
    Row(
        Modifier
            .clip(PillShape)
            .background(palette.ground.copy(alpha = 0.72f))
            .border(1.dp, palette.accent.copy(alpha = 0.45f), PillShape)
            .padding(start = if (poster) 6.dp else 14.dp, end = 14.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        if (poster) {
            ServerPicture(because.poster, 20.dp, Modifier.size(20.dp, 30.dp).clip(RoundedCornerShape(topStart = 10.dp, bottomStart = 10.dp, topEnd = 4.dp, bottomEnd = 4.dp)))
        }
        Text(
            buildAnnotatedString {
                append(words)
                because.title?.let {
                    append(" ")
                    withStyle(SpanStyle(color = palette.text, fontWeight = FontWeight.SemiBold)) { append(it) }
                }
            },
            fontSize = 13.sp,
            color = palette.textSoft,
            maxLines = 1,
        )
    }
}

/** What is said of a title offered for this reason, before the title it
 *  comes from when there is one. */
fun becauseSaid(of: String): Int = when (of) {
    "watched" -> R.string.tv_requests_because_watched
    "favourite" -> R.string.tv_requests_because_favourite
    "taste" -> R.string.tv_requests_because_taste
    else -> R.string.tv_requests_suggested_popular
}

@Composable
private fun Facts(title: PutForward) {
    val facts = listOfNotNull(
        catalogueName(title.found.catalogue),
        title.found.year?.toString(),
        title.runtimeMinutes?.takeIf { it > 0 }?.let { howLong(it) },
    ) + title.genres.take(GENRES_NAMED)
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        title.rating?.takeIf { it > 0 }?.let { TmdbMark(it) }
        Text(facts.joinToString(" · "), fontSize = 14.sp, color = LocalPalette.current.textSoft, maxLines = 1)
    }
}

@Composable
private fun Overview(title: PutForward, lines: Int) {
    title.found.overview?.let {
        Text(
            it,
            fontSize = 14.5.sp,
            lineHeight = 21.sp,
            color = LocalPalette.current.textSoft,
            maxLines = lines,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.widthIn(max = WordsAcross),
        )
    }
}

/** Asking for the title, its trailer, its page, and putting it aside. [back]
 *  goes to the first of them and [on] to the last. */
@Composable
private fun Buttons(
    title: PutForward,
    memory: FocusMemory,
    under: String,
    first: FocusRequester,
    onAsk: () -> Unit,
    onNotWanted: () -> Unit,
    back: Modifier = Modifier,
    on: Modifier = Modifier,
) {
    val chrome = LocalChrome.current
    val found = title.found
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        modifier = Modifier.padding(top = 4.dp).focusRestorer(first),
    ) {
        StandingButtons(found, memory, under, first, onAsk, modifier = back)
        trailerOfLinks(title.trailers)?.let { TrailerButton(it, found.title, Modifier.remembered(memory, "$under/trailer")) }
        PlainButton(
            stringResource(R.string.tv_open),
            onClick = { chrome.go(Place.RequestedTitle(found.catalogue, found.tmdbId)) },
            modifier = Modifier.remembered(memory, "$under/open"),
            icon = Icons.Info,
        )
        RoundMark(
            Icons.EyeOff,
            label = stringResource(R.string.tv_requests_not_wanted),
            on = false,
            onClick = onNotWanted,
            modifier = Modifier.remembered(memory, "$under/aside").then(on),
        )
    }
}
