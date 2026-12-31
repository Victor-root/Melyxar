package app.melyxar.web

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.webkit.JavascriptInterface
import android.webkit.WebView
import app.melyxar.notes.Announcer
import app.melyxar.notes.NotesJob

/**
 * The system's notifications, as the page steers them (the page's
 * `notifications/system.ts`): whether this phone says them, and what the page
 * itself has shown or read meanwhile.
 */
class NotesBridge(
    private val activity: Activity,
    private val page: WebView,
    private val origin: () -> String,
    /** Asks the system for its permission, answered by [answered]. */
    private val ask: () -> Unit,
) {
    /** Whether the page waits to hear how its asking went. */
    private var awaited = false

    @JavascriptInterface
    fun on(): Boolean = Announcer.isWanted(activity) && Announcer.isAllowed(activity)

    /** An account is in: they are said from now on, unless this phone was
     *  told not to. */
    @JavascriptInterface
    fun start() {
        NotesJob.keepAsking(activity, Announcer.isWanted(activity))
        if (Announcer.shouldAsk(activity)) {
            activity.runOnUiThread {
                awaited = true
                ask()
            }
        }
    }

    /** Chosen in the settings: where the system refuses, its own settings are
     *  opened, the only place left to allow them. */
    @JavascriptInterface
    fun choose(wanted: Boolean) {
        Announcer.want(activity, wanted)
        NotesJob.keepAsking(activity, wanted)
        activity.runOnUiThread {
            awaited = true
            when {
                !wanted || Announcer.isAllowed(activity) -> answered()
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                    (Announcer.shouldAsk(activity) || activity.shouldShowRequestPermissionRationale(Announcer.PERMISSION)) -> ask()
                else -> activity.startActivity(itsSettings())
            }
        }
    }

    /** The page is hidden, and was told something. */
    @JavascriptInterface
    fun arrived() = Announcer.checkSoon(activity)

    /** The page has shown everything up to [newest]. */
    @JavascriptInterface
    fun seen(newest: String) = Announcer.seen(activity, origin(), newest)

    /** Read on the page: these, their identifiers one after the other, or
     *  every one. */
    @JavascriptInterface
    fun read(ids: String?) = Announcer.read(activity, ids?.split(','))

    /** Tells the page whether they are on, once somebody has answered. */
    fun answered() {
        if (awaited) {
            awaited = false
            page.evaluateJavascript("window.melyxarNotesChosen?.(${on()})", null)
        }
    }

    private fun itsSettings(): Intent =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, activity.packageName)
        } else {
            Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", activity.packageName, null))
        }
}
