/*
 * What gives way in the row under the bar, and in which order.
 */

import { describe, expect, it } from "vitest";
import { DEFAULT_ARRANGEMENT } from "./arrangement";
import type { Control } from "./arrangement";
import { givenWay, inTheMenu, phoneFloor, separates, stepsOf } from "./crowding";

const held: Control[] = [...DEFAULT_ARRANGEMENT.bottom_left, ...DEFAULT_ARRANGEMENT.bottom_right];

describe("what gives way as the room runs out", () => {
  it("is what tells before what does, and the sound slider before any button", () => {
    expect(givenWay(2, held)).toEqual(["ends_at", "loudness"]);
    expect(givenWay(3, held)).toEqual(["ends_at", "loudness", "info"]);
  });

  it("never takes the transport, the sound button or the way out of fullscreen", () => {
    const all = givenWay(99, held);
    for (const kept of ["play", "step_back", "step_on", "volume", "fullscreen"] as Control[]) {
      expect(all).not.toContain(kept);
    }
  });

  it("only counts what the row holds", () => {
    expect(stepsOf(["play", "subtitles", "fullscreen"])).toEqual(["subtitles"]);
    expect(stepsOf(["play", "volume"])).toEqual(["loudness"]);
  });

  it("takes nothing at no level", () => {
    expect(givenWay(0, held)).toEqual([]);
  });
});

describe("a phone", () => {
  it("puts away what its row was drawn without, whatever its room", () => {
    const away = givenWay(phoneFloor(held), held);
    expect(away).toEqual(expect.arrayContaining(["info", "cast", "chapters", "favourite"]));
    expect(away).not.toContain("episodes");
  });

  it("takes no step for what its row does not hold", () => {
    expect(phoneFloor(["play", "fullscreen"])).toBe(0);
  });
});

describe("the menu", () => {
  it("lists what gave way in the order of the row, leaving out what is only hidden", () => {
    const away = givenWay(6, held);
    expect(inTheMenu(away, held)).toEqual(["info", "chapters", "cast", "favourite"]);
  });
});

describe("a separator", () => {
  const place: Control[] = ["info", "chapters", "separator", "favourite", "subtitles"];

  it("is drawn between two things that are", () => {
    expect(separates(place, 2, [], -1)).toBe(true);
  });

  it("is drawn after the menu standing where what gave way stood", () => {
    expect(separates(place, 2, ["info", "chapters"], 0)).toBe(true);
  });

  it("is not drawn with nothing on one side", () => {
    expect(separates(place, 2, ["info", "chapters"], -1)).toBe(false);
    expect(separates(place, 2, ["favourite", "subtitles"], -1)).toBe(false);
  });
});
