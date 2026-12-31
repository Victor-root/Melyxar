package app.melyxar.tv.requests

import androidx.compose.foundation.focusable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.melyxar.R
import app.melyxar.server.Picture
import app.melyxar.server.Reason
import app.melyxar.server.Release
import app.melyxar.server.TitlePage
import app.melyxar.tv.inside.FocusMemory
import app.melyxar.tv.inside.remembered
import app.melyxar.tv.look.CardGap
import app.melyxar.tv.look.Glyph
import app.melyxar.tv.look.Gutter
import app.melyxar.tv.look.Icons
import app.melyxar.tv.look.LocalPalette
import app.melyxar.tv.look.SectionGap
import app.melyxar.tv.look.ServerPicture
import app.melyxar.tv.look.listLine
import app.melyxar.tv.look.litBy
import java.util.Locale

/** Why a title should please this account, and where it is out, side by side.
 *  Each takes the remote in turn, so the page reaches them. */
@Composable
fun WhyAndWhere(page: TitlePage, memory: FocusMemory) {
    Row(
        Modifier.padding(start = Gutter, end = Gutter, bottom = SectionGap).fillMaxWidth().height(IntrinsicSize.Max),
        horizontalArrangement = Arrangement.spacedBy(CardGap),
    ) {
        if (page.reasons.isNotEmpty()) {
            Panel(Icons.Star, stringResource(R.string.tv_requests_why), null, Modifier.weight(1f).remembered(memory, "why")) {
                page.reasons.forEach { Because(it) }
            }
        }
        page.release?.let { release ->
            val country = Locale.Builder().setRegion(release.country).build().displayCountry
            Panel(Icons.Playback, stringResource(R.string.tv_requests_release_where), country, Modifier.weight(1f).remembered(memory, "where")) {
                // The ways it is out say the rest.
                if (release.stage != "out") ReleaseLine(page.found)
                WaysOut(release)
            }
        }
    }
}

@Composable
private fun Panel(icon: ImageVector, title: String, aside: String?, modifier: Modifier, lines: @Composable ColumnScope.() -> Unit) {
    val palette = LocalPalette.current
    val interaction = remember { MutableInteractionSource() }
    val lit by litBy(interaction)
    Column(
        modifier.fillMaxHeight().listLine { lit }.focusable(interactionSource = interaction).padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Glyph(icon, palette.accentBright, 20.dp)
            Text(title, fontSize = 17.sp, fontWeight = FontWeight.SemiBold, color = palette.text, modifier = Modifier.weight(1f))
            aside?.let { Text(it, fontSize = 13.sp, color = palette.textFaint) }
        }
        lines()
    }
}

/** One line of a panel: what it is about, and what is known of it. */
@Composable
private fun Known(title: String, detail: String, off: Boolean = false, mark: @Composable () -> Unit) {
    val palette = LocalPalette.current
    Row(
        Modifier.alpha(if (off) 0.55f else 1f),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(32.dp, 40.dp), contentAlignment = Alignment.Center) { mark() }
        Column {
            Text(title, fontSize = 14.5.sp, lineHeight = 19.sp, fontWeight = FontWeight.SemiBold, color = palette.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(detail, fontSize = 13.sp, lineHeight = 18.sp, color = palette.textSoft, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
private fun KnownGlyph(icon: ImageVector) = Glyph(icon, LocalPalette.current.textSoft, 20.dp)

@Composable
private fun Because(reason: Reason) {
    if (reason.by == "genres") {
        Known(reason.names.joinToString(", "), stringResource(R.string.tv_requests_why_genres)) { KnownGlyph(Icons.Heart) }
        return
    }
    Known(
        stringResource(if (reason.by == "director") R.string.tv_requests_why_director else R.string.tv_requests_why_actor, reason.name),
        pluralStringResource(R.plurals.tv_requests_why_met, reason.titles, reason.titles, reason.lastTitle),
    ) { Seed(reason.poster) }
}

@Composable
private fun Seed(poster: List<Picture>) {
    if (poster.isEmpty()) {
        KnownGlyph(Icons.People)
    } else {
        ServerPicture(poster, 27.dp, Modifier.size(27.dp, 40.dp).clip(RoundedCornerShape(4.dp)))
    }
}

/** Every way a title can be had, those nobody knows of said as such: a disc
 *  nobody wrote down may well be sold. */
@Composable
private fun ColumnScope.WaysOut(release: Release) {
    val disc = if (release.onDisc) stringResource(R.string.tv_requests_out) else ""
    listOf(
        Triple(Icons.Playback, R.string.tv_requests_way_streaming, release.streaming.joinToString(", ")),
        Triple(Icons.Basket, R.string.tv_requests_way_on_demand, release.onDemand.joinToString(", ")),
        Triple(Icons.Disc, R.string.tv_requests_out_on_disc, disc),
    ).forEach { (icon, name, by) ->
        Known(stringResource(name), by.ifEmpty { stringResource(R.string.tv_requests_release_unknown) }, off = by.isEmpty()) { KnownGlyph(icon) }
    }
    Spacer(Modifier.weight(1f))
    ReleaseSource()
}
