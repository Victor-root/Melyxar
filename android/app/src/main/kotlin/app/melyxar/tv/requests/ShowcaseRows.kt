package app.melyxar.tv.requests

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import app.melyxar.R
import app.melyxar.server.FamiliarFace
import app.melyxar.server.Found
import app.melyxar.server.OfferedRow
import app.melyxar.server.Picture
import app.melyxar.server.Showcase
import app.melyxar.theme.MelyxarDisplay
import app.melyxar.tv.inside.CardRow
import app.melyxar.tv.inside.FocusMemory
import app.melyxar.tv.inside.LocalChrome
import app.melyxar.tv.inside.Place
import app.melyxar.tv.inside.RowHead
import app.melyxar.tv.inside.StandInForTheGone
import app.melyxar.tv.inside.remembered
import app.melyxar.tv.look.CardShape
import app.melyxar.tv.look.Glyph
import app.melyxar.tv.look.Gutter
import app.melyxar.tv.look.Icons
import app.melyxar.tv.look.LocalPalette
import app.melyxar.tv.look.PosterWidth
import app.melyxar.tv.look.ServerPicture
import app.melyxar.tv.look.broughtWhole
import app.melyxar.tv.look.grows
import app.melyxar.tv.look.litBy
import app.melyxar.tv.look.rim

/** The room a figure of the top ten takes on the left of its poster, and how
 *  tall it is written, both for a poster of the usual width. */
private val FigureRoom = PosterWidth * 0.42f
private const val FIGURE_TALL = 1.12f

private val FaceAcross = 430.dp

/** What a row of titles holds: a title, at its [Title.place] where that is the
 *  point, somebody the titles are of, or the way to many more. */
private sealed interface OnShelf {
    data class Title(val found: Found, val place: Int?) : OnShelf

    data class Face(val face: FamiliarFace) : OnShelf

    data object More : OnShelf
}

/** The rows of the page of requests before anything is typed, in the order of
 *  the web's page. [cinemas] comes on its own, later. */
fun LazyListScope.showcaseRows(showcase: Showcase, cinemas: List<Found>, requests: Requests, memory: FocusMemory) {
    val rows = showcase.rows.filter { requests.offered(it.items).isNotEmpty() }
    rows.firstOrNull()?.let { item(rowKey(it)) { Offered(it, memory) } }
    val unfinished = showcase.unfinished.filter { requests.asideOf(it.missing) != true }
    if (unfinished.isNotEmpty()) {
        item("unfinished") {
            CardRow(
                stringResource(R.string.tv_requests_unfinished),
                Icons.Queue,
                unfinished,
                key = { it.missing.key },
            ) { Unfinished(it, memory) }
        }
    }
    if (showcase.week.isNotEmpty()) {
        item("week") {
            Titles("week", showcase.week, memory, more = TitleList.Week, ranked = true) {
                RowHead(stringResource(R.string.tv_requests_week), Icons.Flame)
            }
        }
    }
    showcase.face?.takeIf { requests.offered(it.items).isNotEmpty() }?.let { face ->
        item("face") {
            Titles("face", requests.offered(face.items), memory, mayPutAside = true, face = face) {
                RowHead(stringResource(R.string.tv_requests_face), Icons.People)
            }
        }
    }
    rows.drop(1).forEach { row -> item(rowKey(row)) { Offered(row, memory) } }
    showcase.gem?.takeIf { requests.asideOf(it.found) != true }?.let { gem -> item("gem") { Gem(gem, memory) } }
    requests.offered(cinemas).takeIf { it.isNotEmpty() }?.let { films ->
        item("cinemas") {
            Titles("cinemas", films, memory, mayPutAside = true, more = TitleList.Cinemas) {
                RowHead(stringResource(R.string.tv_requests_in_cinemas), Icons.Cinema)
                Text(
                    stringResource(R.string.tv_requests_in_cinemas_why),
                    fontSize = 13.5.sp,
                    color = LocalPalette.current.textSoft,
                    modifier = Modifier.padding(start = Gutter),
                )
            }
        }
    }
    item("source") { ReleaseSource(Modifier.padding(start = Gutter)) }
}

/** Who says where titles are out, whom their terms ask to be named. */
@Composable
fun ReleaseSource(modifier: Modifier = Modifier) {
    Text(stringResource(R.string.tv_requests_release_source), fontSize = 12.sp, color = LocalPalette.current.textFaint, modifier = modifier)
}

private fun rowKey(row: OfferedRow) = "row/${row.because.of}/${row.catalogue}/${row.because.tmdbId}"

/** A row offered for one reason: all this account likes, one title of it, or
 *  what everybody looks at. */
@Composable
private fun Offered(row: OfferedRow, memory: FocusMemory) {
    val because = row.because
    val title = because.title
    val catalogue = because.catalogue
    val id = because.tmdbId
    val seed = title != null && catalogue != null && id != null
    Titles(
        rowKey(row),
        LocalRequests.current.offered(row.items),
        memory,
        mayPutAside = true,
        more = when {
            title != null && catalogue != null && id != null -> TitleList.Alike(catalogue, id, title)
            because.of == "taste" -> TitleList.Recommended
            else -> TitleList.Popular(row.catalogue)
        },
    ) {
        when {
            seed -> SeedHead(because.poster, stringResource(becauseSaid(because.of)), title.orEmpty())
            because.of == "taste" -> RowHead(stringResource(R.string.tv_requests_because_taste), Icons.Star)
            else -> RowHead(stringResource(R.string.tv_requests_suggested_popular), catalogueIcon(row.catalogue))
        }
    }
}

fun catalogueIcon(catalogue: String): ImageVector = if (catalogue == "series") Icons.Series else Icons.Film

