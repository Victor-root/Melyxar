package app.melyxar.tv.requests

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.melyxar.R
import app.melyxar.server.SagaStep
import app.melyxar.server.UnfinishedTitle
import app.melyxar.tv.inside.FocusMemory
import app.melyxar.tv.inside.LocalChrome
import app.melyxar.tv.inside.Place
import app.melyxar.tv.inside.remembered
import app.melyxar.tv.inside.screenWidth
import app.melyxar.tv.look.CardGap
import app.melyxar.tv.look.Glyph
import app.melyxar.tv.look.Gutter
import app.melyxar.tv.look.Icons
import app.melyxar.tv.look.LocalPalette
import app.melyxar.tv.look.RoundMark
import app.melyxar.tv.look.WindowShape
import app.melyxar.tv.look.broughtWhole
import app.melyxar.tv.look.rim

private val StepAcross = 64.dp
private val StepShape = RoundedCornerShape(8.dp)

/**
 * A saga or a series this account is in the middle of, half as wide as the
 * page: what was watched, ticked, then what is missing, ringed in the accent,
 * and the button that asks for it.
 */
@Composable
fun Unfinished(one: UnfinishedTitle, memory: FocusMemory) {
    val palette = LocalPalette.current
    val chrome = LocalChrome.current
    val acts = rememberTitleActs()
    val first = remember { FocusRequester() }
    val missing = one.missing
    val season = one.missingSeason
    val under = "unfinished/${missing.key}"
    Row(
        Modifier
            .width((screenWidth() - Gutter * 2 - CardGap) / 2)
            .broughtWhole()
            .clip(WindowShape)
            .background(palette.surfaceRaised.copy(alpha = 0.72f))
            .rim(WindowShape, palette.border, 1.dp)
            .padding(18.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) { one.steps.forEach { Step(it) } }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(one.name, fontSize = 17.sp, lineHeight = 21.sp, fontWeight = FontWeight.SemiBold, color = palette.text, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(
                season?.let { stringResource(R.string.tv_requests_unfinished_season, it) } ?: stringResource(R.string.tv_requests_unfinished_film, missing.title),
                fontSize = 13.5.sp,
                lineHeight = 18.sp,
                color = palette.textSoft,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            // Of a series, where the whole of it is out says nothing of this
            // season.
            if (season == null) ReleaseLine(missing)
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.padding(top = 4.dp).focusRestorer(first),
            ) {
                StandingButtons(
                    // The seasons held say nothing of the one missing.
                    if (season == null) missing else missing.copy(held = null),
                    memory,
                    under,
                    first,
                    onAsk = { acts.ask(missing, listOfNotNull(season)) },
                    brief = true,
                )
                RoundMark(
                    Icons.Info,
                    label = stringResource(R.string.tv_open),
                    on = false,
                    onClick = { chrome.go(Place.RequestedTitle(missing.catalogue, missing.tmdbId)) },
                    modifier = Modifier.remembered(memory, "$under/open"),
                )
            }
        }
    }
}

@Composable
private fun Step(step: SagaStep) {
    val palette = LocalPalette.current
    Column(Modifier.width(StepAcross), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(
            Modifier
                .size(StepAcross, StepAcross * 3 / 2)
                .clip(StepShape)
                .rim(StepShape, if (step.missing) palette.accent else palette.border, if (step.missing) 2.5.dp else 1.dp),
        ) {
            Box(Modifier.alpha(if (step.seen) 0.55f else 1f)) { TitlePoster(step.poster, StepAcross) }
            if (step.seen) {
                Box(
                    Modifier.align(Alignment.TopEnd).padding(4.dp).size(18.dp).clip(CircleShape).background(palette.ok),
                    contentAlignment = Alignment.Center,
                ) { Glyph(Icons.Tick, palette.ground, 12.dp) }
            }
        }
        Text(
            step.title ?: step.season?.let { seasonNamed(it) }.orEmpty(),
            fontSize = 11.5.sp,
            lineHeight = 14.sp,
            fontWeight = if (step.missing) FontWeight.SemiBold else FontWeight.Normal,
            color = if (step.missing) palette.text else palette.textFaint,
            // As tall whatever it says, so that the panels of a row are.
            minLines = 2,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
