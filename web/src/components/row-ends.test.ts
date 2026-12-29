import { describe, expect, it } from "vitest";
import { isCut } from "./row-ends";

/** What shows of the row, and cards two hundred points wide. */
const WIDE = 1500;
const card = (left: number, back: boolean, on: boolean) => isCut(left, left + 200, WIDE, back, on);

describe("the cards the ends of a row fall on", () => {
  it("cuts nothing in a row with nothing beyond its ends", () => {
    expect([0, 700, 1400].map((left) => card(left, false, false))).toEqual([false, false, false]);
  });

  it("cuts the card the row stops across, and the one its light reaches", () => {
    expect([700, 1100, 1200, 1400].map((left) => card(left, false, true))).toEqual([false, false, true, true]);
  });

  it("cuts the card left behind at the start once the row has moved", () => {
    expect([-120, 90, 160, 1400].map((left) => card(left, true, false))).toEqual([true, true, false, false]);
  });

  it("leaves alone the cards out of sight, which wear nothing", () => {
    expect(card(-200, true, true)).toBe(false);
    expect(card(1500, true, true)).toBe(false);
  });
});
