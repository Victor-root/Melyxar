package app.melyxar.tv.inside

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class DeviceNamesTest {
    private fun named(line: String, found: String? = null) = deviceNamed(line, found, { browser, system -> "$browser on $system" }, "Unknown")

    @Test
    fun aBrowserIsNamedWithItsSystem() {
        assertEquals("Firefox on Windows", named("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:130.0) Gecko/20100101 Firefox/130.0"))
    }

    @Test
    fun theBrowserAPageFoundWinsOverTheLine() {
        assertEquals("Brave on Linux", named("Mozilla/5.0 (X11; Linux x86_64) Chrome/130.0 Safari/537.36", "Brave"))
    }

    @Test
    fun aBrowserOnAndroidIsToldFromTheApplication() {
        assertEquals("Chrome on Android web", named("Mozilla/5.0 (Linux; Android 14; Pixel) Chrome/130.0 Mobile Safari/537.36"))
        assertEquals("Melyxar on Android", named("Mozilla/5.0 (Linux; Android 14) MelyxarApp/0.1 Chrome/130.0"))
    }

    @Test
    fun theTelevisionApplicationIsNamedByItsModel() {
        assertEquals("Melyxar on Box 4K", named("MelyxarTV/0.1 (Linux; Android 11; Box 4K)", "Melyxar"))
    }

    @Test
    fun whatCannotBeToldIsUnknown() {
        assertEquals("Unknown", named("curl"))
    }
}
