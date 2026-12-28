/*
 * A piece of glass cut into its corners and its sides.
 *
 * Whatever its size, a corner is the same corner, and a side the same line
 * drawn out: cut that way, a piece can change size without anything being
 * worked out again, and a whole window is told with a few small pictures
 * rather than one as large as itself.
 *
 * A piece too low to have a side between its corners is cut along its width
 * alone, one too narrow along its height alone.
 */

import { cornerOf } from "./bend";
import type { Part, Piece } from "./bend";

/** How much of a side is drawn, to be drawn out: a whole number of pixels of
 *  the bend. */
const SIDE = 4;

/** Where a cut stands along one direction: held to its start, held to its
 *  end, or drawn out between the two, in points; or all of it. */
export type Along = "start" | "end" | "between" | "all";

export interface Slice {
  /** What is drawn, of the model rather than of the piece. */
  part: Part;
  across: Along;
  down: Along;
}

export interface Cut {
  /** The smallest piece with the same corners and sides, which the slices are
   *  parts of. */
  model: Piece;
  corner: number;
  /** The sides first, so that the corners are laid over them. */
  slices: Slice[];
}

export function cutOf(piece: Piece): Cut {
  const corner = cornerOf(piece);
  const least = 2 * corner + SIDE;
  const wide = piece.width >= least;
  const tall = piece.height >= least;
  const model = {
    ...piece,
    width: wide ? least : piece.width,
    height: tall ? least : piece.height,
  };

  const parts = (cut: boolean, whole: number) =>
    cut
      ? {
          between: [corner, corner + SIDE] as const,
          start: [0, corner] as const,
          end: [whole - corner, whole] as const,
        }
      : { all: [0, whole] as const };
  const across = Object.entries(parts(wide, model.width)) as [Along, readonly [number, number]][];
  const down = (Object.entries(parts(tall, model.height)) as [Along, readonly [number, number]][]).filter(
    ([along]) => !(piece.flush === "top" && along === "start") && !(piece.flush === "bottom" && along === "end"),
  );

  const slices: Slice[] = [];
  for (const [rows, [top, bottom]] of down) {
    for (const [columns, [left, right]] of across) {
      // The middle of a piece cut both ways neither bends nor is lit.
      if (rows !== "between" || columns !== "between") {
        slices.push({ part: { left, top, right, bottom }, across: columns, down: rows });
      }
    }
  }
  return { model, corner, slices };
}

/** Where a slice is laid on the piece itself, along one direction. */
export function laid(along: Along, corner: number, whole: number, flushStart = false, flushEnd = false) {
  const from = flushStart ? 0 : corner;
  const to = whole - (flushEnd ? 0 : corner);
  switch (along) {
    case "all":
      return { at: 0, long: whole };
    case "start":
      return { at: 0, long: corner };
    case "end":
      return { at: whole - corner, long: corner };
    case "between":
      return { at: from, long: to - from };
  }
}
