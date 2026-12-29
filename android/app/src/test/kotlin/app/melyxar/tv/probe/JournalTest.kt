package app.melyxar.tv.probe

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

private const val MS = 1_000_000L
private const val BEAT = 16_666_667L

class JournalTest {
    /** A frame for the beat numbered [beat] that took [took] ms, all of it
     *  laying out. */
    private fun frame(beat: Int, took: Long) =
        Frame(beat * BEAT, took * MS, LongArray(Phase.entries.size).also { it[Phase.Layout.ordinal] = took * MS })

    private fun action(frames: List<Frame>, what: String = "DOWN", said: List<Pair<Long, String>> = emptyList()) =
        Action("10:00:00.000", "home", what, 0, 100 * BEAT, 0, frames, emptyList(), emptyList(), Tally(), said, BEAT)

    @Test
    fun missesNothingWhenEveryBeatHasItsFrame() {
        val smooth = smoothnessOf(List(30) { frame(it, 9) }, BEAT)
        assertEquals(0, smooth.missed)
        assertEquals(29, smooth.beats)
    }

    @Test
    fun framesAlwaysALittleLateStillFillEveryBeat() {
        assertEquals(0, smoothnessOf(List(30) { frame(it, 25) }, BEAT).missed)
    }

    @Test
    fun aFrameOfThreeBeatsLeavesTwoWithoutAPicture() {
        // Two frames wait behind the long one and come out with it.
        val smooth = smoothnessOf(listOf(frame(0, 9), frame(1, 9), frame(2, 45), frame(5, 9), frame(6, 9)), BEAT)
        assertEquals(2, smooth.missed)
        assertEquals(1, smooth.holes.size)
        assertTrue(smooth.worst > 2 * BEAT)
    }

    @Test
    fun aFrameDoneAHairLateIsStillShownOnItsBeat() {
        assertEquals(0, smoothnessOf(List(30) { frame(it, if (it == 10) 17 else 9) }, BEAT).missed)
    }

    @Test
    fun aRestBetweenTwoFramesIsNoHole() {
        val smooth = smoothnessOf(listOf(frame(0, 9), frame(1, 9), frame(40, 30), frame(41, 9)), BEAT)
        assertEquals(0, smooth.missed)
        assertEquals(2, smooth.beats)
    }

    @Test
    fun actionsThatWentWellAreToldOnceWithTheirCount() {
        val pages = Pages()
        repeat(4) { pages.add(action(List(10) { at -> frame(at, 9) })) }
        assertEquals(1, pages.told(10_000).lines().size)
        assertTrue(pages.told(10_000).endsWith("(x4)"))
        assertEquals(4, pages.actions)
    }

    @Test
    fun aRoughOneTellsWhatItsHoleWentTo() {
        val rough = action(listOf(frame(0, 9), frame(1, 60), frame(5, 9)))
        assertFalse(rough.isClean)
        assertTrue(rough.told().contains("MISSED 3"))
        assertTrue(rough.told().contains("hole at +17: 60.0ms = layout 60.0"))
        val pages = Pages().apply { add(rough) }
        assertTrue(pages.summed(60f).contains("holes went to layout 100%"))
    }

    @Test
    fun whatWentWellGivesWayFirstWhenRoomIsShort() {
        val pages = Pages()
        repeat(20) { pages.add(action(List(10) { at -> frame(at, 9) }, what = "KEY$it")) }
        pages.add(action(listOf(frame(0, 9), frame(1, 60), frame(5, 9)), what = "ROUGH"))
        val told = pages.told(600)
        assertTrue(told.contains("ROUGH"))
        assertTrue(told.contains("left out"))
        assertTrue(told.length < 800)
        assertEquals(1 + 21, pages.summed(60f).lines().size)
    }

    @Test
    fun stacksAreLaidOverOneAnother() {
        val stacks = Stacks()
        stacks.add(listOf("frame", "measure", "card"), 6)
        stacks.add(listOf("frame", "measure", "text"), 3)
        assertEquals("9ms frame > measure\n 6ms card\n 3ms text", stacks.told())
    }

    @Test
    fun aStackIsCutDownToOursAndTheEndsOfTheOthers() {
        fun at(name: String) = StackTraceElement(name, "run", "File.kt", 7)
        val inside = listOf("d.D", "c.C", "b.B", "app.melyxar.tv.Card", "a.Third", "a.Second", "a.First", "android.os.Looper").map(::at)
        assertEquals(listOf("a.First.run:7", "a.Third.run:7", "tv.Card.run:7", "b.B.run:7", "c.C.run:7", "d.D.run:7"), shortened(inside))
    }
}
