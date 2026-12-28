import { describe, expect, it } from "vitest";
import { BEND_RATIO, bendOf, blurOf, endOf, furthest, rimOf } from "./bend";
import type { Drawn, Shape } from "./bend";

const piece: Shape = { height: 46, radius: 999 };
const panel: Shape = { height: 120, radius: 32 };

const wholeOf = (width: number) => ({ width, from: 0, to: width });

function pixelAt({ columns, pixels }: Drawn, ratio: number, x: number, y: number) {
  const at = (Math.floor(y * ratio) * columns + Math.floor(x * ratio)) * 4;
  return pixels.slice(at, at + 4);
}

/** Where the glass at this point looks for what is behind it, in points away
 *  from it. */
function looksAt(bend: Drawn, shape: Shape, x: number, y: number) {
  const [across, down] = pixelAt(bend, BEND_RATIO, x, y);
  const away = (byte: number) => (byte / 255 - 0.5) * 2 * furthest(shape.height);
  return [away(across!), away(down!)] as const;
}

describe("what the glass bends", () => {
  const whole = bendOf(panel, wholeOf(424));

  it("leaves its middle as it is, to less than a tenth of a point", () => {
    const [x, y] = looksAt(whole, panel, 212, 60);
    expect(Math.abs(x)).toBeLessThan(0.1);
    expect(Math.abs(y)).toBeLessThan(0.1);
  });

  it("looks inwards from every edge", () => {
    expect(looksAt(whole, panel, 212, 0)[1]).toBeGreaterThan(10);
    expect(looksAt(whole, panel, 212, 119.9)[1]).toBeLessThan(-10);
    expect(looksAt(whole, panel, 0, 60)[0]).toBeGreaterThan(10);
    expect(looksAt(whole, panel, 423.9, 60)[0]).toBeLessThan(-10);
  });

  it("bends a low piece by no more than half its height", () => {
    expect(furthest(46)).toBe(23);
    expect(furthest(120)).toBe(24);
  });
});

describe("the ends of a piece", () => {
  it.each([
    ["round", piece, 256],
    ["with corners", panel, 424],
  ])("are the same whatever the width of one %s, and only the height counts between them", (_, shape, width) => {
    const end = endOf(shape);
    const narrow = 2 * end + 4;
    const slices = (draw: (columns: { width: number; from: number; to: number }) => Drawn) => ({
      whole: draw(wholeOf(width)),
      start: draw({ width: narrow, from: 0, to: end }),
      between: draw({ width: narrow, from: end, to: end + 4 }),
      finish: draw({ width: narrow, from: narrow - end, to: narrow }),
    });
    for (const [ratio, drawn] of [
      [BEND_RATIO, slices((columns) => bendOf(shape, columns))],
      [2, slices((columns) => rimOf(shape, columns, 2))],
    ] as const) {
      const { whole, start, between, finish } = drawn;
      for (let y = 0.25; y < shape.height; y += 3) {
        for (let x = 0.25; x < end; x += 3) {
          expect(pixelAt(start, ratio, x, y)).toEqual(pixelAt(whole, ratio, x, y));
          expect(pixelAt(finish, ratio, x, y)).toEqual(pixelAt(whole, ratio, width - end + x, y));
        }
        expect(pixelAt(between, ratio, 1, y)).toEqual(pixelAt(whole, ratio, width / 2, y));
      }
    }
  });
});

describe("the rim", () => {
  it("is lit in two corners, dark in the two others, and between the two along the sides", () => {
    const whole = rimOf(panel, wholeOf(424), 3);
    const strength = (x: number, y: number) => pixelAt(whole, 3, x, y)[3]!;
    const inTheCorner = 32 * (1 - Math.SQRT1_2) + 0.1;
    const lit = strength(inTheCorner, inTheCorner);
    const side = strength(212, 0);
    const dark = strength(423.9 - inTheCorner, inTheCorner);
    expect(lit).toBeGreaterThan(side);
    expect(side).toBeGreaterThan(dark + 40);
    expect(strength(212, 60)).toBe(0);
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
