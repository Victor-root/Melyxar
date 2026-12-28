/*
 * How liquid glass bends what is behind it, and where it catches the light,
 * worked out point by point.
 *
 * The same formulas as the Backdrop library, which draws this glass on
 * Android, put into pictures a browser can use: one says, for each point of
 * the glass, how far to look for what is seen through it, the other how
 * bright the rim is there.
 *
 * Based on Backdrop, https://github.com/Kyant0/AndroidLiquidGlass
 * Copyright 2025 Kyant, licensed under the Apache License, Version 2.0
 * http://www.apache.org/licenses/LICENSE-2.0
 * Rewritten from its AGSL shaders into pictures of displacement.
 */

/** How far in from the edge the glass bends, and by how much at most. */
const BENDS_OVER = 12;
const BENDS_BY = 24;

/**
 * How many pixels a point of the bend is told with, whatever the screen has.
 *
 * The browser hands the picture to the graphics card again at every frame, so
 * its size is most of what the glass costs a phone. Told with fewer pixels
 * than the screen, it is smoothed out between them, and nothing of it shows:
 * a third of a level in 255 away from the original either way.
 */
export const BEND_RATIO = 0.75;

/** The rim: half white at its brightest, half a point wide, lit from a corner. */
const RIM_STRENGTH = 0.5;
const RIM_WIDTH = 0.5;

/** The rim is added to the light behind it on Android and laid over it here:
 *  a little stronger, it comes out the same over dark glass. */
const RIM_LAID_OVER = 1.15;

/** What an edge blurred by this many points on Android is as a standard
 *  deviation in pixels, on a screen with `ratio` pixels a point. */
const spread = (points: number, ratio: number) => 0.57735 * points * ratio + 0.5;

/** The most a screen with few pixels blurs by, in pixels: a small blur is
 *  worked out at the full size of the glass, and such a screen on a phone goes
 *  with a modest graphics card. */
const FEW_PIXELS = 2.5;
const BLURS_BY_THERE = 2;

/** The blur of the glass, in points of the page. */
export function blurOf(ratio: number): number {
  const wanted = spread(2, ratio);
  return (ratio < FEW_PIXELS ? Math.min(wanted, BLURS_BY_THERE) : wanted) / ratio;
}

/** A piece of glass, whatever its width: its height and the radius of its
 *  corners, in points. */
export interface Shape {
  height: number;
  radius: number;
}

/** Pixels of four bytes, line after line. */
export interface Drawn {
  columns: number;
  rows: number;
  pixels: Uint8ClampedArray<ArrayBuffer>;
}

/** Some columns of a piece `width` wide, from one point to another. */
export interface Columns {
  width: number;
  from: number;
  to: number;
}

/** The furthest anything is looked for, which the bend is told in halves of. */
export const furthest = (height: number) => Math.min(BENDS_BY, height / 2);

/** How wide the two ends of a piece are: past them, only the height counts.
 *  A whole number of pixels of the bend. */
export function endOf({ height, radius }: Shape): number {
  const counts = Math.max(softened(height, radius), Math.min(BENDS_OVER, height / 4)) + 1;
  return Math.ceil(counts / 4) * 4;
}

/** The corners as the direction of the bend follows them, rounder than they
 *  are, so that it turns gently. */
const softened = (height: number, radius: number) => Math.min(radius * 1.5, height / 2);

/** The share of a bell curve up to `at` standard deviations. */
function shareUpTo(at: number): number {
  const x = Math.abs(at) / Math.SQRT2;
  const t = 1 / (1 + 0.3275911 * x);
  const tail =
    ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t + 0.254829592) *
    t *
    Math.exp(-x * x);
  return at < 0 ? tail / 2 : 1 - tail / 2;
}

/** How each point of the glass bends what is behind it: how far away it looks,
 *  across in the red and down in the green, half being where it stands. */
export function bendOf(shape: Shape, columns: Columns): Drawn {
  const over = Math.min(BENDS_OVER, shape.height / 4);
  return drawn(shape, columns, BEND_RATIO, ({ depth, towardsX, towardsY }, pixel) => {
    // Further in the nearer the edge, along a quarter of a circle.
    const near = Math.max(0, 1 - depth / over);
    const share = 1 - Math.sqrt(1 - near * near);
    pixel[0] = (0.5 - (share * towardsX) / 2) * 255;
    pixel[1] = (0.5 - (share * towardsY) / 2) * 255;
    pixel[3] = 255;
  });
}

/** The rim that catches the light, drawn as finely as the screen shows it. */
export function rimOf(shape: Shape, columns: Columns, ratio: number): Drawn {
  const line = Math.ceil(RIM_WIDTH * ratio);
  const lineSpread = spread(RIM_WIDTH / 2, ratio);
  return drawn(shape, columns, ratio, ({ depth, towardsX, towardsY }, pixel) => {
    const pixels = depth * ratio;
    const lit =
      Math.abs(towardsX + towardsY) *
      Math.SQRT1_2 *
      (shareUpTo((line - pixels) / lineSpread) - shareUpTo((-line - pixels) / lineSpread));
    pixel[0] = 255;
    pixel[1] = 255;
    pixel[2] = 255;
    pixel[3] = RIM_STRENGTH * RIM_LAID_OVER * lit * 255;
  });
}

/** Where a point stands in the glass: how deep inside it, and the way out
 *  towards the nearest edge. */
interface Standing {
  depth: number;
  towardsX: number;
  towardsY: number;
}

function drawn(
  shape: Shape,
  { width, from, to }: Columns,
  ratio: number,
  colour: (at: Standing, pixel: [number, number, number, number]) => void,
): Drawn {
  const halfWidth = width / 2;
  const halfHeight = shape.height / 2;
  const radius = Math.min(shape.radius, halfWidth, halfHeight);
  const soft = Math.min(softened(shape.height, radius), halfWidth);

  const columns = Math.max(1, Math.round((to - from) * ratio));
  const rows = Math.max(1, Math.round(shape.height * ratio));
  const pixels = new Uint8ClampedArray(columns * rows * 4);
  // One of each for all the points, a large piece having a hundred thousand.
  const standing: Standing = { depth: 0, towardsX: 0, towardsY: 0 };
  const pixel: [number, number, number, number] = [0, 0, 0, 0];

  for (let row = 0; row < rows; row++) {
    const y = ((row + 0.5) * shape.height) / rows - halfHeight;
    for (let column = 0; column < columns; column++) {
      const x = from + ((column + 0.5) * (to - from)) / columns - halfWidth;

      const cornerX = Math.abs(x) - (halfWidth - radius);
      const cornerY = Math.abs(y) - (halfHeight - radius);
      standing.depth = Math.max(
        0,
        radius -
          Math.hypot(Math.max(cornerX, 0), Math.max(cornerY, 0)) -
          Math.min(Math.max(cornerX, cornerY), 0),
      );

      const outX = Math.abs(x) - (halfWidth - soft);
      const outY = Math.abs(y) - (halfHeight - soft);
      let across: number;
      let down: number;
      if (outX >= 0 || outY >= 0) {
        const far = Math.hypot(Math.max(outX, 0), Math.max(outY, 0)) || 1;
        across = Math.max(outX, 0) / far;
        down = Math.max(outY, 0) / far;
      } else {
        across = outX >= outY ? 1 : 0;
        down = 1 - across;
      }
      standing.towardsX = across * Math.sign(x);
      standing.towardsY = down * Math.sign(y);

      colour(standing, pixel);
      pixels.set(pixel, (row * columns + column) * 4);
    }
  }
  return { columns, rows, pixels };
}
