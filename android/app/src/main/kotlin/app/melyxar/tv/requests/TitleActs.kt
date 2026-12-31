package app.melyxar.tv.requests

import android.content.res.Resources
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalResources
import app.melyxar.R
import app.melyxar.server.Asking
import app.melyxar.server.Found
import app.melyxar.tv.notes.LocalNotes
import app.melyxar.tv.notes.Notes

/**
 * What is done with a title in one press, wherever it is offered: asking for
 * it, and putting it aside. Neither asks first, so each says in the corner of
 * the screen that it was done.
 */
@Stable
class TitleActs(
    private val requests: Requests,
    private val releases: Releases,
    private val notes: Notes,
    private val resources: Resources,
    private val language: String,
) {
    /** Asks for a film, or for some seasons of a series. */
    fun ask(found: Found, seasons: List<Int> = emptyList()) = requests.askAtOnce(
        Asking(found.catalogue, found.tmdbId, seasons, note = "", language = language),
        onAsked = { sayAsked(found) },
        onRefused = { notes.say("trouble", resources.getString(R.string.tv_requests_not_sent), found.title) },
    )

    fun sayAsked(found: Found) {
        val warning = warningOf(releases.of(found.key).value)?.let(resources::getString)
        notes.say("ok", resources.getString(R.string.tv_requests_sent), listOfNotNull(found.title, warning).joinToString(" · "))
    }

    fun putAside(found: Found, aside: Boolean = true) {
        requests.putAside(found, aside) { notes.say("trouble", resources.getString(R.string.tv_requests_not_changed), found.title) }
        if (aside) {
            notes.say("ok", resources.getString(R.string.tv_requests_put_aside), resources.getString(R.string.tv_requests_put_aside_undo, found.title))
        }
    }
}

@Composable
fun rememberTitleActs(): TitleActs {
    val requests = LocalRequests.current
    val releases = LocalReleases.current
    val notes = LocalNotes.current
    val resources = LocalResources.current
    val language = requestLanguage()
    return remember(requests, releases, notes, resources, language) { TitleActs(requests, releases, notes, resources, language) }
}
