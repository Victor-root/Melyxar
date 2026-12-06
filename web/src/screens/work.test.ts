/*
 * Where a work is described elsewhere, in the order the page shows it.
 */

import { describe, expect, it } from "vitest";
import { linksOf, playingAddress } from "./work";

describe("linksOf", () => {
  it("puts the site most of the page comes from first", () => {
    const ids = [
      { provider: "imdb", id: "tt0000001" },
      { provider: "tmdb", id: "42" },
    ];
    expect(linksOf(ids, "movie").map((entry) => entry.provider)).toEqual(["tmdb", "imdb"]);
  });

  it("leaves out what cannot be linked to", () => {
    const ids = [
      { provider: "tvdb", id: "7" },
      { provider: "tmdb", id: "42" },
    ];
    expect(linksOf(ids, "movie").map((entry) => entry.provider)).toEqual(["tmdb"]);
    expect(linksOf(ids, "episode")).toEqual([]);
  });
});

describe("playingAddress", () => {
  it("asks to play at once, from a second when one is carried", () => {
    expect(playingAddress("w1")).toBe("/work/w1?play=");
    expect(playingAddress("w1", "s1", 125.9)).toBe("/work/w1?play=&source=s1&at=125");
  });

  it("never carries a second before the start", () => {
    expect(playingAddress("w1", null, -3)).toBe("/work/w1?play=&at=0");
  });
});
