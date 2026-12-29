package app.melyxar.tv.look

import kotlin.math.abs
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class GlideTest {
    private val frame = 1f / 60

    /** The moves of a page [far] from its place, frame after frame. */
    private fun movesOver(far: Float, frames: Int, speed: Float = 0f): List<Float> {
        var left = far
        var now = speed
        return List(frames) {
            val pace = paceTo(left, now, frame)
            left -= pace.move
            now = pace.speed
            pace.move
        }
    }

    @Test
    fun slowsDownAllTheWayInWithoutGoingPast() {
        val moves = movesOver(500f, 40)
        val fastest = moves.indexOf(moves.max())
        assertTrue(fastest in 1..5)
        moves.drop(fastest).zipWithNext { one, next -> assertTrue(next < one) }
        assertTrue(moves.all { it > 0f })
        assertEquals(500f, moves.sum(), 0.5f)
    }

    @Test
    fun neverTakesALargeShareOfTheWayInOneFrame() {
        assertTrue(movesOver(500f, 40).max() < 500f / 8)
    }

    @Test
    fun goesUpAsItGoesDown() {
        movesOver(500f, 40).zip(movesOver(-500f, 40)) { down, up -> assertEquals(down, -up, 0.001f) }
    }

    @Test
    fun goesOnFromTheSpeedItHasWhenSentFurther() {
        val before = paceTo(500f, 0f, 4 * frame)
        val lastMove = movesOver(500f, 4).last()
        val next = paceTo(500f - before.move + 500f, before.speed, frame).move
        assertTrue(next > lastMove)
        assertTrue(abs(next - lastMove) < 500f / 8)
    }

    @Test
    fun getsAsFarWhateverTheRateOfTheScreen() {
        val inOne = paceTo(500f, 0f, 0.1f)
        val half = paceTo(500f, 0f, 0.05f)
        val rest = paceTo(500f - half.move, half.speed, 0.05f)
        assertEquals(inOne.move, half.move + rest.move, 0.01f)
        assertEquals(inOne.speed, rest.speed, 0.1f)
    }
}
