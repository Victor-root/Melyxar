package app.melyxar.tv.requests

import android.os.SystemClock
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import app.melyxar.server.Api
import app.melyxar.server.Asking
import app.melyxar.server.Found
import app.melyxar.server.LiveWord
import app.melyxar.server.Refusal
import app.melyxar.server.RequestAccess
import app.melyxar.server.Showcase
import app.melyxar.server.TitleRequest
import app.melyxar.server.askFor
import app.melyxar.server.myRequests
import app.melyxar.server.putTitleAside
import app.melyxar.server.requestAccess
import app.melyxar.server.titleShowcase
import app.melyxar.server.withdrawRequest
import java.io.IOException
import java.util.Locale
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** The language the provider answers in: the screen's own. */
fun requestLanguage(): String = Locale.getDefault().language

/** How long the page composed for an account stands. */
private const val STANDS_FOR_MS = 10 * 60_000L

/**
 * Whether this account may ask for titles, and the requests it made, held
 * once for every screen, as the web holds them: read again each time the
 * live line says the requests moved. Asking writes the request here once the
 * server has it; taking one back takes it out at once, and puts it back if
 * the server refuses.
 */
@Stable
class Requests(private val api: Api, private val scope: CoroutineScope, private val signedOut: () -> Unit) {
    /** Nothing until read. */
    var access by mutableStateOf<RequestAccess?>(null)
        private set

    /** Newest first; nothing until read, or when this account may not ask. */
    var mine by mutableStateOf<List<TitleRequest>?>(null)
        private set

    /** The titles put aside or taken back here, which the server's lists say
     *  nothing of until they are read again. */
    private val asides = mutableStateMapOf<String, Boolean>()

    /** Being asked for, so that a second press asks for nothing more. */
    private val sending = HashSet<String>()

    /** Set when the requests made are what the page of requests is to show
     *  next, which it takes back once it does. */
    var mineWanted by mutableStateOf(false)

    private var composed: Composed? = null

    private class Composed(val showcase: Showcase, val language: String, val at: Long)

    /** The page composed for this account, the same for a while: composed
     *  again each time it is come back to, its banner lost the title just
     *  asked for, and the rows moved under the remote. */
    suspend fun showcase(language: String): Showcase {
        val now = SystemClock.elapsedRealtime()
        composed?.takeIf { it.language == language && now - it.at < STANDS_FOR_MS }?.let { return it.showcase }
        return api.titleShowcase(language).also { composed = Composed(it, language, now) }
    }

    /** Whether a title was put aside here, nothing when neither that nor
     *  taken back. */
    fun asideOf(found: Found): Boolean? = asides[found.key]

    /** Those of [titles] still to be offered. */
    fun offered(titles: List<Found>): List<Found> = titles.filter { asideOf(it) != true }

    /** Puts a title aside or takes it back, at once, and back as it was if the
     *  server refuses. */
    fun putAside(found: Found, aside: Boolean, onRefused: () -> Unit) {
        val before = asides[found.key]
        asides[found.key] = aside
        scope.launch {
            try {
                api.putTitleAside(found.catalogue, found.tmdbId, aside)
            } catch (failure: IOException) {
                if (failure is Refusal && failure.signedOut) signedOut()
                if (before == null) asides.remove(found.key) else asides[found.key] = before
                onRefused()
            }
        }
    }

    /** Asks for a title whatever becomes of the screen it was pressed on. */
    fun askAtOnce(asking: Asking, onAsked: () -> Unit, onRefused: () -> Unit) {
        val title = "${asking.catalogue}:${asking.tmdbId}"
        if (!sending.add(title)) return
        scope.launch {
            try {
                ask(asking)
                onAsked()
            } catch (failure: IOException) {
                if (failure is Refusal && failure.signedOut) signedOut()
                onRefused()
            } finally {
                sending -= title
            }
        }
    }

    fun read() {
        scope.launch {
            try {
                val read = api.requestAccess()
                access = read
                mine = if (read.mayAsk) api.myRequests() else null
            } catch (refused: Refusal) {
                if (refused.signedOut) signedOut()
            } catch (_: IOException) {
                // Kept as it was: the next word of the line asks again.
            }
        }
    }

    /** Told by the live line: the requests moved, or the line opened again
     *  after nothing could be said to it. */
    fun heard(word: LiveWord) {
        if (word.name == "requests" || word.name == "open") read()
    }

    /** Throws what the server refused. */
    suspend fun ask(asking: Asking): TitleRequest {
        val made = api.askFor(asking)
        mine = listOf(made) + mine.orEmpty().filter { it.id != made.id }
        return made
    }

    /** Takes a request back, or clears a decided one from the list. */
    fun withdraw(id: String) {
        val before = mine
        mine = before?.filter { it.id != id }
        scope.launch {
            try {
                api.withdrawRequest(id)
            } catch (refused: Refusal) {
                if (refused.signedOut) signedOut()
                mine = before
            } catch (_: IOException) {
                mine = before
            }
        }
    }
}

val LocalRequests = staticCompositionLocalOf<Requests> { error("no requests here") }
