/*
 * The cards of the rows of a page shown before, made in turn rather than all
 * at once.
 *
 * Going back to a page draws it again whole, before anything is shown: a home
 * page of eight rows is a hundred and sixty cards, most of them well below
 * the screen, and the frame of the way back waited for every one of them. So
 * a row whose size is known from the last time takes that room empty, exactly
 * the same width and height, and the rows on the screen are given their cards
 * before anything is drawn. The others follow one a frame, long before a hand
 * reaches them. A row never seen yet is made with its page, since nobody
 * knows the room it takes.
 */

import { startTransition, useCallback, useLayoutEffect, useState } from "react";
import type { RefObject } from "react";
import { flushSync } from "react-dom";

/** The room the cards of a row take, all of them side by side. */
export interface RowRoom {
  across: number;
  tall: number;
}

/** How many rows are remembered: those of a long evening. */
const ROWS_KEPT = 400;

const rooms = new Map<string, RowRoom>();

/** How far below the screen a row is made before anything is drawn, in
 *  heights of the window: the part of a page a first turn of the wheel shows. */
const JUST_BELOW = 0.25;

/** The rows of the page still waiting for their turn, in the order they
 *  stand. */
const waiting = new Map<HTMLElement, () => void>();
let looking = false;
let turn = 0;

function lookAtTheScreen() {
  looking = false;
  const reach = window.innerHeight * (1 + JUST_BELOW);
  const near = Array.from(waiting).filter(([row]) => {
    const { top, bottom } = row.getBoundingClientRect();
    return bottom > 0 && top < reach;
  });
  flushSync(() => near.forEach(([, make]) => make()));
  takeTurns();
}

function takeTurns() {
  if (turn !== 0 || waiting.size === 0) {
    return;
  }
  turn = requestAnimationFrame(() => {
    turn = 0;
    const next = waiting.entries().next().value;
    if (next) {
      const [row, make] = next;
      waiting.delete(row);
      startTransition(make);
    }
    takeTurns();
  });
}

/**
 * Whether the row called `name` has its cards yet, the room it keeps for them
 * until then, and what to call with its cards laid out to remember their
 * room. `atOnce` for a row that cannot wait.
 */
export function useRowTurn(
  track: RefObject<HTMLElement | null>,
  name: string,
  atOnce: boolean,
): { room: RowRoom | null; remember: () => void } {
  const known = `${window.innerWidth} ${name}`;
  const [room, setRoom] = useState(() => (atOnce ? null : (rooms.get(known) ?? null)));

  useLayoutEffect(() => {
    const element = track.current;
    if (!room || !element) {
      return;
    }
    waiting.set(element, () => setRoom(null));
    if (!looking) {
      looking = true;
      // Once the whole page is in place, put back where it was left.
      queueMicrotask(lookAtTheScreen);
    }
    return () => {
      waiting.delete(element);
    };
  }, [track, room]);

  const remember = useCallback(() => {
    const first = track.current?.firstElementChild;
    const last = track.current?.lastElementChild;
    if (room || !(first instanceof HTMLElement) || !(last instanceof HTMLElement)) {
      return;
    }
    rooms.delete(known);
    rooms.set(known, { across: last.offsetLeft + last.offsetWidth - first.offsetLeft, tall: first.offsetHeight });
    if (rooms.size > ROWS_KEPT) {
      rooms.delete(rooms.keys().next().value!);
    }
  }, [track, room, known]);

  return { room, remember };
}
