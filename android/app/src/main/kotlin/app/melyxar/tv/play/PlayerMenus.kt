package app.melyxar.tv.play

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import app.melyxar.R
import app.melyxar.player.LIGHTS
import app.melyxar.server.Track
import app.melyxar.tv.languageName
import app.melyxar.tv.look.ChoiceList
import app.melyxar.tv.look.Nudge
import app.melyxar.tv.look.Gutter
import app.melyxar.tv.offsetName
import app.melyxar.tv.soundName
import app.melyxar.tv.speakersName
import app.melyxar.tv.speedName
import java.text.NumberFormat
import kotlin.math.abs

/** Which list is open over the film, and the list it leads back to. */
enum class Menu(val from: Menu? = null) {
    /** The sheets of what the film is and who is in it, drawn by the
     *  player itself over the film's foot. */
    Info,
    Cast,
    Audio,
    Subtitles,
    Chapters,
    Settings,
    Speed(Settings),
    Quality(Settings),
    WideGamut(Settings),
    Grain(Settings),
    Brightness(Settings),
    Contrast(Settings),
    WordsOffset(Settings),
    SoundOffset(Audio),
    /** How the words look, opened from the list of subtitles as the web's. */
    SubtitleSize(Subtitles),
    SubtitleColour(Subtitles),
    SubtitleEdge(Subtitles),
    SubtitleBackground(Subtitles),
    SubtitleHeight(Subtitles),
    SubtitleHeightCustom(SubtitleHeight),
    SubtitleOffset(Subtitles),
    /** What is happening to the film, drawn by the player itself. */
    Diagnostics(Settings),
}

/** How far the words and the sound can be moved, a tenth of a second at a
 *  time, as the web moves them. */
private val OFFSETS = (-150..150).map { it / 10f }

/** What can be done with a film's HDR for this film alone, the account's
 *  own choice first, as the web offers it. */
private val WIDE_GAMUT_HERE = listOf(
    null to R.string.tv_wide_gamut_account,
    "never_convert" to R.string.tv_wide_gamut_keep,
    "always_convert" to R.string.tv_wide_gamut_convert,
)

/**
 * The list open over the film, as the web player's panels: the tracks, the
 * settings, and each list a setting opens, which leads back to the settings
 * once chosen or on the back key. [left] is the list just closed, which the
 * settings start on again.
 */
