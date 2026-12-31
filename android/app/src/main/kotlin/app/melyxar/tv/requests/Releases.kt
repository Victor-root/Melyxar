package app.melyxar.tv.requests

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.melyxar.R
import app.melyxar.server.Api
import app.melyxar.server.Found
import app.melyxar.server.Refusal
import app.melyxar.server.Release
import app.melyxar.server.releasesOf
import app.melyxar.tv.look.Glyph
import app.melyxar.tv.look.Icons
import app.melyxar.tv.look.LocalPalette
import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** How many titles one question is about, and how long the tiles drawn
 *  together are waited for before it is asked. */
private const val ASKED_TOGETHER = 20
private const val GATHERED_FOR_MS = 40L

/**
 * Where the titles on the screen are out, held for as long as the account is
 * in. Every tile has a line for it, and would otherwise put a question of its
 * own: the ones drawn together are asked about together.
 */
@Stable
class Releases(private val api: Api, private val scope: CoroutineScope, private val signedOut: () -> Unit) {
    private val known = HashMap<String, MutableState<Release?>>()
    private val asked = HashSet<String>()
    private val wanted = ArrayList<String>()

    /** Where a title is out, nothing until it is known or when nobody can
     *  tell. */
    fun of(title: String): State<Release?> = known.getOrPut(title) { mutableStateOf(null) }

    /** Has it asked, once. */
    fun want(title: String, language: String) {
        if (!asked.add(title)) return
        wanted += title
        if (wanted.size > 1) return
        scope.launch {
            delay(GATHERED_FOR_MS)
            val together = wanted.toList()
            wanted.clear()
            together.chunked(ASKED_TOGETHER).forEach { some -> launch { ask(some, language) } }
        }
    }

    private suspend fun ask(titles: List<String>, language: String) {
        try {
            api.releasesOf(titles, language).forEach { known["${it.catalogue}:${it.tmdbId}"]?.value = it }
        } catch (refused: Refusal) {
            if (refused.signedOut) signedOut()
        } catch (_: IOException) {
            // Asked again by the next tile of each.
            asked -= titles.toSet()
        }
    }
}

val LocalReleases = staticCompositionLocalOf<Releases> { error("no releases here") }

/** Where a title is out, asked for as it is first drawn. */
@Composable
fun rememberRelease(found: Found): State<Release?> {
    val releases = LocalReleases.current
    val language = requestLanguage()
    LaunchedEffect(releases, found.key) { releases.want(found.key, language) }
    return remember(releases, found.key) { releases.of(found.key) }
}

/** Where a title is out in the few words that fit under its name: the
 *  [service] that shows it, or [words]. */
data class ReleaseSaid(val stage: String, val service: String? = null, @param:StringRes val words: Int = 0)

/** Nothing when nobody can tell: a line saying so under half the titles would
 *  tell less than none. */
fun releaseSaid(release: Release?): ReleaseSaid? = when (val stage = release?.stage) {
    "out" -> release.streaming.firstOrNull()?.let { ReleaseSaid(stage, service = it) } ?: ReleaseSaid(
        stage,
        words = when {
            release.onDemand.isNotEmpty() -> R.string.tv_requests_out_on_demand
            release.onDisc -> R.string.tv_requests_out_on_disc
            else -> R.string.tv_requests_out
        },
    )
    "abroad" -> ReleaseSaid(stage, words = R.string.tv_requests_out_abroad)
    "cinemas" -> ReleaseSaid(stage, words = R.string.tv_requests_out_cinemas)
    "coming" -> ReleaseSaid(stage, words = R.string.tv_requests_out_coming)
    else -> null
}

/** What is worth knowing of a title asked for before it is out here. */
@StringRes
fun warningOf(release: Release?): Int? = when (release?.stage) {
    "abroad" -> R.string.tv_requests_out_abroad_note
    "cinemas" -> R.string.tv_requests_out_cinemas_note
    "coming" -> R.string.tv_requests_out_coming_note
    else -> null
}

/** The line saying where a title is out. Its room is kept until it is known,
 *  so nothing moves when it comes. */
@Composable
fun ReleaseLine(found: Found, modifier: Modifier = Modifier) {
    val palette = LocalPalette.current
    val release by rememberRelease(found)
    val said = releaseSaid(release)
    val colour = when (said?.stage) {
        "cinemas", "coming" -> palette.attention
        "abroad" -> palette.news
        else -> palette.textSoft
    }
    Row(modifier.height(20.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
        when (said?.stage) {
            "cinemas" -> Glyph(Icons.Cinema, colour, 14.dp)
            "coming" -> Glyph(Icons.Clock, colour, 14.dp)
            "abroad" -> Glyph(Icons.Abroad, colour, 14.dp)
        }
        said?.let {
            Text(
                it.service ?: stringResource(it.words),
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                color = colour,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
