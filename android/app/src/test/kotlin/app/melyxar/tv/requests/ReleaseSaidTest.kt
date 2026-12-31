package app.melyxar.tv.requests

import app.melyxar.R
import app.melyxar.server.Release
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test

class ReleaseSaidTest {
    @Test
    fun aTitleOutNamesItsFirstServiceOrHowElseItIsHad() {
        val out = Release(stage = "out")
        assertEquals("One", releaseSaid(out.copy(streaming = listOf("One", "Two"), onDisc = true))?.service)
        assertEquals(R.string.tv_requests_out_on_demand, releaseSaid(out.copy(onDemand = listOf("Shop"), onDisc = true))?.words)
        assertEquals(R.string.tv_requests_out_on_disc, releaseSaid(out.copy(onDisc = true))?.words)
        assertEquals(R.string.tv_requests_out, releaseSaid(out)?.words)
    }

    @Test
    fun aTitleNotOutHereSaysSoAndWarns() {
        assertEquals(R.string.tv_requests_out_cinemas, releaseSaid(Release(stage = "cinemas"))?.words)
        assertEquals(R.string.tv_requests_out_cinemas_note, warningOf(Release(stage = "cinemas")))
        assertNull(warningOf(Release(stage = "out")))
    }

    @Test
    fun nothingIsSaidWhenNobodyCanTell() {
        assertNull(releaseSaid(null))
        assertNull(releaseSaid(Release(stage = null)))
        assertNull(releaseSaid(Release(stage = "unheard of")))
    }
}
