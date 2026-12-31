package app.melyxar.tv.inside

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import app.melyxar.R
import app.melyxar.server.HeroMore
import app.melyxar.server.WithCard
import app.melyxar.tv.fileBadges
import app.melyxar.tv.howFarIn
import app.melyxar.tv.lengthOfAPlay
import app.melyxar.tv.look.AccentButton
import app.melyxar.tv.look.Badge
import app.melyxar.tv.look.Drawn
import app.melyxar.tv.look.Gutter
import app.melyxar.tv.look.Icons
import app.melyxar.tv.look.LocalPalette
import app.melyxar.tv.look.PillShape
import app.melyxar.tv.look.PlainButton

/** What the screen remembers the banner's buttons under. */
private const val PLAY_BUTTON = "banner/play"
private const val OPEN_BUTTON = "banner/open"

/** What the banner draws of [work]: its picture, and its title's logo. */
fun bannerDrawnOf(work: WithCard<HeroMore>): List<Drawn> =
    listOf(Drawn(work.more.backdrop.ifEmpty { work.card.wide }, BannerAcross), Drawn(work.more.logo, LogoAcross))

/** The banner of the home screen, as the web's: a few works one after the
 *  other, each with how to play it. */
@Composable
fun Hero(
    items: List<WithCard<HeroMore>>,
    onPlay: (WithCard<HeroMore>) -> Unit,
    onOpen: (String) -> Unit,
    first: FocusRequester,
    /** Whether the page stands where any of the banner shows. */
    inSight: () -> Boolean,
    modifier: Modifier = Modifier,
) {
    Banner(items, ::bannerDrawnOf, first, inSight, modifier) { work, steps ->
        Words(
            work = work,
            onPlay = { onPlay(work) },
            onOpen = { onOpen(work.card.id) },
            steps = steps,
            first = first,
            modifier = Modifier.align(Alignment.CenterStart).padding(start = Gutter, top = 70.dp),
        )
    }
}

@Composable
private fun Words(
    work: WithCard<HeroMore>,
    onPlay: () -> Unit,
    onOpen: () -> Unit,
    steps: BannerSteps,
    first: FocusRequester,
    modifier: Modifier,
) {
    val palette = LocalPalette.current
    val card = work.card
    val more = work.more
    Column(modifier.widthIn(max = 480.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        more.tagline?.let {
            Text(
                it.uppercase(),
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = 0.18.em,
                color = palette.textSoft,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        BannerTitle(more.seriesTitle ?: card.title, more.logo)
        Facts(work)
        // What room the banner has left once everything else is in, so a
        // long tagline or a second line of badges shortens the overview
        // rather than squeezing the buttons out.
        more.overview?.let {
            Text(
                it,
                fontSize = 14.5.sp,
                lineHeight = 22.sp,
                color = palette.textSoft,
                maxLines = 4,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
        }
        val playable = card.source != null && card.kind != "series"
        val resume = LocalMarks.current.whereabouts(card).resume
        val started = resume != null
        // One accent button whatever the work, so the remote stays on it
        // as the banner turns: it plays what can be played, and opens the
        // rest.
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.padding(top = 4.dp).focusRestorer(first)) {
            val memory = LocalFocusMemory.current
            fun pressed(button: String, act: () -> Unit) = {
                memory.pressed(button)
                act()
            }
            val back = Modifier.focusRequester(first).focusRequester(memory.requester(PLAY_BUTTON)).then(steps.back)
            AccentButton(
                text = stringResource(
                    when {
                        !playable -> R.string.tv_open
                        started -> R.string.tv_resume
                        else -> R.string.tv_play
                    },
                ),
                onClick = pressed(PLAY_BUTTON, if (playable) onPlay else onOpen),
                modifier = if (playable) back else back.then(steps.on),
                icon = if (playable) Icons.Play else Icons.Info,
            )
            if (playable) {
                PlainButton(
                    stringResource(R.string.tv_open),
                    pressed(OPEN_BUTTON, onOpen),
                    Modifier.focusRequester(memory.requester(OPEN_BUTTON)).then(steps.on),
                    icon = Icons.Info,
                )
            }
        }
        resume?.let { at -> Progress(at.toDouble(), lengthOfAPlay(card)) }
    }
}

/** The line of facts under the title, and the badges of the file. */
@Composable
private fun Facts(work: WithCard<HeroMore>) {
    val palette = LocalPalette.current
    val card = work.card
    val more = work.more
    val facts = listOfNotNull(
        whichEpisode(more.seasonNumber, more.episodeNumber, card.title),
        card.year?.toString(),
        card.runtimeMinutes?.takeIf { it > 0 }?.let { howLong(it) },
    ) + more.genres.take(2)
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        Text(facts.joinToString(" · "), fontSize = 13.5.sp, color = palette.textSoft, maxLines = 1)
        fileBadges(more.width, more.height, more.hdr, more.sound).forEach { Badge(it) }
    }
}

/** How far in, as a bar and in hours and minutes. */
@Composable
fun Progress(seconds: Double, length: Long?, width: Dp = 220.dp) {
    val palette = LocalPalette.current
    val done = howFarIn(seconds, length) ?: return
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(Modifier.width(width).height(4.dp).clip(PillShape).background(palette.text.copy(alpha = 0.22f))) {
            Box(Modifier.fillMaxHeight().fillMaxWidth(done).clip(PillShape).background(palette.accent))
        }
        length?.let {
            Text(
                stringResource(R.string.tv_progress, howLong((seconds / 60).toInt()), howLong((it / 60).toInt())),
                fontSize = 12.5.sp,
                color = palette.textFaint,
            )
        }
    }
}
