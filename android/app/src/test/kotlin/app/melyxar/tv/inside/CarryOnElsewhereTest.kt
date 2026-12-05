package app.melyxar.tv.inside

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test

class CarryOnElsewhereTest {
    @Test
    fun theFirstTimeItIsAskedItOnlyLearnsWhereTheSeriesStands() {
        assertNull(episodeToCarryOnWith(null, "e4", "e2"))
    }

    @Test
    fun anEpisodeCarriedOnWithElsewhereTakesTheWakingTelevisionToItsPage() {
        assertEquals("e4", episodeToCarryOnWith("e2", "e4", "e2"))
    }

    @Test
    fun nothingMovedLeavesThePageSomebodyChoseToLookAt() {
        assertNull(episodeToCarryOnWith("e5", "e5", "e1"))
    }

    @Test
    fun theEpisodeAlreadyOnTheScreenIsNotMovedTo() {
        assertNull(episodeToCarryOnWith("e2", "e4", "e4"))
    }

    @Test
    fun aSeriesThatCouldNotBeAskedAboutLeavesTheScreenAlone() {
        assertNull(episodeToCarryOnWith("e2", null, "e2"))
    }
}
