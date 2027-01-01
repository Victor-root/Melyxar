/*
 * What a press sets moving is drawn while the finger is still down, so that
 * there is nothing left to do but move it once the finger is lifted.
 *
 * A browser draws nothing of what is hidden, and shows no image of a thing that
 * moves until all of it is drawn: brought out and set off by the same press, it
 * came in two or three jolts, on any phone the first time. Made ready, it is in
 * its place at an opacity nobody sees.
 */

import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { RefObject } from "react";

/** How many images go by before it is taken to be drawn: the one it is in, and
 *  those the graphics card may still be at work on it for. A phone begins no
 *  other until it is done, so they are as long as it takes. */
const IMAGES_TO_DRAW = 4;

/** How long what was made ready waits for the finger to be lifted. Slid off or
 *  held for longer, the finger opens nothing. */
const WAITS_MS = 1500;

/**
 * Whether to have it ready, what to tell of a finger coming down on what sets
 * it moving, and what sets it off: at once where it is drawn, or as soon as it
 * is. A very short press, or a key, which no finger announces, then waits a few
 * images.
 */
export function useMadeReady(): [ready: boolean, makeReady: () => void, onceReady: (setOff: () => void) => void] {
  const [ready, setReady] = useState(false);
  const drawn = useRef(false);
  const waiting = useRef<(() => void) | null>(null);

  const go = useCallback((setOff: () => void) => {
    waiting.current = null;
    setReady(false);
    setOff();
  }, []);

  useEffect(() => {
    if (!ready) {
      return;
    }
    let images = 0;
    let frame = requestAnimationFrame(function begun() {
      images += 1;
      if (images < IMAGES_TO_DRAW) {
        frame = requestAnimationFrame(begun);
        return;
      }
      drawn.current = true;
      if (waiting.current) {
        go(waiting.current);
      }
    });
    const given = window.setTimeout(() => setReady(false), WAITS_MS);
    return () => {
      cancelAnimationFrame(frame);
      window.clearTimeout(given);
      drawn.current = false;
    };
  }, [ready, go]);

  const makeReady = useCallback(() => setReady(true), []);
  const onceReady = useCallback(
    (setOff: () => void) => {
      if (drawn.current) {
        go(setOff);
      } else {
        waiting.current = setOff;
        setReady(true);
      }
    },
    [go],
  );
  return [ready, makeReady, onceReady];
}

/**
 * For what comes in with no finger to say so beforehand, or is only made by the
 * press that asks for it: marked `data-unseen` for the image it is drawn in, and
 * left to come in from the next one on. `here` is whether it is in the page.
 */
export function useDrawnFirst(element: RefObject<HTMLElement | null>, here: boolean): void {
  useLayoutEffect(() => {
    const it = element.current;
    if (!here || !it) {
      return;
    }
    it.dataset.unseen = "";
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => delete it.dataset.unseen);
    });
    return () => cancelAnimationFrame(frame);
  }, [element, here]);
}