@Composable
fun PlayerMenu(menu: Menu, left: Menu?, playback: Playback, onMenu: (Menu?) -> Unit, modifier: Modifier) {
    val plan = playback.plan ?: return
    val back = { onMenu(menu.from) }
    val placed = modifier.padding(end = Gutter, bottom = 124.dp)
    val asItIs = stringResource(R.string.tv_quality_as_it_is)
    val adaptive = stringResource(R.string.tv_quality_adaptive)
    val adaptiveShort = stringResource(R.string.tv_quality_adaptive_short)
    val originalShort = stringResource(R.string.tv_quality_original_short)
    when (menu) {
        Menu.Audio -> {
            // The soundtracks, and below them how far the sound is moved,
            // as the list of subtitles carries how far the words are.
            val tracks = plan.audio.mapIndexed { at, track -> trackName(track, at, withSound = true) }
            val chosen = plan.audio.indexOfFirst { it.id == playback.audio }.takeIf { it >= 0 }
            ChoiceList(
                title = stringResource(R.string.tv_audio),
                choices = tracks + settingName(Menu.SoundOffset),
                chosen = chosen,
                onChoose = { at ->
                    if (at < tracks.size) {
                        playback.chooseAudio(plan.audio[at])
                        back()
                    } else {
                        onMenu(Menu.SoundOffset)
                    }
                },
                onClose = back,
                modifier = placed,
                values = List(tracks.size) { null } + offsetName(playback.soundOffset),
                startAt = if (left == Menu.SoundOffset) tracks.size else chosen ?: 0,
                leadsOn = true,
            )
        }
        Menu.Subtitles -> {
            val tracks = listOf(stringResource(R.string.tv_subtitles_off)) +
                plan.subtitles.mapIndexed { at, track -> trackName(track, at, withSound = false) }
            // Only while a subtitle is chosen: restyling words that are not
            // on the screen is a column of settings that do nothing. Left
            // open on a pick, since choosing one is very often followed by
            // how it looks.
            val look = KeptWordsLook.look
            val dressing = if (playback.subtitle == null) {
                emptyList()
            } else {
                listOf(
                    Menu.SubtitleSize to stringResource(look.size.named),
                    Menu.SubtitleColour to stringResource(look.colour.named),
                    Menu.SubtitleEdge to stringResource(look.edge.named),
                    Menu.SubtitleBackground to stringResource(look.background.named),
                    Menu.SubtitleHeight to heightName(look),
                    Menu.SubtitleOffset to offsetName(playback.wordsOffset),
                )
            }
            val chosen = if (playback.subtitle == null) 0 else plan.subtitles.indexOfFirst { it.id == playback.subtitle } + 1
            ChoiceList(
                title = stringResource(R.string.tv_subtitles),
                choices = tracks + dressing.map { (line, _) -> settingName(line) },
                chosen = chosen,
                onChoose = { at ->
                    if (at < tracks.size) {
                        playback.chooseSubtitle(if (at == 0) null else plan.subtitles[at - 1])
                    } else {
                        onMenu(dressing[at - tracks.size].first)
                    }
                },
                onClose = back,
                modifier = placed,
                values = List(tracks.size) { null } + dressing.map { it.second },
                startAt = dressing.indexOfFirst { it.first == left }.takeIf { it >= 0 }?.plus(tracks.size) ?: chosen,
                leadsOn = true,
            )
        }
        Menu.SubtitleSize -> lookList(menu, WordsSize.entries, KeptWordsLook.look.size, { it.named }, back, placed) {
            KeptWordsLook.choose(KeptWordsLook.look.copy(size = it))
        }
        Menu.SubtitleColour -> lookList(menu, WordsColour.entries, KeptWordsLook.look.colour, { it.named }, back, placed) {
            KeptWordsLook.choose(KeptWordsLook.look.copy(colour = it))
        }
        Menu.SubtitleEdge -> lookList(menu, WordsEdge.entries, KeptWordsLook.look.edge, { it.named }, back, placed) {
            KeptWordsLook.choose(KeptWordsLook.look.copy(edge = it))
        }
        Menu.SubtitleBackground -> lookList(menu, WordsBackground.entries, KeptWordsLook.look.background, { it.named }, back, placed) {
            KeptWordsLook.choose(KeptWordsLook.look.copy(background = it))
        }
        Menu.SubtitleHeight -> {
            // The last is not one more place beside the other three: it
            // opens the heights a viewer sets by hand.
            val look = KeptWordsLook.look
            val places = WordsHeight.entries
            ChoiceList(
                title = settingName(menu),
                choices = places.map { stringResource(it.named) },
                chosen = places.indexOf(look.height).takeIf { look.height != WordsHeight.Custom },
                onChoose = { at ->
                    val place = places[at]
                    if (place == WordsHeight.Custom) {
                        onMenu(Menu.SubtitleHeightCustom)
                    } else {
                        KeptWordsLook.choose(look.copy(height = place))
                        back()
                    }
                },
                onClose = back,
                modifier = placed,
                values = places.map { if (it == WordsHeight.Custom) shareName(look.heightCustom) else null },
                startAt = places.indexOf(look.height),
                leadsOn = true,
            )
        }
        Menu.SubtitleHeightCustom -> {
            // Kept open, so one height after another can be tried against
            // the film behind, which shows the words where they would stand.
            val look = KeptWordsLook.look
            val nearest = CUSTOM_HEIGHTS.minBy { abs(it - look.heightCustom) }
            ChoiceList(
                title = stringResource(R.string.tv_subtitle_height_custom),
                choices = CUSTOM_HEIGHTS.map { shareName(it) },
                chosen = CUSTOM_HEIGHTS.indexOf(nearest).takeIf { look.height == WordsHeight.Custom },
                onChoose = { KeptWordsLook.choose(look.copy(height = WordsHeight.Custom, heightCustom = CUSTOM_HEIGHTS[it])) },
                onClose = back,
                modifier = placed,
                startAt = CUSTOM_HEIGHTS.indexOf(nearest),
                leadsOn = true,
            )
        }
        Menu.SubtitleOffset -> wordsOffsetList(menu, playback, back, placed)
        Menu.SoundOffset -> offsetList(
            menu,
            now = playback.soundOffset,
            onChoose = playback::chooseSoundOffset,
            note = stringResource(R.string.tv_sound_offset_why),
            back = back,
            placed = placed,
        )
        Menu.Chapters -> ChapterStrip(playback, onClose = back, modifier = modifier.fillMaxWidth())
        Menu.Info, Menu.Cast, Menu.Diagnostics -> Unit
        Menu.Settings -> {
            val wideGamut = plan.wideGamut
            val lines = listOfNotNull(
                Menu.Speed to speedName(playback.speed),
                Menu.Quality to when {
                    playback.quality != ADAPTIVE -> playback.quality.name(asItIs)
                    else -> playback.adaptiveRung?.let { "$adaptiveShort · ${it.shortName(originalShort)}" } ?: adaptive
                },
                wideGamut?.let {
                    Menu.WideGamut to when (it.converted) {
                        true -> stringResource(R.string.tv_wide_gamut_converted) + " · " +
                            stringResource(wideGamutBrightnessName(it.brightness)) +
                            (if (it.brightness == "custom") " ${playback.wideGamutCustomLevel ?: it.customLevel}" else "")
                        false -> stringResource(R.string.tv_wide_gamut_kept)
                    }
                },
                plan.grain?.let {
                    Menu.Grain to stringResource(if (it.outcome == "stays") R.string.tv_grain_kept else grainStepName(playback.grainReduction ?: it.reduction))
                },
                (Menu.Brightness to lightName(playback.brightness)).takeIf { playback.lightsThePicture },
                (Menu.Contrast to lightName(playback.contrast)).takeIf { playback.lightsThePicture },
                Menu.WordsOffset to offsetName(playback.wordsOffset),
                // Opens a window rather than a list, with nothing to be on.
                Menu.Diagnostics to "",
            )
            ChoiceList(
                title = stringResource(R.string.tv_settings),
                choices = lines.map { (line, _) -> settingName(line) },
                chosen = null,
                onChoose = { onMenu(lines[it].first) },
                onClose = back,
                modifier = placed,
                values = lines.map { it.second },
                startAt = lines.indexOfFirst { it.first == left }.coerceAtLeast(0),
                leadsOn = true,
            )
        }
        Menu.Speed -> ChoiceList(
            title = settingName(menu),
            choices = SPEEDS.map(::speedName),
            chosen = SPEEDS.indexOf(playback.speed),
            onChoose = { playback.chooseSpeed(SPEEDS[it]) },
            onClose = back,
            modifier = placed,
        )
        Menu.Quality -> ChoiceList(
            title = settingName(menu),
            choices = QUALITIES.map { if (it == ADAPTIVE) adaptive else it.name(asItIs) },
            chosen = QUALITIES.indexOf(playback.quality),
            onChoose = { playback.chooseQuality(QUALITIES[it]) },
            onClose = back,
            modifier = placed,
        )
        Menu.Brightness -> ChoiceList(
            title = settingName(menu),
            choices = LIGHTS.map(::lightName),
            chosen = LIGHTS.indexOf(playback.brightness),
            onChoose = { playback.chooseLight(LIGHTS[it], playback.contrast) },
            onClose = back,
            modifier = placed,
        )
        Menu.Contrast -> ChoiceList(
            title = settingName(menu),
            choices = LIGHTS.map(::lightName),
            chosen = LIGHTS.indexOf(playback.contrast),
            onChoose = { playback.chooseLight(playback.brightness, LIGHTS[it]) },
            onClose = back,
            modifier = placed,
        )
        Menu.WordsOffset -> wordsOffsetList(menu, playback, back, placed)
        Menu.WideGamut -> {
            val handling = plan.wideGamut
            // Whatever is picked when the choice is not the viewer's, the film
            // comes out the same: a choice that changes nothing is worse than
            // none, and only the reason is said.
            val offered = handling == null || handling.followsChoice
            val choices = if (offered) WIDE_GAMUT_HERE else emptyList()
            // Only while the server converts it: kept as it is, the film is
            // as bright as the screen makes it.
            val steps = handling?.takeIf { it.converted }?.brightnessChoices.orEmpty()
            val brightness = playback.wideGamutBrightness ?: handling?.brightness
            val custom = steps.indexOf("custom").takeIf { it >= 0 && brightness == "custom" }?.plus(choices.size)
            val inForce = choices.indexOfFirst { it.first == playback.wideGamut }
            val stepInForce = steps.indexOf(brightness).takeIf { it >= 0 }?.plus(choices.size)
            ChoiceList(
                title = settingName(menu),
                choices = choices.map { stringResource(it.second) } +
                    steps.map { stringResource(wideGamutBrightnessName(it)) },
                chosen = inForce.takeIf { it >= 0 } ?: stepInForce,
                ticked = setOfNotNull(inForce.takeIf { it >= 0 }, stepInForce),
                heads = if (steps.isEmpty()) emptyMap() else mapOf(choices.size to stringResource(R.string.tv_wide_gamut_brightness)),
                onChoose = { at ->
                    when {
                        at < choices.size -> playback.chooseWideGamut(choices[at].first)
                        else -> playback.chooseWideGamutBrightness(steps[at - choices.size])
                    }
                },
                onClose = back,
                modifier = placed,
                // Left open once something is chosen, as the web's panel: a
                // custom brightness is moved with the arrows right after.
                leadsOn = true,
                nudges = if (custom == null || handling == null) emptyMap() else mapOf(
                    custom to Nudge(
                        said = (playback.wideGamutCustomLevel ?: handling.customLevel).toString(),
                        by = playback::nudgeWideGamutCustomLevel,
                    ),
                ),
                note = when {
                    offered -> stringResource(R.string.tv_wide_gamut_why)
                    handling?.converted == true && handling.rebuiltFor.isNotEmpty() -> stringResource(
                        R.string.tv_wide_gamut_imposed_rebuilt,
                        reasonCodes(handling.rebuiltFor).map { reasonName(it) }.joinToString(", "),
                    )
                    handling?.converted == true -> stringResource(R.string.tv_wide_gamut_imposed_converted)
                    else -> stringResource(R.string.tv_wide_gamut_imposed_kept)
                },
            )
        }
        Menu.Grain -> {
            val grain = plan.grain ?: return
            val height = plan.rebuild?.height
            ChoiceList(
                title = settingName(menu),
                choices = grain.choices.map { stringResource(grainStepName(it)) },
                chosen = grain.choices.indexOf(playback.grainReduction ?: grain.reduction).takeIf { it >= 0 },
                onChoose = { playback.chooseGrainReduction(grain.choices[it]) },
                onClose = back,
                modifier = placed,
                note = when {
                    grain.outcome == "stays" -> stringResource(whyGrainStays(grain.staysBecause))
                    grain.outcome == "no_longer_added" -> stringResource(R.string.tv_grain_no_longer_added)
                    grain.madeSmallerForIt && height != null -> stringResource(R.string.tv_grain_made_smaller, height)
                    else -> stringResource(R.string.tv_grain_why)
                },
            )
        }
    }
}

