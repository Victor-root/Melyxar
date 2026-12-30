package app.melyxar.tv

import app.melyxar.server.Library
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class HomeShortcutsTest {
    private val films = Library(id = "1", name = "Films", kind = "movies")
    private val music = Library(id = "2", name = "Albums", kind = "music")

    private fun offered(libraries: List<Library>, mayAsk: Boolean) = homeShortcuts(libraries, mayAsk).map { it.first }

    @Test
    fun `an account is offered only what it can open`() {
        assertEquals(listOf(HomeShortcut.Search, HomeShortcut.Settings), offered(listOf(films), mayAsk = false))
        assertEquals(HomeShortcut.entries, offered(listOf(films, music), mayAsk = true))
    }

    @Test
    fun `the music opens the first library of music the account has not hidden`() {
        val hidden = music.copy(id = "3", hidden = true)
        assertEquals("library:2", homeShortcuts(listOf(films, hidden, music), mayAsk = false).toMap()[HomeShortcut.Music])
        assertEquals(listOf(HomeShortcut.Search, HomeShortcut.Settings), offered(listOf(films, hidden), mayAsk = false))
    }
}