/** The heading of a row that comes from a title: its poster, then why above
 *  its name. */
@Composable
private fun SeedHead(poster: List<Picture>, above: String, title: String) {
    val palette = LocalPalette.current
    Row(
        Modifier.padding(start = Gutter, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (poster.isNotEmpty()) {
            ServerPicture(poster, 32.dp, Modifier.size(32.dp, 48.dp).clip(RoundedCornerShape(6.dp)))
        }
        Column {
            Text(above, fontSize = 13.5.sp, lineHeight = 17.sp, color = palette.textSoft)
            Text(title, fontSize = 21.sp, lineHeight = 26.sp, fontWeight = FontWeight.SemiBold, letterSpacing = (-0.01).em, color = palette.text)
        }
    }
}

/** A row of [titles] under its [head], ending on the way to [more] when there
 *  is one, and led by the [face] they are of when they are somebody's. */
@Composable
fun Titles(
    key: String,
    titles: List<Found>,
    memory: FocusMemory,
    mayPutAside: Boolean = false,
    more: TitleList? = null,
    ranked: Boolean = false,
    face: FamiliarFace? = null,
    head: @Composable () -> Unit,
) {
    val chrome = LocalChrome.current
    val shelf = listOfNotNull(face?.let(OnShelf::Face)) +
        titles.mapIndexed { at, one -> OnShelf.Title(one, (at + 1).takeIf { ranked }) } +
        listOfNotNull(OnShelf.More.takeIf { more != null })
    fun named(one: OnShelf) = when (one) {
        is OnShelf.Title -> one.found.key
        is OnShelf.Face -> "face"
        OnShelf.More -> "more"
    }
    StandInForTheGone(memory, shelf.map { "$key/${named(it)}" })
    Column {
        head()
        CardRow(null, null, shelf, key = ::named) { one ->
            val here = Modifier.remembered(memory, "$key/${named(one)}")
            when (one) {
                is OnShelf.Title -> if (one.place == null) {
                    TitleTile(one.found, here, mayPutAside)
                } else {
                    Box(Modifier.broughtWhole()) {
                        Figure(one.place)
                        TitleTile(one.found, here.padding(start = FigureRoom))
                    }
                }
                is OnShelf.Face -> FaceCard(one.face, here)
                OnShelf.More -> MoreTile(onClick = { more?.let { chrome.go(Place.MoreTitles(it)) } }, modifier = here)
            }
        }
    }
}

/** A place in the top ten, its figure outlined behind the poster and standing
 *  on its foot. */
@Composable
private fun Figure(place: Int) {
    val palette = LocalPalette.current
    val measurer = rememberTextMeasurer(cacheSize = 1)
    val fill = palette.surfaceHover
    val edge = palette.text.copy(alpha = 0.52f).compositeOver(palette.ground)
    val style = TextStyle(
        fontFamily = MelyxarDisplay,
        fontWeight = FontWeight.Bold,
        fontSize = (PosterWidth.value * FIGURE_TALL).sp,
        letterSpacing = (-0.09).em,
    )
    Spacer(
        Modifier.size(PosterWidth + FigureRoom, PosterWidth * 3 / 2).drawWithCache {
            val written = measurer.measure("$place", style, softWrap = false)
            val at = Offset(2.dp.toPx(), size.height - 2.dp.toPx() - written.firstBaseline)
            val outline = Stroke(4.dp.toPx(), join = StrokeJoin.Round)
            onDrawBehind {
                drawText(written, edge, at, drawStyle = outline)
                drawText(written, fill, at, drawStyle = Fill)
            }
        },
    )
}

/** Somebody met in many titles watched, as wide as three posters: their photo
 *  and how they are known. Pressed, all they made. */
@Composable
private fun FaceCard(face: FamiliarFace, modifier: Modifier) {
    val chrome = LocalChrome.current
    val palette = LocalPalette.current
    val interaction = remember { MutableInteractionSource() }
    val lit by litBy(interaction)
    Box(
        modifier
            .size(FaceAcross, PosterWidth * 3 / 2)
            .grows({ lit }, 1.03f)
            .clip(CardShape)
            .background(palette.surfaceRaised)
            .rim(CardShape, palette.border, 1.dp) { 1f - lit }
            .rim(CardShape, palette.accentBright, 2.dp) { lit }
            .clickable(interaction, indication = null, onClick = { chrome.go(Place.RequestedPerson(face.id)) }),
    ) {
        ServerPicture(
            listOfNotNull(face.photo).map(::Picture),
            PosterWidth * 1.2f,
            Modifier
                .align(Alignment.CenterEnd)
                .fillMaxHeight()
                .aspectRatio(0.8f)
                .drawWithCache {
                    val fade = Brush.horizontalGradient(0f to palette.surfaceRaised, 0.55f to Color.Transparent)
                    onDrawWithContent {
                        drawContent()
                        drawRect(fade)
                    }
                },
            alignment = Alignment.TopCenter,
        )
        Column(
            Modifier.align(Alignment.CenterStart).padding(start = 20.dp).width(FaceAcross * 0.6f),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                face.name,
                fontSize = 25.sp,
                lineHeight = 28.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = (-0.02).em,
                color = palette.text,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                stringResource(R.string.tv_requests_face_met, face.titles, face.lastTitle),
                fontSize = 13.5.sp,
                lineHeight = 19.sp,
                color = palette.textSoft,
                maxLines = 4,
                overflow = TextOverflow.Ellipsis,
            )
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(stringResource(R.string.tv_requests_face_all), fontSize = 14.sp, fontWeight = FontWeight.SemiBold, color = palette.accentBright)
                Glyph(Icons.ChevronRight, palette.accentBright, 16.dp)
            }
        }
    }
}
