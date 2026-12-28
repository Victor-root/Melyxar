import { describe, expect, it } from "vitest";
import { BEND_RATIO, bendOf, blurOf, furthest, rimOf } from "./bend";
import type { Drawn, Piece } from "./bend";
import { cutOf, laid } from "./slices";

const pill: Piece = { width: 256, height: 46, radius: 999 };
const panel: Piece = { width: 424, height: 320, radius: 32 };
const rail: Piece = { width: 32, height: 560, radius: 18 };
const sheet: Piece = { width: 400, height: 480, radius: 20, flush: "bottom" };

const all = ({ width, height }: Piece) => ({ left: 0, top: 0, right: width, bottom: height });

function pixelAt({ columns, pixels }: Drawn, ratio: number, x: number, y: number) {
  const at = (Math.floor(y * ratio) * columns + Math.floor(x * ratio)) * 4;
  return Array.from(pixels.slice(at, at + 4));
}

/** Where the glass at this point looks for what is behind it, in points away
 *  from it. */
function looksAt(piece: Piece, x: number, y: number) {
  const [across, down] = pixelAt(bendOf(piece), BEND_RATIO, x, y);
  const away = (byte: number) => (byte / 255 - 0.5) * 2 * furthest(piece);
  return [away(across!), away(down!)] as const;
}

describe("what the glass bends", () => {
  it("leaves its middle as it is, to less than a tenth of a point", () => {
    const [x, y] = looksAt(panel, 212, 160);
    expect(Math.abs(x)).toBeLessThan(0.1);
    expect(Math.abs(y)).toBeLessThan(0.1);
  });

  it("looks inwards from every edge", () => {
    expect(looksAt(panel, 212, 0)[1]).toBeGreaterThan(10);
    expect(looksAt(panel, 212, 319.9)[1]).toBeLessThan(-10);
    expect(looksAt(panel, 0, 160)[0]).toBeGreaterThan(10);
    expect(looksAt(panel, 423.9, 160)[0]).toBeLessThan(-10);
  });

  it("runs on past the side set against the screen's edge", () => {
    expect(Math.abs(looksAt(sheet, 200, 479.9)[1])).toBeLessThan(0.1);
    expect(looksAt(sheet, 200, 0)[1]).toBeGreaterThan(10);
  });

  it("bends a small piece by no more than half of it, whichever way it lies", () => {
    expect(furthest(pill)).toBe(23);
    expect(furthest(rail)).toBe(16);
    expect(furthest(panel)).toBe(24);
  });
});

describe("a piece cut into its corners and sides", () => {
  it.each([
    ["a pill", pill, 3],
    ["a panel", panel, 8],
    ["a rail", rail, 3],
    ["a sheet from the foot of the screen", sheet, 5],
  ])("is %s all the same once put back together", (_, piece, count) => {
    const { model, corner, slices } = cutOf(piece);
    expect(slices).toHaveLength(count);
    for (const [ratio, draw] of [
      [BEND_RATIO, (of: Piece, part = all(of)) => bendOf(of, part)],
      [2, (of: Piece, part = all(of)) => rimOf(of, part, 2)],
    ] as const) {
      const whole = draw(piece);
      for (const { part, across, down } of slices) {
        const drawn = draw(model, part);
        const x = laid(across, corner, piece.width);
        const y = laid(down, corner, piece.height, piece.flush === "top", piece.flush === "bottom");
        const inside = (along: string, at: number, size: number) => (along === "between" ? 1 : at % size);
        for (let i = 0.3; i < x.long; i += 3) {
          for (let j = 0.3; j < y.long; j += 3) {
            const seen = pixelAt(
              drawn,
              ratio,
              inside(across, i, part.right - part.left),
              inside(down, j, part.bottom - part.top),
            );
            expect(seen).toEqual(pixelAt(whole, ratio, x.at + i, y.at + j));
          }
        }
      }
    }
  });
});

describe("the rim", () => {
  it("is lit in two corners, dark in the two others, and between the two along the sides", () => {
    const whole = rimOf(panel, all(panel), 3);
    const strength = (x: number, y: number) => pixelAt(whole, 3, x, y)[3]!;
    const inTheCorner = 32 * (1 - Math.SQRT1_2) + 0.1;
    const lit = strength(inTheCorner, inTheCorner);
    const side = strength(212, 0);
    const dark = strength(423.9 - inTheCorner, inTheCorner);
    expect(lit).toBeGreaterThan(side);
    expect(side).toBeGreaterThan(dark + 40);
    expect(strength(212, 160)).toBe(0);
    expect(strength(1, 1)).toBe(0);
  });
});

describe("the blur", () => {
  it("is the one Android draws for two points on a screen with many pixels", () => {
    expect(blurOf(3)).toBeCloseTo(1.321, 3);
  });

  it("is held to two pixels on one with few", () => {
    expect(blurOf(1.25)).toBeCloseTo(1.555, 3);
    expect(blurOf(2)).toBe(1);
  });
});
