package app.melyxar.tv.inside

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test

class FocusMemoryTest {
    private val were = listOf("a", "b", "c")

    @Test
    fun theNextPieceTakesThePlaceOfTheOneGone() {
        assertEquals("c", standInFor("b", were, listOf("a", "c")))
        assertEquals("b", standInFor("c", were, listOf("a", "b")))
    }

    @Test
    fun nothingMovesWhileThePieceIsThereOrWasElsewhere() {
        assertNull(standInFor("b", were, listOf("b", "c")))
        assertNull(standInFor("z", were, listOf("a")))
        assertNull(standInFor(null, were, listOf("a")))
        assertNull(standInFor("a", were, emptyList()))
    }
}
