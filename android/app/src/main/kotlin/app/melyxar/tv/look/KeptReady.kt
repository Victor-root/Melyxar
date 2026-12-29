package app.melyxar.tv.look

import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import app.melyxar.tv.probe.Part
import app.melyxar.tv.probe.Probe

/** Kept by the graphics card as a ready picture, drawn again only when
 *  something on it changes: redrawing every card on every frame cost the
 *  box most of its time. */
fun Modifier.keptReady(): Modifier = graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }

/** The same for a card, which the bench may draw afresh to tell what keeping
 *  it is worth on the television it runs on. */
fun Modifier.keptCard(): Modifier = graphicsLayer {
    compositingStrategy = if (Probe.shows(Part.KeptCards)) CompositingStrategy.Offscreen else CompositingStrategy.Auto
}
