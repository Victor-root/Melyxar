package app.melyxar.tv.probe

import android.os.SystemClock
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * A walk through the home screen played by itself, the remote's keys sent
 * by the probe, once for each way of drawing it: down through its rows and
 * back, then still while the banner turns, each stretch told to the journal.
 */
object Tour {
    private const val STEP_MS = 700L
    private const val SETTLE_MS = 2_000L
    /** Longer than the banner stands on one work, so it turns once in it. */
    private const val BANNER_MS = 10_000L
    private const val ROWS = 4
    private const val TO_THE_BAR = 3

    /** Each way of drawing walked through, and the parts it leaves out. */
    private val SETUPS = listOf<Pair<String, Set<Part>>>(
        "everything" to emptySet(),
        "no band glow" to setOf(Part.BandGlow),
        "no fan shadows" to setOf(Part.FanShadows),
        "no band floor" to setOf(Part.BandFloor),
        "no shadows" to setOf(Part.Shadows),
        "no banner fade" to setOf(Part.BannerFade),
        "no backdrop" to setOf(Part.Backdrop),
        "cards not kept" to setOf(Part.KeptCards),
        "everything again" to emptySet(),
    )

    var running by mutableStateOf(false)
        private set

    /** Leaves the settings for the home screen and walks it, from its banner. */
    fun start(activity: ComponentActivity) {
        if (running) {
            return
        }
        running = true
        val before = Probe.switches()
        activity.lifecycleScope.launch {
            try {
                Journal.recorder?.note("the tour begins")
                // Out of this page of the settings, then of the settings.
                repeat(2) {
                    activity.onBackPressedDispatcher.onBackPressed()
                    delay(SETTLE_MS)
                }
                // From the bar, whatever the remote was left on, down to the banner.
                repeat(TO_THE_BAR) {
                    press(activity, KeyEvent.KEYCODE_DPAD_UP)
                    delay(STEP_MS)
                }
                press(activity, KeyEvent.KEYCODE_DPAD_DOWN)
                SETUPS.forEach { (name, left) ->
                    Probe.leaveOut(left, before)
                    delay(SETTLE_MS)
                    Bench.gather("$name, rows")
                    repeat(ROWS) {
                        press(activity, KeyEvent.KEYCODE_DPAD_DOWN)
                        delay(STEP_MS)
                    }
                    repeat(ROWS) {
                        press(activity, KeyEvent.KEYCODE_DPAD_UP)
                        delay(STEP_MS)
                    }
                    Bench.gathered()
                    delay(SETTLE_MS)
                    Bench.gather("$name, banner turning")
                    delay(BANNER_MS)
                    Bench.gathered()
                }
            } finally {
                Probe.leaveOut(emptySet(), before)
                running = false
                Journal.recorder?.note("the tour is over")
            }
        }
    }

    private fun press(activity: ComponentActivity, code: Int) {
        val now = SystemClock.uptimeMillis()
        activity.dispatchKeyEvent(KeyEvent(now, now, KeyEvent.ACTION_DOWN, code, 0))
        activity.dispatchKeyEvent(KeyEvent(now, now, KeyEvent.ACTION_UP, code, 0))
    }
}
