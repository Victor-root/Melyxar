package app.melyxar.web

import android.content.Context
import android.content.Intent
import android.webkit.JavascriptInterface
import app.melyxar.R
import app.melyxar.connect.ConnectActivity
import app.melyxar.connect.DoorShortcut
import app.melyxar.connect.offerShortcuts
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/** One shortcut as the page offers it (web/src/app-shortcuts.ts). */
@Serializable
private data class Offered(val id: String, val label: String, val path: String)

/** The picture of each shortcut the page may offer; any other is refused. */
private val PICTURES = mapOf(
    "music" to R.drawable.shortcut_music,
    "dashboard" to R.drawable.shortcut_dashboard,
    "settings" to R.drawable.shortcut_settings,
    "link" to R.drawable.shortcut_scan,
)

private val reading = Json { ignoreUnknownKeys = true }

/**
 * What a long press on the application's icon offers, as the page says it:
 * the page knows the account's language, its rights and its libraries. Each
 * opens a page of the server the application is on, and only of it: a path
 * that is not one of its own is refused.
 */
class Shortcuts(private val context: Context) {
    @JavascriptInterface
    fun offer(said: String) {
        val offered = try {
            reading.decodeFromString(ListSerializer(Offered.serializer()), said)
        } catch (_: SerializationException) {
            return
        }
        val shortcuts = offered
            .filter { it.id in PICTURES && isAPage(it.path) }
            .map { shortcut ->
                DoorShortcut(
                    shortcut.id,
                    shortcut.label,
                    PICTURES.getValue(shortcut.id),
                    Intent(context, ConnectActivity::class.java)
                        .setAction(OPEN_A_PAGE)
                        .putExtra(WebActivity.PATH, shortcut.path),
                )
            }
        offerShortcuts(context, shortcuts)
    }

    companion object {
        /** What a shortcut asks of the application: a page of its server. */
        const val OPEN_A_PAGE = "app.melyxar.OPEN_A_PAGE"

        /** Whether [path], put after a server's address, stays on it: any
         *  application may ask the door for a page. */
        fun isAPage(path: String): Boolean = path.startsWith("/") && !path.startsWith("//")
    }
}
