/*
 * What a playback is, in words: what the file holds, what is being done to
 * it, and how hard the machine works at it.
 *
 * Said the same way to somebody watching the film, in the panel of its
 * details, and to an administrator following it from elsewhere: the same
 * facts worded twice drift apart, and then one screen says the other is
 * wrong.
 */

import type { FilmHolds, GrainHandling, PictureRebuild, PlaybackTrack, Producing, SoundAction } from "../api";
import { languageName } from "../languages";
import { soundName, speakersName } from "../readable";

type Wording = (key: string, values?: Record<string, string | number>) => string;

/** Below this the machine is producing the film more slowly than it plays. */
export const KEEPING_UP = 1;

/** A rate in bits per second, as somebody reads one. */
export function asRate(bits: number | null): string | null {
  if (bits === null || bits <= 0) {
    return null;
  }
  return bits >= 1_000_000
    ? `${(bits / 1_000_000).toFixed(bits >= 10_000_000 ? 0 : 1)}\u00a0Mb/s`
    : `${Math.round(bits / 1_000)}\u00a0kb/s`;
}

/** How the tool's work reads, when it is doing any.
 *
 * Pictures a second only when the tool is making pictures: a film whose
 * picture is carried over untouched is repackaged rather than drawn, and the
 * tool answers nothing at all when asked how many a second it is drawing. The
 * speed stands on its own there, and it is the number that matters anyway.
 */
export function asWork(working: Producing, t: Wording): string {
  const speed = working.speed >= 10 ? Math.round(working.speed) : working.speed.toFixed(2);
  return working.pictures_a_second > 0
    ? t("facts.working_at", { pictures: working.pictures_a_second.toFixed(1), speed })
    : t("facts.working_speed", { speed });
}

/** A size in bytes, as somebody reads one. */
export function asSize(bytes: number): string {
  const giga = bytes / 1_000_000_000;
  return giga >= 1 ? `${giga.toFixed(1)}\u00a0GB` : `${Math.round(bytes / 1_000_000)}\u00a0MB`;
}

function capitalised(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** Every reason behind the answer, in one line. */
export function reasonsSaid(reasons: { code: string }[], t: Wording): string | null {
  return reasons.length > 0 ? reasons.map((reason) => t(`reason.${reason.code}`)).join(" · ") : null;
}

/** Every reason behind the answer, one to a line, each starting like a sentence. */
export function reasonsListed(reasons: { code: string }[], t: Wording): string[] {
  return reasons.map((reason) => capitalised(t(`reason.${reason.code}`)));
}

/** The same reasons inside a sentence, one after the other. */
export function reasonsInASentence(reasons: { code: string }[], t: Wording): string {
  return reasons.map((reason) => t(`reason.${reason.code}`)).join(", ");
}

/** The picture the file holds. */
export function pictureHeld(picture: NonNullable<FilmHolds["picture"]>, t: Wording): string {
  return [
    picture.codec.toUpperCase(),
    picture.profile,
    `${picture.width}x${picture.height}`,
    picture.bit_depth ? `${picture.bit_depth}\u00a0bit` : null,
    picture.hdr ? t(`facts.hdr.${picture.hdr}`) : null,
    picture.frame_rate ? `${picture.frame_rate.toFixed(3)}\u00a0fps` : null,
    asRate(picture.bitrate),
  ]
    .filter(Boolean)
    .join(" · ");
}

/** What becomes of the picture on its way. */
export function pictureDone(rebuild: PictureRebuild | null, t: Wording): string {
  return rebuild
    ? [
        t(`player.rebuilt_by.${rebuild.by}`),
        rebuild.codec.toUpperCase(),
        rebuild.height !== null ? `${rebuild.height}p` : null,
        rebuild.bit_depth > 8 ? `${rebuild.bit_depth}\u00a0bit` : null,
        rebuild.hdr ? t(`facts.hdr.${rebuild.hdr}`) : null,
        asRate(rebuild.bitrate),
      ]
        .filter(Boolean)
        .join(" · ")
    : t("facts.carried_over");
}

/** What becomes of the grain, beside the rest of what is done to the picture:
 *  nothing to say where nobody asked for it to go. */
export function grainDone(grain: GrainHandling | null, t: Wording): string | null {
  switch (grain?.outcome) {
    case "taken_off":
      return t(`facts.grain.${grain.taken_off_by}`);
    case "no_longer_added":
      return t("facts.grain.no_longer_added");
    case "stays":
      return t(`facts.grain.stays.${grain.stays_because}`);
    default:
      return null;
  }
}

/** The same for whoever is choosing how much of it goes: why it stays, what
 *  taking it off changed, or what choosing does. */
export function whatBecomesOfTheGrain(
  grain: GrainHandling,
  rebuild: PictureRebuild | null,
  t: Wording,
): string {
  if (grain.outcome === "stays") {
    return t(`grain.stays.${grain.stays_because}`);
  }
  if (grain.outcome === "no_longer_added") {
    return t("player.grain.no_longer_added");
  }
  return grain.made_smaller_for_it && rebuild?.height
    ? t("player.grain.made_smaller", { height: rebuild.height })
    : t("player.grain.why");
}

/** The soundtrack being played, as the file holds it. */
export function soundHeld(sound: NonNullable<FilmHolds["sound"]>, t: Wording): string {
  return [
    sound.codec.toUpperCase(),
    sound.channel_layout ?? t("facts.channels", { count: sound.channels }),
    sound.sample_rate ? `${(sound.sample_rate / 1000).toFixed(1)}\u00a0kHz` : null,
    asRate(sound.bitrate),
  ]
    .filter(Boolean)
    .join(" · ");
}

const SOUND_DONE: Record<SoundAction, string> = {
  copy: "facts.carried_over",
  transcode: "facts.rebuilt_sound",
  drop: "facts.sound_dropped",
};

/** What becomes of the sound on its way. */
export function soundDone(sound: SoundAction, t: Wording): string {
  return t(SOUND_DONE[sound]);
}

/**
 * What to call a track in a list, in the player and on the page that
 * chooses one before it opens.
 *
 * The language first, since that is what a viewer is looking for, then for
 * a soundtrack what its sound is made of, "Dolby Digital+ 5.1", then what
 * the file itself calls it when it says something, as the television does. A
 * subtitle the server wrote says so last: nobody checked it.
 */
export function trackName(track: PlaybackTrack, t: Wording, speaking: string): string {
  const parts = [
    track.language ? languageName(track.language, speaking) : t("player.unknown_language"),
  ];
  // Only a soundtrack says how many channels it has.
  if (track.channels !== null) {
    const sound = [soundName(track.codec), speakersName(track.channels)].filter(Boolean).join(" ");
    if (sound) {
      parts.push(sound);
    }
  }
  if (track.title) {
    parts.push(track.title);
  }
  if (track.burns_in) {
    parts.push(t("player.burns_in_short"));
  }
  if (track.generated) {
    parts.push(t(`player.subtitle_${track.generated}`));
  }
  return parts.join(" · ");
}
