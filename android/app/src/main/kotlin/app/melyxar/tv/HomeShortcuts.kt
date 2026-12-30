package app.melyxar.tv

import android.content.Context
import android.content.Intent
import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import app.melyxar.R
import app.melyxar.connect.DoorShortcut
import app.melyxar.connect.offerShortcuts
import app.melyxar.server.Library

/** One shortcut of the television's icon, and what it asks to open. */
enum class HomeShortcut(val id: String, @param:StringRes val label: Int, @param:DrawableRes val picture: Int) {
    Search("search", R.string.tv_search, R.drawable.shortcut_search),
    Music("music", R.string.tv_settings_music, R.drawable.shortcut_music),
    Requests("requests", R.string.tv_requests, R.drawable.shortcut_requests),
    Settings("settings", R.string.tv_settings, R.drawable.shortcut_settings),
}

/** The shortcuts of an account, each with what it opens: the search, its
 *  music when it browses some, asking for a title when it may, its settings.
 *  Never more than the four a launcher shows. */
fun homeShortcuts(libraries: List<Library>, mayAsk: Boolean): List<Pair<HomeShortcut, String>> {
    val music = libraries.firstOrNull { it.kind == "music" && !it.hidden }
    return listOfNotNull(
        HomeShortcut.Search to TvActivity.SEARCH_OPENING,
        music?.let { HomeShortcut.Music to "${TvActivity.LIBRARY_OPENING}${it.id}" },
        (HomeShortcut.Requests to TvActivity.REQUESTS_OPENING).takeIf { mayAsk },
        HomeShortcut.Settings to TvActivity.SETTINGS_OPENING,
    )
}

/** Hands the launcher these shortcuts, in the television's language. */
fun offerHomeShortcuts(context: Context, shortcuts: List<Pair<HomeShortcut, String>>) = offerShortcuts(
    context,
    shortcuts.map { (shortcut, opening) ->
        DoorShortcut(
            shortcut.id,
            context.getString(shortcut.label),
            shortcut.picture,
            // The system refuses a shortcut whose intent has no action.
            TvActivity.fromTheHomeScreen(context, opening).setAction(Intent.ACTION_VIEW),
        )
    },
)
