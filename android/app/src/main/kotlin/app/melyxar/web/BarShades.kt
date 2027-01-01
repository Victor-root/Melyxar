package app.melyxar.web

import android.graphics.Rect
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.PixelCopy
import android.view.View
import androidx.activity.ComponentActivity
import androidx.annotation.RequiresApi
import androidx.core.graphics.createBitmap
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import app.melyxar.theme.relativeLight

/**
 * Whether the icons of the phone's bars are drawn dark or light, from what is
 * drawn under them right now.
 *
 * The page is drawn under both bars, and what is under them is anything: the
 * picture of the banner in whatever colours a film has, a list, a theme
 * somebody wrote. So the strip under each bar is looked at once the page has
 * stopped moving, and the icons take whichever of dark and light stands out
 * more against it. Over a film they are light, the film being drawn in a layer
 * of its own that is not looked at.
 *
 * Never while it moves: a look holds the whole window still until the graphics
 * card has handed the picture back, which is images lost in the middle of a
 * scroll or of a sheet coming down.
 *
 * From Android 8, the first that lets an application look at its own window;
 * before it, the icons stay light.
 */
class BarShades(private val activity: ComponentActivity, private val page: View) {
    private val beat = Handler(Looper.getMainLooper())
    private var film = false
    private val pace = LookPace()

    private val look = object : Runnable {
        override fun run() {
            val wait = pace.waitMore(SystemClock.uptimeMillis())
            if (wait > 0) {
                beat.postDelayed(this, wait)
            } else if (!film && Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                lookUnderTheBars()
            }
        }
    }

    init {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            page.viewTreeObserver.addOnDrawListener { drawn() }
        }
    }

    fun filmShown(shown: Boolean) {
        film = shown
        if (shown) {
            show(statusDark = false, navigationDark = false)
        } else {
            drawn()
        }
    }

    private fun drawn() {
        pace.drawn(SystemClock.uptimeMillis())?.let { beat.postDelayed(look, it) }
    }

    /** A finger is on the glass. */
    fun touched() = pace.touched(SystemClock.uptimeMillis())

    @RequiresApi(Build.VERSION_CODES.O)
    private fun lookUnderTheBars() {
        val window = activity.window.decorView
        val bars = ViewCompat.getRootWindowInsets(window)?.getInsets(WindowInsetsCompat.Type.systemBars()) ?: return
        // Out of sight, the window has nothing to look at, and no bars of its
        // own to colour either.
        if (window.windowVisibility != View.VISIBLE || window.width == 0 || window.height == 0) {
            return
        }
        if (bars.top > 0) {
            lookAt(Rect(0, 0, window.width, bars.top)) { dark -> show(statusDark = dark) }
        }
        if (bars.bottom > 0) {
            lookAt(Rect(0, window.height - bars.bottom, window.width, window.height)) { dark ->
                show(navigationDark = dark)
            }
        }
    }

    /** What is drawn in this part of the window, shrunk to a handful of
     *  points: their average is all that is asked of it. */
    @RequiresApi(Build.VERSION_CODES.O)
    private fun lookAt(strip: Rect, seen: (darkIcons: Boolean) -> Unit) {
        val shrunk = createBitmap(LOOK_ACROSS, LOOK_DOWN)
        try {
            PixelCopy.request(activity.window, strip, shrunk, { result ->
                if (result == PixelCopy.SUCCESS) {
                    val points = IntArray(LOOK_ACROSS * LOOK_DOWN)
                    shrunk.getPixels(points, 0, LOOK_ACROSS, 0, 0, LOOK_ACROSS, LOOK_DOWN)
                    if (!film) {
                        seen(wantsDarkIcons(points))
                    }
                }
                shrunk.recycle()
            }, beat)
        } catch (_: IllegalArgumentException) {
            // The window let go of what it draws on as the application left
            // the screen, between the look above and this one: nothing to
            // see, and the next drawing looks again.
            shrunk.recycle()
        }
    }

    private fun show(statusDark: Boolean? = null, navigationDark: Boolean? = null) {
        WindowCompat.getInsetsController(activity.window, activity.window.decorView).apply {
            statusDark?.let { isAppearanceLightStatusBars = it }
            navigationDark?.let { isAppearanceLightNavigationBars = it }
        }
    }

    private companion object {
        const val LOOK_ACROSS = 24
        const val LOOK_DOWN = 4
    }
}

/**
 * When to look, told of every drawing of the page and of every touch: once it
 * has been still a moment. A page that moves on by itself, a song's wave
 * running, is looked at all the same a while after the last touch, and then
 * ever more seldom for as long as it goes on. Times are in milliseconds, on
 * any one clock.
 */
class LookPace {
    private var waiting = false
    private var movingSince = 0L
    private var lastDrawn = 0L
    private var patience = PATIENCE_MS

    /** A finger is on the glass: what moves is most likely its doing. */
    fun touched(now: Long) {
        movingSince = now
    }

    /** The page was drawn: how long to wait before asking whether to look, or
     *  nothing when somebody already waits to. */
    fun drawn(now: Long): Long? {
        lastDrawn = now
        if (waiting) {
            return null
        }
        waiting = true
        movingSince = now
        return STILL_MS
    }

    /** How much longer to wait before looking; nothing left, the look is on. */
    fun waitMore(now: Long): Long {
        val still = now - lastDrawn
        if (still < STILL_MS && now - movingSince < patience) {
            return STILL_MS - still
        }
        patience = if (still < STILL_MS) minOf(patience * 2, LONGEST_PATIENCE_MS) else PATIENCE_MS
        waiting = false
        return 0
    }

    private companion object {
        /** How long without a drawing is a page that has stopped. */
        const val STILL_MS = 150L

        /** How long a page that never stops is left alone, at first and at
         *  most: at first, longer than a page flung goes on by itself. */
        const val PATIENCE_MS = 3_000L
        const val LONGEST_PATIENCE_MS = 32_000L
    }
}

/**
 * Whether dark icons stand out more than light ones over these points, as
 * `0xAARRGGBB`: measured as the contrast rules measure it, from the average
 * light of the points, so black and white meet at the same grey they do in
 * those rules.
 */
fun wantsDarkIcons(points: IntArray): Boolean {
    if (points.isEmpty()) {
        return false
    }
    val light = points.sumOf { relativeLight(it) } / points.size
    val againstWhite = 1.05 / (light + 0.05)
    val againstBlack = (light + 0.05) / 0.05
    return againstBlack > againstWhite
}
