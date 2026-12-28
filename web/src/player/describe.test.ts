import { describe, expect, it } from "vitest";
import type { GrainHandling, PictureRebuild, PlaybackTrack } from "../api";
import { asRate, asSize, grainDone, pictureDone, reasonsListed, trackName, whatBecomesOfTheGrain } from "./describe";

const said = (key: string, values?: Record<string, string | number>) =>
  values ? `${key} ${Object.values(values).join(" ")}` : key;

function track(more: Partial<PlaybackTrack>): PlaybackTrack {
  return { id: "1", language: "fre", title: null, codec: "eac3", is_default: false, channels: null, burns_in: null, generated: null, url: null, ...more };
}

describe("trackName", () => {
  it("names a soundtrack by its language, its sound and its title", () => {
    expect(trackName(track({ channels: 6 }), said, "fr")).toBe("Français · Dolby Digital+ 5.1");
    expect(trackName(track({ channels: 2, codec: "aac", title: "Commentaire" }), said, "fr")).toBe("Français · AAC · Commentaire");
  });

  it("says which subtitles the server wrote, and how", () => {
    expect(trackName(track({ codec: "subrip", language: "eng", generated: "heard" }), said, "fr")).toBe("Anglais · player.subtitle_heard");
    expect(trackName(track({ codec: "subrip", generated: "translated" }), said, "fr")).toBe("Français · player.subtitle_translated");
  });

  it("says nothing of the sound of a subtitle", () => {
    expect(trackName(track({ codec: "subrip" }), said, "fr")).toBe("Français");
  });
});

describe("reasonsListed", () => {
  it("gives one line to each reason, starting with a capital", () => {
    const wording = (key: string) => (key === "reason.a" ? "this device does not read it" : "the audio is too wide");
    expect(reasonsListed([{ code: "a" }, { code: "b" }], wording)).toEqual([
      "This device does not read it",
      "The audio is too wide",
    ]);
  });

  it("lists nothing when nothing was decided", () => {
    expect(reasonsListed([], said)).toEqual([]);
  });
});

const rebuilt: PictureRebuild = {
  by: "card",
  codec: "hevc",
  height: null,
  bitrate: 10_000_000,
  bit_depth: 8,
  hdr: null,
};

describe("what becomes of the picture", () => {
  it("says how many bits it comes out in only past the usual eight, and the HDR it keeps", () => {
    expect(pictureDone(rebuilt, said)).toBe("player.rebuilt_by.card · HEVC · 10\u00a0Mb/s");
    expect(pictureDone({ ...rebuilt, height: 1080, bit_depth: 10, hdr: "hdr10" }, said)).toBe(
      "player.rebuilt_by.card · HEVC · 1080p · 10\u00a0bit · facts.hdr.hdr10 · 10\u00a0Mb/s",
    );
    expect(pictureDone(null, said)).toBe("facts.carried_over");
  });
});

describe("what becomes of the grain", () => {
  const grain = (more: Partial<GrainHandling>): GrainHandling => ({
    reduction: "normal",
    choices: ["off", "light", "normal", "strong"],
    outcome: "taken_off",
    stays_because: null,
    taken_off_by: "card",
    made_smaller_for_it: false,
    ...more,
  });

  it("says nothing of it where nobody asked for it to go", () => {
    expect(grainDone(null, said)).toBeNull();
    expect(grainDone(grain({ outcome: "left_alone", taken_off_by: null }), said)).toBeNull();
  });

  it("says who takes it off, or why it stays", () => {
    expect(grainDone(grain({ taken_off_by: "processor" }), said)).toBe("facts.grain.processor");
    expect(grainDone(grain({ outcome: "no_longer_added", taken_off_by: null }), said)).toBe(
      "facts.grain.no_longer_added",
    );
    const stays = grain({ outcome: "stays", stays_because: "interlaced", taken_off_by: null });
    expect(grainDone(stays, said)).toBe("facts.grain.stays.interlaced");
    expect(whatBecomesOfTheGrain(stays, null, said)).toBe("grain.stays.interlaced");
  });

  it("tells whoever chooses that the picture was made smaller for it", () => {
    expect(whatBecomesOfTheGrain(grain({}), rebuilt, said)).toBe("player.grain.why");
    expect(
      whatBecomesOfTheGrain(grain({ made_smaller_for_it: true }), { ...rebuilt, height: 1080 }, said),
    ).toBe("player.grain.made_smaller 1080");
  });
});

describe("units", () => {
  it("keeps a unit with its number when a line wraps", () => {
    expect(asRate(3_800_000)).toBe("3.8\u00a0Mb/s");
    expect(asRate(481_000)).toBe("481\u00a0kb/s");
    expect(asSize(10_100_000_000)).toBe("10.1\u00a0GB");
  });
});
