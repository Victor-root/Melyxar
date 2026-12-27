import { describe, expect, it } from "vitest";
import type { PlaybackTrack } from "../api";
import { asRate, asSize, reasonsListed, trackName } from "./describe";

const said = (key: string) => key;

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

describe("units", () => {
  it("keeps a unit with its number when a line wraps", () => {
    expect(asRate(3_800_000)).toBe("3.8\u00a0Mb/s");
    expect(asRate(481_000)).toBe("481\u00a0kb/s");
    expect(asSize(10_100_000_000)).toBe("10.1\u00a0GB");
  });
});