/** How far the words are moved, opened from the settings and from the list
 *  of subtitles alike. */
@Composable
private fun wordsOffsetList(menu: Menu, playback: Playback, back: () -> Unit, placed: Modifier) = offsetList(
    menu,
    now = playback.wordsOffset,
    onChoose = playback::chooseWordsOffset,
    note = stringResource(R.string.tv_words_offset_why),
    back = back,
    placed = placed,
)

/** How far something is moved against the picture, a tenth of a second at a
 *  time, opened on where it stands now so the next step either way is one
 *  press away. */
@Composable
private fun offsetList(menu: Menu, now: Float, onChoose: (Float) -> Unit, note: String, back: () -> Unit, placed: Modifier) = ChoiceList(
    title = settingName(menu),
    choices = OFFSETS.map(::offsetName),
    chosen = OFFSETS.indexOfFirst { abs(it - now) < 0.05f },
    onChoose = { onChoose(OFFSETS[it]) },
    onClose = back,
    modifier = placed,
    note = note,
)

/** One of the lists of how the words look, the one in force ticked. */
@Composable
private fun <T> lookList(menu: Menu, choices: List<T>, now: T, named: (T) -> Int, back: () -> Unit, placed: Modifier, onChoose: (T) -> Unit) =
    ChoiceList(
        title = settingName(menu),
        choices = choices.map { stringResource(named(it)) },
        chosen = choices.indexOf(now),
        onChoose = { onChoose(choices[it]) },
        onClose = back,
        modifier = placed,
    )

