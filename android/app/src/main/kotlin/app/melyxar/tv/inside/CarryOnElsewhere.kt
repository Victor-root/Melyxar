package app.melyxar.tv.inside

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import app.melyxar.tv.look.LocalServer
import java.io.IOException

/**
 * The episode whose page this one gives way to when the television comes back.
 *
 * An episode's page left on the screen while the television was off, and the
 * series carried on elsewhere meanwhile: the episode to carry on with is not
 * the one it was when the page was shown. The page the television wakes on is
 * then the one of that episode, where the account really is.
 *
 * Only for a change: a page somebody chose to look at, an episode seen long
 * ago, is left where it is as long as nothing moved.
 */
fun episodeToCarryOnWith(before: String?, now: String?, here: String): String? =
    now?.takeIf { before != null && it != before && it != here }

/**
 * Watches the series an episode's page belongs to, and moves to the episode
 * the account carried on with elsewhere while the television was off.
 *
 * Asked once when the page is shown and again each time the television comes
 * back to the application, which is [comebacks] moving.
 */
@Composable
fun CarryOnElsewhere(series: String, here: String, comebacks: Int) {
    val chrome = LocalChrome.current
    val api = LocalServer.current
    var before by remember(series) { mutableStateOf<String?>(null) }
    LaunchedEffect(series, comebacks) {
        val now = try {
            api.work(series).carryOnWith?.id
        } catch (_: IOException) {
            // A refusal is one too: an answer that did not come moves nothing.
            null
        }
        val moveTo = episodeToCarryOnWith(before, now, here)
        if (now != null) {
            before = now
        }
        if (moveTo != null) {
            chrome.back()
            chrome.go(Place.Opened(moveTo))
        }
    }
}
