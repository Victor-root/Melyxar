/*
 * What gives way in the row under the bar when the window is too narrow for
 * all of it, and the watch that decides how much has to.
 *
 * Nothing is ever lost: what gives way first is what tells rather than does
 * (when the film ends, then the sound slider, the sound button staying), and
 * after that each button moves into the menu at the end of the row, the least
 * reached for first. The transport and the way out of fullscreen never move.
 * Measured rather than chosen by width: the row holds what the arrangement and
 * the film put in it, which no width written down can know.
 */

import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Control } from "./arrangement";

/** The slider of the sound, which is not a control of its own: its button
 *  stays, and the sound is still set by its keys. */
export type Loudness = "loudness";

export type GivingWay = Control | Loudness;

/** What gives way, in order, as the room runs out. */
export const GIVES_WAY: readonly GivingWay[] = [
  "ends_at",
  "loudness",
  "info",
  "cast",
  "chapters",
  "favourite",
  "episodes",
  "corner",
  "settings",
  "audio",
  "subtitles",
  "previous_chapter",
  "next_chapter",
  "previous_episode",
  "next_episode",
];

/** What a phone puts away whatever its room: its row was drawn without them. */
const A_PHONE_PUTS_AWAY: readonly GivingWay[] = ["info", "cast", "chapters", "favourite"];

/** What gives way only by not being drawn, having nothing to do from a menu. */
const ONLY_HIDDEN: readonly GivingWay[] = ["ends_at", "loudness"];

/** The steps the row can take, of what it holds. */
export function stepsOf(held: readonly Control[]): GivingWay[] {
  return GIVES_WAY.filter((one) => held.includes(one === "loudness" ? "volume" : one));
}

/** What has given way once `level` steps are taken. */
export function givenWay(level: number, held: readonly Control[]): GivingWay[] {
  return stepsOf(held).slice(0, Math.max(0, level));
}

/** How many steps a phone takes before anything is measured. */
export function phoneFloor(held: readonly Control[]): number {
  const steps = stepsOf(held);
  const last = Math.max(-1, ...A_PHONE_PUTS_AWAY.map((one) => steps.indexOf(one)));
  return last + 1;
}

/** What of what has given way is listed in the menu, in the row's order. */
export function inTheMenu(away: readonly GivingWay[], held: readonly Control[]): Control[] {
  return held.filter((one) => away.includes(one) && !ONLY_HIDDEN.includes(one));
}

/**
 * Whether a separator is drawn: only between two things that are, since a line
 * with nothing on one side of it separates nothing. `menuAt` is where the menu
 * stands in the place, or -1.
 */
export function separates(place: readonly Control[], at: number, away: readonly GivingWay[], menuAt: number): boolean {
  const drawn = (one: Control) => one !== "separator" && !away.includes(one);
  const before = place.slice(0, at).some(drawn) || (menuAt !== -1 && menuAt < at);
  const after = place.slice(at + 1).some(drawn) || menuAt > at;
  return before && after;
}

/** How wide what a place holds stands, side by side with its gaps. Added up
 *  from its pieces rather than read off its scrolling width, which counts the
 *  hints its buttons hold ready beside them, hidden. */
function widthHeld(place: Element): number {
  const gap = Number.parseFloat(getComputedStyle(place).columnGap) || 0;
  const shown = ([...place.children] as HTMLElement[])
    .map((piece) => ({ piece, style: getComputedStyle(piece) }))
    .filter(({ style }) => style.display !== "none");
  return shown.reduce((sum, { piece, style }, at) => {
    const margins = (Number.parseFloat(style.marginLeft) || 0) + (Number.parseFloat(style.marginRight) || 0);
    return sum + piece.offsetWidth + margins + (at > 0 ? gap : 0);
  }, 0);
}

/** How wide the row needs to be for all it holds: its places side by side, or
 *  the widest of them where they stand one above the other. */
function widthWanted(row: HTMLElement): number {
  const style = getComputedStyle(row);
  const places = [...row.children].map(widthHeld);
  if (style.flexDirection === "column") {
    return Math.max(0, ...places);
  }
  const gap = Number.parseFloat(style.columnGap) || 0;
  return places.reduce((sum, width) => sum + width, 0) + gap * Math.max(0, places.length - 1);
}

/**
 * How many steps the row has to take, watched on the row itself.
 *
 * Its places stand side by side, or one above the other on a phone held
 * upright, so the row is crowded when it runs wider than itself or when one of
 * its places does. Crowded, it takes a step and is looked at again before
 * anything is painted; with room again, it takes back the last step once the
 * width that step was taken at is there. That width is remembered rather than
 * guessed, so a row standing on the edge never flickers from one to the other.
 */
export function useCrowding(row: React.RefObject<HTMLElement | null>, steps: number, floor: number): number {
  const [level, setLevel] = useState(floor);
  const now = useRef(level);
  now.current = level;
  /** The width the row needed at each step, when it was found too narrow. */
  const needed = useRef<number[]>([]);

  // Another arrangement or another shape of screen starts again from the floor.
  useEffect(() => {
    needed.current = [];
    setLevel(floor);
  }, [floor, steps]);

  const look = useCallback(() => {
    const element = row.current;
    if (!element) {
      return;
    }
    const room = element.clientWidth;
    const wanted = widthWanted(element);
    const crowded = wanted > room + 1;
    const at = now.current;
    if (crowded) {
      if (at < steps) {
        needed.current[at] = wanted;
        setLevel(at + 1);
      }
      return;
    }
    const back = needed.current[at - 1];
    if (at > floor && back !== undefined && back <= room) {
      setLevel(at - 1);
    }
  }, [row, steps, floor]);

  // Looked at again after every step, before it is painted: a step that drew
  // nothing narrower changes no size, and nothing else would look again.
  useLayoutEffect(look, [look, level]);

  useEffect(() => {
    const element = row.current;
    if (!element) {
      return;
    }
    const watch = new ResizeObserver(look);
    watch.observe(element);
    for (const place of element.children) {
      watch.observe(place);
    }
    return () => watch.disconnect();
  }, [row, look]);

  return Math.min(Math.max(level, floor), steps);
}
