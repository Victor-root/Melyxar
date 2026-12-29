package app.melyxar.tv.probe

import android.content.Context
import android.content.SharedPreferences
import android.view.KeyEvent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.window.DialogWindowProvider
import androidx.core.content.edit

/** A way of drawing the screens the settings switch on and off, to measure
 *  its cost, and whether it is on until it is switched. */
enum class Part(val byDefault: Boolean) {
    Shadows(true),
    BannerFade(true),
    PictureFade(true),
    Banner(true),
    Pictures(true),
    Titles(true),
    Bar(true),
    BandGlow(true),
    FanShadows(true),
    BandFloor(true),
    PicturesAhead(true),
    /** The painting behind the pages. */
    Backdrop(true),
    /** The cards of the rows and the grids, each kept as a ready picture. */
    KeptCards(true),
}

/** Drawn only while [part] is, read as it draws so the bench leaves it out
 *  at once. */
fun Modifier.probed(part: Part): Modifier = drawWithContent { if (Probe.shows(part)) drawContent() }

/** Has the journal hear the remote in a window of its own, whose keys the
 *  application's window is never handed. */
fun Modifier.heardByTheJournal(): Modifier = onPreviewKeyEvent {
    Probe.key(it.nativeKeyEvent)
    false
}

/** Has the journal follow the frames of the window of its own this is drawn
 *  in, while it is open. */
@Composable
fun WatchedByTheJournal() {
    val window = (LocalView.current.parent as? DialogWindowProvider)?.window ?: return
    DisposableEffect(window) {
        Journal.watch(window)
        onDispose { Journal.forget(window) }
    }
}

/** Has the journal hear how far everything in it scrolls. */
fun Modifier.followedByTheJournal(): Modifier = nestedScroll(EveryScroll)

private object EveryScroll : NestedScrollConnection {
    override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
        if (consumed.y != 0f) Probe.moved(down = true, consumed.y)
        if (consumed.x != 0f) Probe.moved(down = false, consumed.x)
        return Offset.Zero
    }
}

/**
 * What the screens say of themselves to whoever measures them: which of
 * their parts are drawn, and what they are doing, which goes to the
 * [Journal] while it is on and nowhere otherwise.
 */
object Probe {
    private const val KEPT = "probe"

    private var kept: SharedPreferences? = null

    private val shown = Part.entries.associateWith { mutableStateOf(it.byDefault) }

    /** Whether [part] is drawn, read where it draws so it changes at once. */
    fun shows(part: Part) = shown.getValue(part).value

    fun keep(context: Context) {
        kept = context.getSharedPreferences(KEPT, Context.MODE_PRIVATE).also { prefs ->
            Part.entries.forEach { part -> shown.getValue(part).value = prefs.getBoolean(part.name, part.byDefault) }
        }
        sayWhatIsLeftOut()
    }

    fun show(part: Part, on: Boolean) {
        shown.getValue(part).value = on
        kept?.edit { putBoolean(part.name, on) }
        sayWhatIsLeftOut()
    }

    /** What each part is now, to be put back after a measure that changes them. */
    internal fun switches(): Map<Part, Boolean> = Part.entries.associateWith(::shows)

    /** The parts as [before], with [left] left out, not remembered. */
    internal fun leaveOut(left: Set<Part>, before: Map<Part, Boolean>) {
        Part.entries.forEach { shown.getValue(it).value = it !in left && before[it] != false }
        sayWhatIsLeftOut()
    }

    private fun sayWhatIsLeftOut() =
        Journal.about("left out", Part.entries.filterNot(::shows).joinToString(" ") { it.name }.ifEmpty { "nothing" })

    fun key(event: KeyEvent) {
        Journal.recorder?.key(event)
    }

    /** The screen [key] is shown: its kind alone is told, not whose. */
    fun screenShown(key: String) = Journal.shows(key.substringBefore(':'))

    /** The server answered [question] in [took] ms, its kind alone told. */
    fun answered(question: String, took: Long) = say { "${question.substringBefore(':')} answered in ${took}ms" }

    /** Something worth telling with what the remote was just pressed for. */
    inline fun say(what: () -> String) {
        if (isListening) say(what())
    }

    @PublishedApi
    internal val isListening: Boolean get() = Journal.recorder != null

    @PublishedApi
    internal fun say(what: String) {
        Journal.recorder?.say(what)
    }

    /** Something scrolled by [pixels] in this frame. */
    fun moved(down: Boolean, pixels: Float) {
        Journal.recorder?.moved(down, pixels)
    }

    /** A shadow's mask drawn anew rather than found made, from [began]. */
    fun shadowBaked(began: Long) {
        Journal.recorder?.count { copy(shadows = shadows + 1, shadowsNs = shadowsNs + System.nanoTime() - began) }
    }

    /** A card composed, from [began]. */
    fun cardComposed(began: Long) {
        Journal.recorder?.count { copy(cards = cards + 1, cardsNs = cardsNs + System.nanoTime() - began) }
    }

    /** A picture handed to the screen, from the memory it was kept in or
     *  fetched and drawn out in [took] ms. */
    internal fun pictureShown(fromMemory: Boolean, took: Long) {
        Journal.recorder?.count {
            if (fromMemory) copy(fromMemory = this.fromMemory + 1) else copy(fetched = fetched + 1, fetchedMs = fetchedMs + took)
        }
    }
}