/** Where the words stand, the custom one with its height. */
@Composable
private fun heightName(look: WordsLook): String =
    if (look.height == WordsHeight.Custom) shareName(look.heightCustom) else stringResource(look.height.named)

@Composable
private fun shareName(hundredths: Int): String = stringResource(R.string.tv_subtitle_height_share, hundredths)

@Composable
private fun settingName(menu: Menu): String = stringResource(
    when (menu) {
        Menu.Quality -> R.string.tv_quality
        Menu.WideGamut -> R.string.tv_wide_gamut
        Menu.Grain -> R.string.tv_grain
        Menu.WordsOffset -> R.string.tv_words_offset
        Menu.Brightness -> R.string.tv_brightness
        Menu.Contrast -> R.string.tv_contrast
        Menu.Diagnostics -> R.string.tv_facts
        Menu.SubtitleSize -> R.string.tv_subtitle_size
        Menu.SubtitleColour -> R.string.tv_subtitle_colour
        Menu.SubtitleEdge -> R.string.tv_subtitle_edge
        Menu.SubtitleBackground -> R.string.tv_subtitle_background
        Menu.SubtitleHeight -> R.string.tv_subtitle_height
        Menu.SubtitleOffset -> R.string.tv_words_offset
        Menu.SoundOffset -> R.string.tv_sound_offset
        else -> R.string.tv_speed
    },
)

