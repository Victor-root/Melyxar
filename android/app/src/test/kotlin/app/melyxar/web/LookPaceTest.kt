package app.melyxar.web

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class LookPaceTest {
    /** Plays `drawings` and `touches` against a pace, and answers the instants
     *  it looked at. */
    private fun looks(drawings: List<Long>, touches: List<Long> = emptyList(), until: Long): List<Long> {
        val pace = LookPace()
        val looked = mutableListOf<Long>()
        var asksAt: Long? = null
        for (now in 0..until) {
            if (now in touches) pace.touched(now)
            if (now in drawings) pace.drawn(now)?.let { asksAt = now + it }
            if (asksAt == now) {
                val wait = pace.waitMore(now)
                asksAt = if (wait > 0) now + wait else null
                if (wait == 0L) looked += now
            }
        }
        return looked
    }

    private fun every(ms: Long, from: Long, to: Long) = (from..to step ms).toList()

    private fun List<Long>.inSeconds() = map { ((it + 500) / 1_000).toInt() }

    @Test
    fun looksOnceThePageHasStoppedAndNotBefore() {
        assertEquals(listOf(390L), looks(every(16, 0, 240), until = 5_000))
        assertEquals(listOf(150L), looks(listOf(0), until = 5_000))
    }

    @Test
    fun looksEverMoreSeldomAtAPageThatMovesByItself() {
        assertEquals(listOf(3, 9, 21, 45), looks(every(16, 0, 60_000), until = 60_000).inSeconds())
    }

    @Test
    fun leavesAloneAPageUnderAFingerHoweverLongItMoves() {
        val touches = every(400, 0, 19_600)
        assertEquals(listOf(20), looks(every(16, 0, 20_000), touches, until = 30_000).inSeconds())
    }

    @Test
    fun givesTheNextMovementItsWholeTimeOnceThePageHasStopped() {
        val twice = every(16, 0, 10_000) + every(16, 12_000, 14_000)
        assertEquals(listOf(3, 9, 10, 14), looks(twice, until = 20_000).inSeconds())
    }
}
