package app.melyxar.tv

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.core.content.res.ResourcesCompat
import androidx.lifecycle.lifecycleScope
import app.melyxar.R
import app.melyxar.connect.ConnectActivity
import app.melyxar.player.warmDecoders
import app.melyxar.server.KnownServers
import app.melyxar.server.Sessions
import app.melyxar.server.network
import app.melyxar.notes.Announcer
import app.melyxar.tv.look.FrameRate
import app.melyxar.tv.look.FrameRateMeter
import app.melyxar.tv.look.Lighter
import app.melyxar.tv.play.KeptWordsLook
import app.melyxar.tv.look.TvScale
import app.melyxar.tv.probe.Journal
import app.melyxar.tv.probe.Probe
import app.melyxar.tv.probe.followedByTheJournal
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/**
 * The application on a television: every screen of it drawn here, natively,
 * for the remote, from the server's choice to the film.
 */
class TvActivity : ComponentActivity() {
    /** What to open, asked from the television's home screen. */
    private var opening by mutableStateOf<String?>(null)

    private val askingToNotify = registerForActivityResult(ActivityResultContracts.RequestPermission()) {}

    override fun onCreate(savedInstanceState: Bundle?) {
        // The whole window to draw in, so the screens hear of the keyboard
        // and lift what is typed in above it, on every version of Android.
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        Probe.keep(this)
        Journal.keep(this)
        Lighter.keep(this)
        FrameRate.keep(this)
        KeptWordsLook.keep(this)
        // Built while the window comes up rather than in its first frame:
        // making the client readies everything a secure connection needs.
        lifecycleScope.launch(Dispatchers.IO) { network }
        // Read away from the first frame too, into the store its text reads
        // them from: each font file is parsed once, slowly on a small box.
        lifecycleScope.launch(Dispatchers.IO) { FONTS.forEach { ResourcesCompat.getFont(this@TvActivity, it) } }
        // The device's decoders asked now, not when the first film starts.
        lifecycleScope.launch(Dispatchers.IO) { warmDecoders() }
        val servers = KnownServers(this)
        val sessions = Sessions(this)
        opening = intent.getStringExtra(OPENING)
        if (sessions.hasAny(servers.current()) && Announcer.shouldAsk(this)) {
            askingToNotify.launch(Announcer.PERMISSION)
        }
        setContent {
            TvScale {
                Box(Modifier.fillMaxSize().followedByTheJournal()) {
                    TvApp(servers, sessions, opening, onOpened = { opening = null }, onLeave = ::finish)
                    FrameRateMeter(Modifier.align(Alignment.TopEnd))
                }
            }
        }
    }

    /** In front, the corner of the screen says the notifications. */
    override fun onStart() {
        super.onStart()
        Announcer.inFront = true
    }

    override fun onStop() {
        Announcer.inFront = false
        super.onStop()
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        Probe.key(event)
        return super.dispatchKeyEvent(event)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        intent.getStringExtra(OPENING)?.let { opening = it }
    }

    companion object {
        /** The fonts every screen of the television writes in. */
        private val FONTS = listOf(R.font.inter_regular, R.font.inter_medium, R.font.inter_semibold, R.font.inter_bold, R.font.space_grotesk_bold)

        /** The extra naming the work to open. */
        const val OPENING = "app.melyxar.tv.OPENING"

        /** What precedes a library's identifier in what is asked to open,
         *  where a work's identifier stands alone. */
        const val LIBRARY_OPENING = "library:"

        /** What precedes a work's identifier and its file, written between a
         *  bar, in what is asked to play at once, where the page of a work
         *  would be opened. */
        const val PLAY_OPENING = "play:"

        /** The same for an album of music. */
        const val ALBUM_OPENING = "album:"

        /** The pages a shortcut of the icon asks to open. */
        const val SEARCH_OPENING = "page:search"
        const val REQUESTS_OPENING = "page:requests"
        const val SETTINGS_OPENING = "page:settings"

        /** What a notification that leads nowhere else opens. */
        const val NOTIFICATIONS_OPENING = "page:notifications"

        /** What a title of the home screen's rows, or a shortcut of the icon,
         *  hands the launcher, to open [opening]. Told to clear the way above
         *  it: the system takes a request like the one that opened the
         *  application, what it carries aside, for a mere return to it, which
         *  a title of these rows is when another of them opened it. */
        fun fromTheHomeScreen(context: Context, opening: String): Intent =
            Intent(context, ConnectActivity::class.java)
                .putExtra(OPENING, opening)
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP)
    }
}
