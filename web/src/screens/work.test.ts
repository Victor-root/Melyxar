/*
 * Who made a work and where it is described elsewhere, in the order the page
 * shows them.
 */

import { describe, expect, it } from "vitest";
import { groupCrew, linksOf, playingAddress } from "./work";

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

describe("groupCrew", () => {
  it("reads one person once per part, whoever made the film first", () => {
    const crew = [
      { person_id: "p2", name: "Ben Oak", role: "producer" },
      { person_id: "p1", name: "Ada Moss", role: "writer" },
      { person_id: "p1", name: "Ada Moss", role: "writer" },
      { person_id: "p1", name: "Ada Moss", role: "director" },
    ];
    expect(groupCrew(crew).map(([role, people]) => [role, people.map((one) => one.person_id)])).toEqual([
      ["director", ["p1"]],
      ["writer", ["p1"]],
      ["producer", ["p2"]],
    ]);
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
