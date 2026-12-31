package app.melyxar.tv.requests

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import app.melyxar.R
import app.melyxar.server.Found
import app.melyxar.tv.inside.FocusMemory
import app.melyxar.tv.inside.LocalChrome
import app.melyxar.tv.inside.Place
import app.melyxar.tv.inside.remembered
import app.melyxar.tv.look.Icons
import app.melyxar.tv.look.LargeButton
import app.melyxar.tv.look.PlainButton

/**
 * What is offered of a title by where it stands: asking for it, this
 * account's request while it waits, or opening it once it is here. The [first]
 * button is the same one whichever it says, so the remote stays on it as the
 * title just asked for becomes one asked for.
 */
@Composable
fun StandingButtons(
    found: Found,
    memory: FocusMemory,
    /** What the screen remembers them under, unique on it. */
    under: String,
    first: FocusRequester,
    onAsk: () -> Unit,
    modifier: Modifier = Modifier,
    /** One button and no icon, where there is little room. */
    brief: Boolean = false,
) {
    val chrome = LocalChrome.current
    val requests = LocalRequests.current
    val standing = standingOf(found, requests.mine)
    LargeButton(
        when (standing) {
            is Standing.Here -> stringResource(R.string.tv_requests_open)
            is Standing.Mine -> stringResource(R.string.tv_requests_asked_by_you)
            is Standing.Free -> stringResource(if (standing.others > 0) R.string.tv_requests_ask_too else R.string.tv_requests_ask)
        },
        onClick = {
            when (standing) {
                is Standing.Here -> chrome.go(Place.Opened(standing.workId))
                is Standing.Mine -> {
                    requests.mineWanted = true
                    chrome.go(Place.TitleRequests)
                }
                is Standing.Free -> onAsk()
            }
        },
        accent = standing !is Standing.Mine,
        modifier = modifier.focusRequester(first).remembered(memory, "$under/lead"),
        icon = when {
            brief || standing is Standing.Here -> null
            standing is Standing.Mine -> Icons.Tick
            else -> Icons.Request
        },
    )
    if (!brief && standing is Standing.Mine && standing.request.state == "pending") {
        PlainButton(
            stringResource(R.string.tv_requests_cancel),
            onClick = {
                // This button goes with the request.
                first.requestFocus()
                requests.withdraw(standing.request.id)
            },
            modifier = Modifier.remembered(memory, "$under/withdraw"),
        )
    }
}
