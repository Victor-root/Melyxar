package app.melyxar.tv.inside

import android.os.SystemClock
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.melyxar.R
import app.melyxar.server.Refusal
import app.melyxar.server.SteerableDevice
import app.melyxar.tv.clock
import app.melyxar.tv.look.Glyph
import app.melyxar.tv.look.Icons
import app.melyxar.tv.look.LocalPalette
import app.melyxar.tv.look.LocalServer
import app.melyxar.tv.look.litBy
import app.melyxar.tv.look.listLine
import app.melyxar.tv.music.LocalListening
import java.io.IOException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** How often what plays on the other devices is read again while this
 *  screen is open. */
private const val READ_AGAIN_AFTER_MS = 4_000L

/**
 * What plays on the account's other devices, each a line to carry on here:
 * pressing one stops it where it plays and starts it again on this
 * television from the point it had reached.
 */
@Composable
fun RemoteScreen() {
    val chrome = LocalChrome.current
    val api = LocalServer.current
    val listening = LocalListening.current
    val palette = LocalPalette.current
    val scope = rememberCoroutineScope()
    val memory = rememberFocusMemory()
    val first = remember { FocusRequester() }
    val list = rememberLazyListState()
    var round by remember { mutableIntStateOf(0) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(READ_AGAIN_AFTER_MS)
            round += 1
        }
    }
    val asked = rememberLoaded("remote:devices", round, followsRows = false) { devices() }
    val readAt = remember(asked.value) { SystemClock.elapsedRealtime() }
    val playing = asked.value.ready.orEmpty().filter { it.playing != null }
    val resources = LocalResources.current
    fun named(device: SteerableDevice) = deviceNamed(
        device.name,
        device.browser,
        { browser, system -> resources.getString(R.string.tv_device_on, browser, system) },
        resources.getString(R.string.tv_device_unknown),
    )

    fun continueHere(device: SteerableDevice) {
        val now = device.playing ?: return
        val reached = now.positionSeconds + if (now.paused) 0.0 else (SystemClock.elapsedRealtime() - readAt) / 1000.0
        val queue = device.queue
        if (now.kind == "song" && queue == null) {
            return
        }
        scope.launch {
            try {
                api.steer(device.device, buildJsonObject { put("do", "stop") })
            } catch (_: Refusal) {
                return@launch
            } catch (_: IOException) {
                return@launch
            }
            if (now.kind == "song" && queue != null) {
                listening.play(queue.songs, queue.at, false, reached)
                chrome.back()
                return@launch
            }
            // The film is played from a copy of it, as its page plays one.
            val source = try {
                api.work(now.workId).versions.firstOrNull { !it.missing }?.id
            } catch (_: Refusal) {
                null
            } catch (_: IOException) {
                null
            }
            chrome.play(Play(now.workId, source, reached))
        }
    }

    ScrollingPage(toTop = { list.animateScrollToItem(0) }) { head ->
        LazyColumn(state = list, contentPadding = PaddingValues(bottom = 40.dp), modifier = Modifier.fillMaxSize()) {
            item("top") {
                Box(Modifier.head(head, "top")) {
                    TopBar(first = first.takeIf { playing.isEmpty() }) {
                        BarTitle(Icons.Cast, stringResource(R.string.tv_remote))
                    }
                }
            }
            if (asked.value is Loaded.Ready && playing.isEmpty()) {
                item("none") {
                    ReadingColumn {
                        Text(stringResource(R.string.tv_remote_none), fontSize = 16.sp, color = palette.textSoft, modifier = Modifier.padding(top = 26.dp))
                    }
                }
            }
            items(playing, key = { it.device }) { device ->
                ReadingColumn {
                    DeviceLine(
                        device = device,
                        name = named(device),
                        reachedAt = { device.playing?.let { it.positionSeconds + if (it.paused) 0.0 else (SystemClock.elapsedRealtime() - readAt) / 1000.0 } ?: 0.0 },
                        onClick = { continueHere(device) },
                        modifier = Modifier
                            .padding(top = if (device.device == playing.first().device) 18.dp else 0.dp)
                            .remembered(memory, device.device)
                            .then(if (device.device == playing.first().device) Modifier.focusRequester(first).head(head, "first") else Modifier),
                    )
                }
            }
        }
    }
    RestoreFocus(memory, first, ready = asked.value is Loaded.Ready)
}

/** One device playing: what, where it had got to and on which device, and
 *  what pressing it does. */
@Composable
private fun DeviceLine(device: SteerableDevice, name: String, reachedAt: () -> Double, onClick: () -> Unit, modifier: Modifier) {
    val palette = LocalPalette.current
    val playing = device.playing ?: return
    val interaction = remember { MutableInteractionSource() }
    val lit by litBy(interaction)
    Row(
        modifier = modifier
            .padding(top = 8.dp)
            .fillMaxWidth()
            .listLine { lit }
            .clickable(interaction, indication = null, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Glyph(Icons.Cast, palette.accentBright, 28.dp)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(
                playing.title,
                fontSize = 16.sp,
                fontWeight = FontWeight.SemiBold,
                color = palette.text,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            val where = listOfNotNull(
                name,
                clock(reachedAt()),
                stringResource(R.string.tv_remote_paused).takeIf { playing.paused },
            ).joinToString(" · ")
            Text(where, fontSize = 14.sp, color = palette.textSoft, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Text(stringResource(R.string.tv_remote_continue), fontSize = 15.sp, fontWeight = FontWeight.Medium, color = if (lit > 0.5f) palette.text else palette.textSoft)
    }
}