/** A step of light as the reader's language writes a share: "120%". */
private fun lightName(light: Float): String = NumberFormat.getPercentInstance().format(light)

/** What a step of brightness of converted HDR is called, in the player and
 *  in the settings alike. */
internal fun wideGamutBrightnessName(step: String): Int = when (step) {
    "low" -> R.string.tv_wide_gamut_brightness_low
    "bright" -> R.string.tv_wide_gamut_brightness_bright
    "brighter" -> R.string.tv_wide_gamut_brightness_brighter
    "custom" -> R.string.tv_wide_gamut_brightness_custom
    else -> R.string.tv_wide_gamut_brightness_standard
}

/** What a step of the reduction of grain is called, in the player and in the
 *  settings alike. */
internal fun grainStepName(step: String): Int = when (step) {
    "light" -> R.string.tv_grain_light
    "normal" -> R.string.tv_grain_normal
    "strong" -> R.string.tv_grain_strong
    else -> R.string.tv_grain_off
}

/** Why a film keeps its grain although it was asked to go. */
private fun whyGrainStays(why: String?): Int = when (why) {
    "taken_by_other_films" -> R.string.tv_grain_stays_taken_by_other_films
    "would_lose_wide_gamut" -> R.string.tv_grain_stays_would_lose_wide_gamut
    "interlaced" -> R.string.tv_grain_stays_interlaced
    else -> R.string.tv_grain_stays_nothing_takes_it_off
}

/** A track as a viewer tells it apart: its language, then what the sound is
 *  made of, then its own title. A subtitle the server wrote says so last:
 *  nobody checked it. */
@Composable
private fun trackName(track: Track, at: Int, withSound: Boolean): String {
    val shownIn = LocalConfiguration.current.locales[0]
    val parts = listOfNotNull(
        languageName(track.language, shownIn),
        if (withSound) listOfNotNull(soundName(track.codec), speakersName(track.channels)).joinToString(" ").ifBlank { null } else null,
        track.title?.takeIf { it.isNotBlank() },
        when (track.generated) {
            "heard" -> stringResource(R.string.tv_subtitle_heard)
            "translated" -> stringResource(R.string.tv_subtitle_translated)
            else -> null
        },
    )
    return parts.joinToString(" · ").ifEmpty { stringResource(R.string.tv_track_unnamed, at + 1) }
}
