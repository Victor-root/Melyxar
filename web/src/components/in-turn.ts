/*
 * What a long list holds, made in turn rather than all at once.
 *
 * Every place of the list is taken from its first drawing, empty but for the
 * room it will need, so the page has its height and can be put back where it
 * was left. What stands on the screen is made before anything is drawn, what
 * the screen nears is made without waiting, and everything else follows a few
 * at a time while the page stands still.
 *
 * Made all at once, a playlist of a thousand songs or a library of two
 * thousand films held the page for a fifth of a second or more, nearly all of
 * it spent on what nobody was looking at.
 */

import { startTransition, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import { flushSync } from "react-dom";
import { scrollerOf } from "../landing";
import { firstBlockReaching } from "../letters";
import { isPageMoving, whenStill } from "../still";

/** How far from the screen a place is filled without waiting for its turn, in
 *  heights of the window. */
const NEAR = 1;

/** Which places are filled: the first so many, and the ones the screen reached
 *  before their turn. */
interface Made {
  name: string;
  first: number;
  reached: ReadonlySet<number>;
}

/** What a place still empty wears, for the list to know which one it is. */
export function waitingAt(place: number) {
  return { "data-waiting": place };
}

function placeOf(element: Element): number | null {
  const said = element.getAttribute("data-waiting");
  return said === null ? null : Number(said);
}

/**
 * Says which places of the list are to be filled. The places are the children
 * of `list`, in order, and the empty ones wear `waitingAt`.
 *
 * `first` are filled with the list and `step` more at each turn, a turn being
 * drawn as time allows. A list with another `name` is another list, and starts
 * again; one that only grows goes on.
 */
export function useMadeInTurn(
  list: RefObject<HTMLElement | null>,
  { count, first, step, name }: { count: number; first: number; step: number; name: string },
): (place: number) => boolean {
  const [state, setState] = useState<Made>(() => begun(name, first));
  const made = state.name === name ? state : begun(name, first);
  const change = useCallback(
    (to: (was: Made) => Made) => setState((was) => to(was.name === name ? was : begun(name, first))),
    [name, first],
  );
  const complete = made.first >= count;
  const holdsAny = count > 0;

  /* What is on the screen, before it is drawn: a page walked back to opens far
     down its list. Read once everything about this drawing is in place, the
     page having been put back where it was left included. */
  useLayoutEffect(() => {
    if (!holdsAny) {
      return;
    }
    let gone = false;
    queueMicrotask(() => {
      const element = list.current;
      if (gone || !element) {
        return;
      }
      const near = waitingOnScreen(element);
      if (near.length > 0) {
        flushSync(() => change((was) => reaching(was, near)));
      }
    });
    return () => {
      gone = true;
    };
  }, [list, change, holdsAny]);

  const scroller = useRef<HTMLElement | null>(null);
  useEffect(() => {
    const element = list.current;
    if (complete || !element) {
      return;
    }
    // Looked for once: finding it has the page styled there and then.
    scroller.current ??= scrollerOf(element);
    const watcher = new IntersectionObserver(
      (entries) => {
        const near = entries
          .filter((entry) => entry.isIntersecting)
          .map((entry) => placeOf(entry.target))
          .filter((place) => place !== null);
        if (near.length > 0) {
          change((was) => reaching(was, near));
        }
      },
      // Measured in the box the page scrolls in: a margin does not reach past
      // a box that scrolls on its own.
      { root: scroller.current, rootMargin: `${NEAR * 100}% 0px` },
    );
    for (const waiting of element.querySelectorAll(":scope > [data-waiting]")) {
      watcher.observe(waiting);
    }
    return () => watcher.disconnect();
  }, [list, change, count, complete]);

  useEffect(() => {
    if (complete) {
      return;
    }
    const fillMore = () => startTransition(() => change((was) => ({ ...was, first: was.first + step })));
    // Standing aside while the page moves: what nears the screen is made anyway.
    const frame = requestAnimationFrame(() => {
      if (!isPageMoving()) {
        fillMore();
      }
    });
    const stillAgain = whenStill(fillMore);
    return () => {
      cancelAnimationFrame(frame);
      stillAgain();
    };
  }, [made.first, complete, step, change]);

  return (place) => place < made.first || made.reached.has(place);
}

function begun(name: string, first: number): Made {
  return { name, first, reached: new Set() };
}

function reaching(was: Made, near: readonly number[]): Made {
  const fresh = near.filter((place) => place >= was.first && !was.reached.has(place));
  return fresh.length === 0 ? was : { ...was, reached: new Set([...was.reached, ...fresh]) };
}

/** The empty places standing on the screen. */
function waitingOnScreen(list: HTMLElement): number[] {
  const places = list.children;
  const footOf = (at: number) => places[at].getBoundingClientRect().bottom;
  const on: number[] = [];
  for (let at = firstBlockReaching(places.length, footOf, 0); at < places.length; at += 1) {
    if (places[at].getBoundingClientRect().top > window.innerHeight) {
      break;
    }
    const place = placeOf(places[at]);
    if (place !== null) {
      on.push(place);
    }
  }
  return on;
}
