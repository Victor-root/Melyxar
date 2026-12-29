/*
 * Whether a hand has come to a card, by the pointer or the keyboard, for what
 * is made only then and kept from then on.
 *
 * Not in the middle of a scroll, for the reason lit.ts gives: what is made
 * has the page laid out again, and the next card found under the pointer.
 */

import { useRef, useState } from "react";
import { onceScrolled } from "../still";

export interface Reached {
  reached: boolean;
  /** To call when the pointer enters. A finger reaches nothing: a touch
   *  screen has nothing to show under it. */
  enter: (event: React.PointerEvent) => void;
  /** To call when the pointer leaves. */
  leave: () => void;
  /** To call when the keyboard comes to it. */
  reach: () => void;
}

export function useReached(): Reached {
  const [reached, setReached] = useState(false);
  const giveUp = useRef<(() => void) | null>(null);
  const reach = () => setReached(true);
  return {
    reached,
    enter: (event) => {
      if (event.pointerType !== "touch") {
        giveUp.current = onceScrolled(reach);
      }
    },
    leave: () => giveUp.current?.(),
    reach,
  };
}
