package app.melyxar.tv.notes

import app.melyxar.server.Note
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class HistoryTest {
    private fun note(id: String, read: Boolean = false) =
        Note(id = id, kind = "message", read = read)

    @Test
    fun anArrivalGoesFirstAndCountsOnceUnread() {
        val held = Held(listOf(note("02"), note("01", read = true)), unread = 1).arrived(note("03"))
        assertEquals(listOf("03", "02", "01"), held.notes.map { it.id })
        assertEquals(2, held.unread)
        assertEquals(2, held.arrived(note("03")).unread)
    }

    @Test
    fun anArrivalOlderThanWhatIsHeldWaitsForItsPage() {
        val held = Held(listOf(note("05")), unread = 1, more = true).arrived(note("02"))
        assertEquals(listOf("05"), held.notes.map { it.id })
        assertEquals(2, held.unread)
    }

    @Test
    fun markingCountsOnlyWhatChanges() {
        val held = Held(listOf(note("02"), note("01", read = true)), unread = 4)
        val read = held.marked(listOf("02", "01", "00"), read = true)
        assertEquals(2, read.unread)
        assertTrue(read.notes.all { it.read })
        assertEquals(listOf("02"), held.unreadAmong(null))
    }

    @Test
    fun anOlderPageGoesAfterWithoutDoubles() {
        val held = Held(listOf(note("03"), note("02")), more = true).olderPage(listOf(note("02"), note("01")), more = false)
        assertEquals(listOf("03", "02", "01"), held.notes.map { it.id })
        assertFalse(held.more)
    }
}
