package app.melyxar.tv.inside

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import app.melyxar.server.Picture
import app.melyxar.tv.look.Drawn
import app.melyxar.tv.look.Gutter
import app.melyxar.tv.look.Lighter
import app.melyxar.tv.look.LocalPalette
import app.melyxar.tv.look.ServerPicture
import app.melyxar.tv.look.WhereABandIsCut
import app.melyxar.tv.look.calm
import app.melyxar.tv.look.rememberFetchAhead
import app.melyxar.tv.probe.Part
import app.melyxar.tv.probe.Probe
import app.melyxar.tv.probe.probed
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest

/** The height of the banner, under which the first row shows. */
val HeroHeight = 340.dp

/** How far the banner's picture runs on under the row below it, fading
 *  away behind the tiles of the libraries rather than ending above them. */
private val UNDER_THE_ROW = 120.dp

/** How long each work of the banner stands before the next. */
private const val EACH_STANDS_FOR_MS = 9_000L

/** The keys that move the remote, which stop the banner turning. */
private val ARROWS = setOf(Key.DirectionLeft, Key.DirectionRight, Key.DirectionUp, Key.DirectionDown)

/** The crossfade from one work of the banner to the next. */
private const val CROSSFADE_MS = 700

/** How dark the ground lies under the words, across the banner. */
private val SHADE = listOf(0f to 0.8f, 0.18f to 0.6f, 0.38f to 0.3f, 0.56f to 0.08f, 0.7f to 0f)
private val DEEP_SHADE = listOf(0f to 0.86f, 0.24f to 0.8f, 0.42f to 0.6f, 0.58f to 0.22f, 0.74f to 0f)

/** How wide a title's picture and its logo are drawn in a banner. */
val BannerAcross = 960.dp
val LogoAcross = 300.dp
val LogoTall = 56.dp

/** What turns a banner from its buttons: left on the first of them steps
 *  back a title, right on the last steps on. */
class BannerSteps(val back: Modifier, val on: Modifier)

/**
 * A banner, as the web's: a few titles one after the other, each over its
 * own picture faded into the page, the first [drawn] of it. Left and right
 * on its buttons step through them; on their own they turn every nine
 * seconds, with the remote resting in the banner as well. Once an arrow
 * moves in it, somebody is reading it: they stop turning until the remote
 * leaves.
 */
@Composable
fun <T> Banner(
    items: List<T>,
    drawn: (T) -> List<Drawn>,
    /** The button the remote comes to. */
    first: FocusRequester,
    /** Whether the page stands where any of the banner shows. */
    inSight: () -> Boolean,
    modifier: Modifier = Modifier,
    height: Dp = HeroHeight,
    /** Whether the words need more shade than a picture of the library, which
     *  whoever keeps it chose: any picture may come under these. */
    deep: Boolean = false,
    words: @Composable BoxScope.(T, BannerSteps) -> Unit,
) {
    var shown by remember { mutableIntStateOf(0) }
    var turns by remember { mutableIntStateOf(0) }
    var holdsTheRemote by remember { mutableStateOf(false) }
    var steered by remember { mutableStateOf(false) }
    /** Whether the remote was in the banner when it turned: a button the
     *  next work has no use for takes the remote away with it. */
    var keepTheRemote by remember { mutableStateOf(false) }
    val at = shown.coerceIn(0, items.lastIndex.coerceAtLeast(0))
    fun step(by: Int) {
        keepTheRemote = holdsTheRemote
        shown = (at + by + items.size) % items.size
        turns += 1
    }
    // Drawn lighter, it stays on a work until the remote turns it: each turn
    // is a whole new picture to fetch and draw, while the remote is busy.
    val onScreen = LocalOnScreen.current
    LaunchedEffect(items.size, turns, Lighter.on, steered) {
        if (items.size > 1 && !Lighter.on && !steered) {
            snapshotFlow { onScreen.value && inSight() }.collectLatest { seen ->
                if (seen) {
                    delay(EACH_STANDS_FOR_MS)
                    step(1)
                }
            }
        }
    }
    // The next work's pictures, while this one stands, so it comes in whole.
    val fetchAhead = rememberFetchAhead()
    LaunchedEffect(items, at) {
        if (items.size > 1) {
            fetchAhead(drawn(items[(at + 1) % items.size]))
        }
    }
    LaunchedEffect(at) {
        withFrameNanos {}
        if (keepTheRemote && !holdsTheRemote) {
            first.requestFocus()
        }
    }
    Box(
        modifier
            .fillMaxWidth()
            .height(height)
            .onFocusChanged {
                holdsTheRemote = it.hasFocus
                if (!it.hasFocus) steered = false
            }
            // Seen before the buttons take it, and left to them.
            .onPreviewKeyEvent { event ->
                if (event.type == KeyEventType.KeyDown && event.key in ARROWS) steered = true
                false
            },
    ) {
        AnimatedContent(
            targetState = at,
            // Drawn lighter, the next work takes the place of the one before
            // at once, rather than the two whole pictures drawn together.
            transitionSpec = {
                if (Lighter.on) {
                    EnterTransition.None togetherWith ExitTransition.None
                } else {
                    fadeIn(tween(CROSSFADE_MS)) togetherWith fadeOut(tween(CROSSFADE_MS))
                }
            },
            label = "hero",
            modifier = Modifier.fillMaxWidth().runsOnUnderTheRow().probed(Part.Banner),
        ) { index ->
            items.getOrNull(index)?.let { Backdrop(drawn(it).first(), deep) }
        }
        val steps = BannerSteps(
            back = Modifier.onKey(Key.DirectionLeft) { if (items.size > 1) step(-1) },
            on = Modifier.onKey(Key.DirectionRight) { if (items.size > 1) step(1) },
        )
        items.getOrNull(at)?.let { words(it, steps) }
        if (items.size > 1) {
            Dots(items.size, at, Modifier.align(Alignment.BottomEnd).padding(end = Gutter, bottom = 24.dp))
        }
    }
}

