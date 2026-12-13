package app.melyxar.tv

import android.content.ActivityNotFoundException
import android.content.Intent
import android.os.Bundle
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.activity.enableEdgeToEdge
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.core.content.res.ResourcesCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import androidx.tvprovider.media.tv.TvContractCompat
import app.melyxar.R
import app.melyxar.player.warmDecoders
import app.melyxar.server.KnownServers
import app.melyxar.server.Sessions
import app.melyxar.server.network
import app.melyxar.tv.look.FrameRate
import app.melyxar.tv.look.FrameRateMeter
import app.melyxar.tv.look.Lighter
import app.melyxar.tv.play.KeptWordsLook
import app.melyxar.tv.look.TvScale
import app.melyxar.tv.probe.Probe
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The application on a television: every screen of it drawn here, natively,
 * for the remote, from the server's choice to the film.
 */
class TvActivity : ComponentActivity() {
    /** The work to open, asked from the system's Continue watching row. */
    private var opening by mutableStateOf<String?>(null)

    /** Whether the system is being asked to show one of the rows of the home
     *  screen, which it does one at a time. */
    private var asking = false

    private val answer = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        asking = false
        askAboutTheNextRow()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        // The whole window to draw in, so the screens hear of the keyboard
        // and lift what is typed in above it, on every version of Android.
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        Probe.watch(this)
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
        // The rows of the home screen other than the first are shown only
        // once the viewer agrees, which the system asks about while the
        // application is on the screen, as each is made.
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                askAboutTheNextRow()
                HomeChannels.made.collect { askAboutTheNextRow() }
            }
        }
        setContent {
            TvScale {
                Box(Modifier.fillMaxSize()) {
                    TvApp(servers, sessions, opening, onOpened = { opening = null }, onLeave = ::finish)
                    FrameRateMeter(Modifier.align(Alignment.TopEnd))
                }
            }
        }
    }

    private fun askAboutTheNextRow() {
        if (asking) {
            return
        }
        lifecycleScope.launch(Dispatchers.IO) {
            val rows = HomeChannels(this@TvActivity)
            val row = rows.toAskAbout().firstOrNull() ?: return@launch
            rows.wasAskedAbout(row)
            withContext(Dispatchers.Main) {
                asking = true
                try {
                    answer.launch(
                        Intent(TvContractCompat.ACTION_REQUEST_CHANNEL_BROWSABLE).putExtra(TvContractCompat.EXTRA_CHANNEL_ID, row),
                    )
                } catch (_: ActivityNotFoundException) {
                    asking = false
                }
            }
        }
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
    }
}
