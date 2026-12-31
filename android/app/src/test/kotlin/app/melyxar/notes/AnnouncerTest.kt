package app.melyxar.notes

import app.melyxar.server.Note
import app.melyxar.tv.instantOf
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class AnnouncerTest {
    private val now = checkNotNull(instantOf("2026-01-10T12:00:00Z"))

    private fun note(id: String, read: Boolean = false, dueAt: String? = null) = Note(id = id, kind = "message", read = read, dueAt = dueAt)

    private fun saidOf(page: List<Note>, told: String, recalled: Set<String> = emptySet()) = untold(page, told, recalled, now).map { it.id }

    @Test
    fun whatCameSinceIsSaidOldestFirstUnlessReadElsewhere() {
        val page = listOf(note("05"), note("04", read = true), note("03"), note("02"))
        assertEquals(listOf("03", "05"), saidOf(page, told = "02"))
        assertEquals(emptyList<String>(), saidOf(page, told = "05"))
    }

    @Test
    fun aMaintenanceIsSaidAgainOnceInItsLastHour() {
        val soon = listOf(note("01", dueAt = "2026-01-10T12:40:00Z"))
        assertEquals(listOf("01"), saidOf(soon, told = "09"))
        assertEquals(emptyList<String>(), saidOf(soon, told = "09", recalled = setOf("01")))
        assertEquals(emptyList<String>(), saidOf(listOf(note("01", dueAt = "2026-01-10T15:00:00Z")), told = "09"))
        assertEquals(emptyList<String>(), saidOf(listOf(note("01", dueAt = "2026-01-10T11:00:00Z")), told = "09"))
    }

    @Test
    fun eachLeadsToItsPage() {
        assertEquals("/work/w", pageOf(Leads.Work("w")))
        assertEquals("/requests/mine", pageOf(Leads.MyRequests))
        assertEquals("/admin/requests", pageOf(Leads.EveryRequest))
        assertEquals("/notifications", pageOf(null))
    }
}