/** Does [action] when [key] is pressed on this piece, rather than moving
 *  the remote away. */
private fun Modifier.onKey(key: Key, action: () -> Unit) = onPreviewKeyEvent { event ->
    if (event.type == KeyEventType.KeyDown && event.key == key) {
        action()
        true
    } else {
        false
    }
}

@Composable
private fun Backdrop(drawn: Drawn, deep: Boolean) {
    val palette = LocalPalette.current
    Box(Modifier.fillMaxSize().then(if (Probe.shows(Part.BannerFade) && !Lighter.on) Modifier.fadesIntoThePage() else Modifier).drawWithCache {
        // Shaded enough on the left to read the words over, never so much
        // that the picture looks pushed aside: a solid edge reads as a hole.
        val below = Brush.verticalGradient(0.58f to Color.Transparent, 0.98f to palette.ground)
        val shades = if (deep) DEEP_SHADE else SHADE
        val words = Brush.horizontalGradient(*shades.map { (at, alpha) -> at to palette.ground.copy(alpha = alpha) }.toTypedArray())
        onDrawWithContent {
            drawContent()
            drawRect(words)
            drawRect(below)
        }
    }) {
        ServerPicture(
            drawn.pictures,
            drawn.across,
            Modifier.fillMaxSize(),
            alignment = WhereABandIsCut,
        )
    }
}

/**
 * The picture taller than the banner by [UNDER_THE_ROW], hanging below it
 * while the banner keeps its own height for what comes after: the row under
 * it is drawn later and so over it.
 */
private fun Modifier.runsOnUnderTheRow() = layout { measurable, constraints ->
    val height = constraints.maxHeight + UNDER_THE_ROW.roundToPx()
    val picture = measurable.measure(constraints.copy(minHeight = height, maxHeight = height))
    layout(picture.width, constraints.maxHeight) { picture.place(0, 0) }
}

/**
 * The web's `--hero-fade`: the banner, its picture and its shades together,
 * made clear towards its foot, so the page's own ground shows through it
 * rather than a band of plain colour. Its foot is under the row below. Each
 * work keeps its own, so that turning from one to the next only lays two
 * kept pictures over each other rather than drawing both on every frame.
 */
private fun Modifier.fadesIntoThePage() = this
    .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
    .drawWithCache {
        val clear = Brush.verticalGradient(
            0.66f to Color.Black,
            0.78f to Color.Black.copy(alpha = 0.88f),
            0.87f to Color.Black.copy(alpha = 0.56f),
            0.94f to Color.Black.copy(alpha = 0.24f),
            1f to Color.Transparent,
        )
        onDrawWithContent {
            drawContent()
            drawRect(clear, blendMode = BlendMode.DstIn)
        }
    }

/** A title over its picture: its logo, or its name written large. Where the
 *  logo may come after the rest, [tall] keeps its room. */
@Composable
fun BannerTitle(name: String, logo: List<Picture>, tall: Modifier = Modifier.heightIn(max = LogoTall)) {
    val palette = LocalPalette.current
    if (logo.isNotEmpty()) {
        ServerPicture(
            logo,
            LogoAcross,
            tall.widthIn(max = LogoAcross),
            contentScale = ContentScale.Fit,
            alignment = Alignment.CenterStart,
        )
    } else {
        Text(
            name,
            fontSize = 42.sp,
            lineHeight = 44.sp,
            fontWeight = FontWeight.Bold,
            letterSpacing = (-0.02).em,
            color = palette.text,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun Dots(count: Int, at: Int, modifier: Modifier) {
    val palette = LocalPalette.current
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        repeat(count) { index ->
            val width by animateDpAsState(if (index == at) 22.dp else 8.dp, calm(), label = "dot")
            Box(
                Modifier
                    .size(width, 8.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(if (index == at) palette.accent else palette.text.copy(alpha = 0.35f)),
            )
        }
    }
}
