/*
 * The ends of a row: whether it holds more beyond each of them, and who wears
 * the fade the cards give way in there.
 *
 * Worn by the frame of the row, the fade stays in its place whatever passes
 * under it. But a browser lays a whole box apart to fade it, on every frame,
 * and draws nothing of a box laid apart before it comes on the screen: each
 * row of a home page was drawn at the very moment it was scrolled into view,
 * which is where most of the frames lost on that page went, and a third of
 * the graphics card's work was putting the rows together.
 *
 * So the frame only wears it while the row itself goes sideways. The rest of
 * the time the one or two cards it falls on wear it, cut where the end stands
 * on them: drawn along with them, once, it costs a page going up and down
 * nothing at all.
 */

import { useCallback, useEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import { whenStill } from "../still";

/** How far in from an end a card is still touched by its fade, in points: the
 *  air before it, its length, and the light a card gives off past its edge. */
const REACHES = 150;

/** Where a card's left edge sits along the row, counted from the row's own
 *  beginning rather than from the screen: it does not change as the row
 *  moves, and it is the card's place rather than what is drawn, so a card
 *  grown under the pointer is still measured where it belongs. */
export function alongTheRow(card: HTMLElement, track: HTMLElement): number {
  return card.offsetLeft - track.offsetLeft;
}

/** Whether a card standing from `left` to `right` in what shows of a row,
 *  `wide` across, is touched by the fade of an end with more beyond it. */
export function isCut(left: number, right: number, wide: number, back: boolean, on: boolean): boolean {
  return (on && right > wide - REACHES && left < wide) || (back && left < REACHES && right > 0);
}

/** Tells the cards the ends fall on where these stand on them. */
function cutTheCards(track: HTMLElement, back: boolean, on: boolean): void {
  const wide = track.clientWidth;
  for (const card of Array.from(track.children) as HTMLElement[]) {
    const left = alongTheRow(card, track) - track.scrollLeft;
    const cut = isCut(left, left + card.offsetWidth, wide, back, on);
    card.toggleAttribute("data-cut", cut);
    if (cut) {
      card.style.setProperty("--view-left", `${-left}px`);
      card.style.setProperty("--view-right", `${wide - left}px`);
    }
  }
}

export interface RowEnds {
  /** Whether there is more before what shows, and more after it. */
  canGoBack: boolean;
  canGoOn: boolean;
  /** Whether the row is going sideways, or was a moment ago. */
  moving: boolean;
  /** To call as the row starts to move, and each time it has. */
  moves: () => void;
  /** To call whenever the row or what it holds changes size or place. */
  measure: () => void;
}

export function useRowEnds(track: RefObject<HTMLElement | null>): RowEnds {
  const [canGoBack, setCanGoBack] = useState(false);
  const [canGoOn, setCanGoOn] = useState(false);
  const [moving, setMoving] = useState(false);
  /* Set for as long as the row moves: what stops waiting for it to stand
     still. */
  const waiting = useRef<(() => void) | null>(null);

  const measure = useCallback(() => {
    const element = track.current;
    if (!element) {
      return;
    }
    // A pixel of slack: a scroll position is rarely a whole number.
    const back = element.scrollLeft > 1;
    const on = element.scrollLeft + element.clientWidth < element.scrollWidth - 1;
    setCanGoBack(back);
    setCanGoOn(on);
    if (!waiting.current) {
      cutTheCards(element, back, on);
    }
  }, [track]);

  const moves = useCallback(() => {
    if (waiting.current) {
      return;
    }
    setMoving(true);
    waiting.current = whenStill(() => {
      waiting.current?.();
      waiting.current = null;
      measure();
      setMoving(false);
    });
  }, [measure]);

  useEffect(() => () => waiting.current?.(), []);

  return { canGoBack, canGoOn, moving, moves, measure };
}
