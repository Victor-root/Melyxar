package app.melyxar.tv.inside

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.SaveableStateHolder
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalFocusManager
import kotlinx.coroutines.flow.collectLatest

/** Whether the screen this is part of is the one shown, rather than one kept
 *  ready under it. */
val LocalOnScreen = staticCompositionLocalOf<State<Boolean>> { mutableStateOf(true) }

/** Does [act] now and each time the screen is shown again, for as long as it
 *  stays shown. */
suspend fun State<Boolean>.eachTimeShown(act: suspend () -> Unit) = snapshotFlow { value }.collectLatest { if (it) act() }

/** How many frames a screen shown again is given to put the remote back on
 *  its piece, before the arrows may enter it on their own. */
private const val GIVEN_BACK_WITHIN = 4

/**
 * A screen that stays composed while another is [shown] over it, its state
 * [saved] under [key]: going back finds it as it was, where making it anew
 * held the television still for a tenth of a second. Under the other it is
 * neither laid on the screen, nor drawn, nor within the remote's reach.
 *
 * The arrows coming into it from the bar pinned over it, or [entry] asked
 * for by one, find the piece they left. A piece asked for by name is let be:
 * the system knows the one it left by a number others may share, and sent
 * the remote to the bar instead of the tile it was asked for.
 */
@Composable
fun KeptScreen(saved: SaveableStateHolder, key: String, shown: Boolean, entry: FocusRequester, content: @Composable () -> Unit) {
    saved.SaveableStateProvider(key) {
        val memory = rememberFocusMemory()
        val focus = LocalFocusManager.current
        val inside = remember { FocusRequester() }
        DisposableEffect(shown) {
            if (!shown) {
                memory.isAway = true
                // The remote would go on pressing the piece it left there.
                focus.clearFocus(force = true)
            }
            onDispose {}
        }
        LaunchedEffect(shown) {
            if (shown && memory.isAway) {
                repeat(GIVEN_BACK_WITHIN) { withFrameNanos {} }
                memory.isAway = false
            }
        }
        CompositionLocalProvider(LocalOnScreen provides rememberUpdatedState(shown), LocalFocusMemory provides memory) {
            Box(
                Modifier
                    .fillMaxSize()
                    .layout { measurable, constraints ->
                        val screen = measurable.measure(constraints)
                        layout(screen.width, screen.height) { if (shown) screen.place(0, 0) }
                    }
                    .then(if (shown) Modifier.focusRequester(entry) else Modifier)
                    .focusRequester(inside)
                    .focusProperties {
                        onExit = { inside.saveFocusedChild() }
                        onEnter = {
                            when {
                                // Left with nothing to be on, the remote is put by
                                // the system on the first piece it finds, which
                                // would send the page back to its top.
                                memory.isAway -> cancelFocusChange()
                                requestedFocusDirection != FocusDirection.Enter -> inside.restoreFocusedChild()
                            }
                        }
                    },
            ) { content() }
        }
    }
}
