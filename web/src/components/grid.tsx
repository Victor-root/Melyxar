/*
 * The grid of cards, and the way a keyboard moves through it.
 *
 * Two things are deliberate here. The arrow keys move between cards the way
 * the eye does, which is what makes the interface usable from an armchair
 * rather than only from a desk. And the grid never asks how many rows there
 * are: it reads how many columns the stylesheet made at the width it is drawn
 * at, so it stays right at every width without a single measurement being
 * hard coded.
 *
 * The cards are held in blocks of a few whole rows, each one a grid of its
 * own laid out the same way, which the browser skips while it is off the
 * screen. Held in one grid, every card that came into view had the whole grid
 * laid out again, thousands of cards of it for a large library: measured on
 * three thousand films slowed four times, a fifth of a second for every frame
 * of a scroll, and a tenth of that once in blocks. A block is cut from whole
 * rows, so the rows read on from one block to the next as they did in one
 * grid.
 *
 * Every block takes its place at once, at the height its rows are guessed at,
 * and is given its cards after: the ones on the screen before anything is
 * drawn, the ones it nears as it is scrolled, and all the others a hundred or
 * so at a time, each time without holding the screen. Made all at once, a
 * library of sixteen hundred films held a slow phone for three seconds before
 * its first card showed, nearly all of it spent making cards a long way below
 * the screen.
 */

import { Children, isValidElement, memo, startTransition, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import { flushSync } from "react-dom";
import { useFetchingAhead } from "./card";
import type { CardShape } from "./card";
import { useReachEnd } from "./reach-end";
import { scrollerOf } from "../landing";
import { firstBlockReaching } from "../letters";
import { isPageMoving, whenStill } from "../still";

/** How many rows of cards a block holds: about a screen of them. */
const ROWS_A_BLOCK = 3;

/** How many blocks a grid at the top of its page is first made with. */
const BLOCKS_FIRST = 2;

/** How many cards are made at a time below the screen: few enough that putting
 *  them in the page never holds a frame. */
const CARDS_A_STEP = 120;

/** How far from the screen a block is given its cards without waiting for its
 *  turn, in heights of the window. */
const NEAR = 1;

/** How a grid is laid out: by the shape of the cards it holds, smaller
 *  posters than a card has, the covers of music, or one work to a line. */
export type GridShape = CardShape | "compact" | "covers" | "list";

interface GridProps {
  children: ReactNode;
  /** How it is laid out, which sets how wide a column is. */
  shape?: GridShape;
  /** Called when the viewer nears the end, to fetch what follows. */
  onReachEnd?: () => void;
  /** Whether there is anything left to fetch. */
  hasMore?: boolean;
}

export function Grid({ children, onReachEnd, hasMore, shape = "standing" }: GridProps) {
  const grid = useRef<HTMLDivElement>(null);
  const sentinel = useRef<HTMLDivElement>(null);
  const columns = useColumns(grid, shape);

  /* Everything the grid holds must draw something: a block cut short by a
     card that drew nothing would end on a row with a hole in it. */
  const items = useMemo(() => Children.toArray(children), [children]);
  const blocks = useMemo(() => {
    if (columns === null) {
      return [];
    }
    const size = columns * ROWS_A_BLOCK;
    const cut: ReactNode[][] = [];
    for (let start = 0; start < items.length; start += size) {
      cut.push(items.slice(start, start + size));
    }
    return cut;
  }, [items, columns]);
  const isMade = useBlocksMade(grid, blocks.length, columns, `${shape} ${keyOf(items[0])}`);

  useFetchingAhead(grid);

  // The next page is fetched when the end comes into view rather than when the
  // viewer hits the bottom, so the grid grows before it runs out.
  useReachEnd(sentinel, hasMore ? (onReachEnd ?? null) : null, 600);

  const onKeyDown = useCallback((event: React.KeyboardEvent<HTMLDivElement>) => {
    const container = grid.current;
    if (!container) {
      return;
    }
    const cards = Array.from(
      container.querySelectorAll<HTMLElement>("[data-card]"),
    );
    const current = cards.indexOf(document.activeElement as HTMLElement);
    if (current < 0) {
      return;
    }

    let next: number | null = null;
    switch (event.key) {
      case "ArrowRight":
        next = current + 1;
        break;
      case "ArrowLeft":
        next = current - 1;
        break;
      case "ArrowDown":
        next = current + (columns ?? 1);
        break;
      case "ArrowUp":
        next = current - (columns ?? 1);
        break;
      case "Home":
        next = 0;
        break;
      case "End":
        next = cards.length - 1;
        break;
      default:
        return;
    }

    if (next === null || next < 0 || next >= cards.length) {
      // Walking off the edge does nothing rather than wrapping around, which
      // would leave the eye somewhere it did not ask to be.
      return;
    }
    event.preventDefault();
    cards[next].focus();
    cards[next].scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [columns]);

  /* One box holding both, so the end is always under the last card. Left
     loose beside it, the end became a neighbour of whatever the grid was set
     beside, the letters, and sat at the top of the page: always in view, it
     either fetched the whole library at once or never fetched again. */
  return (
    <div>
      <div className={`grid grid-${shape}`} ref={grid} onKeyDown={onKeyDown}>
        {blocks.map((held, at) => (
          <Block key={at} held={held} rows={Math.ceil(held.length / (columns ?? 1))} shape={shape} made={isMade(at)} />
        ))}
      </div>
      <div ref={sentinel} aria-hidden="true" />
    </div>
  );
}

/** One block: a few whole rows, or the room they will take. */
const Block = memo(function Block({
  held,
  rows,
  shape,
  made,
}: {
  held: ReactNode[];
  rows: number;
  shape: GridShape;
  made: boolean;
}) {
  return (
    <div
      className={`grid grid-${shape} grid-block${made ? "" : " grid-block-waiting"}`}
      style={{ ["--rows" as string]: rows }}
    >
      {made && held}
    </div>
  );
});

function keyOf(item: ReactNode): string | null {
  return isValidElement(item) ? item.key : null;
}

/** Which blocks have their cards: the first so many, and the ones the screen
 *  reached before their turn. */
interface Made {
  grid: string;
  first: number;
  reached: ReadonlySet<number>;
}

/**
 * Says which of the grid's blocks have their cards: the first few, the ones
 * near the screen, then more at each step until all of them do. A step is made
 * as a transition, which the browser breaks up so that a finger on the screen
 * is answered meanwhile, and the next waits for a frame to have been drawn and
 * for the page to stand still.
 *
 * A grid given cards of its own, or laid out another way, which `name` says,
 * starts again. Cards fetched as the page nears the end of the grid are made
 * as they come.
 */
function useBlocksMade(
  grid: RefObject<HTMLDivElement | null>,
  count: number,
  columns: number | null,
  name: string,
): (at: number) => boolean {
  const [state, setState] = useState<Made>(() => madeFirst(name));
  const made = state.grid === name ? state : madeFirst(name);
  const change = useCallback(
    (to: (was: Made) => Made) => setState((was) => to(was.grid === name ? was : madeFirst(name))),
    [name],
  );
  const complete = made.first >= count;

  /* The blocks on the screen, before it is drawn: a page walked back to opens
     far down its grid. Read once everything about this drawing is in place,
     the page having been put back where it was left included. */
  useLayoutEffect(() => {
    if (count === 0) {
      return;
    }
    let gone = false;
    queueMicrotask(() => {
      const element = grid.current;
      if (gone || !element) {
        return;
      }
      const near = blocksOnScreen(element);
      if (near.length > 0) {
        flushSync(() => change((was) => reaching(was, near)));
      }
    });
    return () => {
      gone = true;
    };
  }, [grid, change, count === 0]);

  const scroller = useRef<HTMLElement | null>(null);
  useEffect(() => {
    const element = grid.current;
    if (complete || !element) {
      return;
    }
    // Looked for once: finding it has the page styled there and then.
    scroller.current ??= scrollerOf(element);
    const watcher = new IntersectionObserver(
      (entries) => {
        const blocks = Array.from(element.children);
        const near = entries.filter((entry) => entry.isIntersecting).map((entry) => blocks.indexOf(entry.target));
        if (near.length > 0) {
          change((was) => reaching(was, near));
        }
      },
      // Measured in the box the page scrolls in: a margin does not reach past
      // a box that scrolls on its own.
      { root: scroller.current, rootMargin: `${NEAR * 100}% 0px` },
    );
    for (const waiting of element.querySelectorAll(":scope > .grid-block-waiting")) {
      watcher.observe(waiting);
    }
    return () => watcher.disconnect();
  }, [grid, change, count, complete]);

  useEffect(() => {
    if (complete || columns === null) {
      return;
    }
    const step = Math.ceil(CARDS_A_STEP / (columns * ROWS_A_BLOCK));
    const makeMore = () => startTransition(() => change((was) => ({ ...was, first: was.first + step })));
    // Standing aside while the page moves: what nears the screen is made anyway.
    const frame = requestAnimationFrame(() => {
      if (!isPageMoving()) {
        makeMore();
      }
    });
    const stillAgain = whenStill(makeMore);
    return () => {
      cancelAnimationFrame(frame);
      stillAgain();
    };
  }, [made.first, complete, columns, change]);

  return (at) => at < made.first || made.reached.has(at);
}

function madeFirst(name: string): Made {
  return { grid: name, first: BLOCKS_FIRST, reached: new Set() };
}

function reaching(was: Made, near: readonly number[]): Made {
  const fresh = near.filter((at) => at >= was.first && !was.reached.has(at));
  return fresh.length === 0 ? was : { ...was, reached: new Set([...was.reached, ...fresh]) };
}

/** The blocks still waiting for their cards that stand on the screen. */
function blocksOnScreen(grid: HTMLElement): number[] {
  const blocks = grid.children;
  const bottomOf = (at: number) => blocks[at].getBoundingClientRect().bottom;
  const on: number[] = [];
  for (let at = firstBlockReaching(blocks.length, bottomOf, 0); at < blocks.length; at += 1) {
    if (blocks[at].getBoundingClientRect().top > window.innerHeight) {
      break;
    }
    on.push(at);
  }
  return on;
}

/** The columns last read for each shape of card, so a grid opened again is
 *  cut into blocks of the right size from its first drawing. A grid of a shape
 *  never read yet holds no card until its columns are read, still before the
 *  frame is drawn: cut by a guess, every card was made twice, once in the
 *  blocks of the guess and again in the right ones. */
const counted = new Map<GridShape, number>();

/**
 * How many cards fit on a row, as the stylesheet laid the grid out at the
 * width it has: the tracks it made, read back. Read again whenever the grid
 * changes width, and put in place before the frame is drawn, so the blocks
 * never show a row cut in two.
 */
function useColumns(grid: RefObject<HTMLDivElement | null>, shape: GridShape): number | null {
  const [read, setRead] = useState(() => ({ shape, columns: counted.get(shape) ?? null }));
  useLayoutEffect(() => {
    const element = grid.current;
    if (!element) {
      return;
    }
    const measure = () => {
      const tracks = getComputedStyle(element)
        .gridTemplateColumns.split(" ")
        .filter((track) => track.endsWith("px")).length;
      if (tracks > 0) {
        counted.set(shape, tracks);
        setRead((was) => (was.shape === shape && was.columns === tracks ? was : { shape, columns: tracks }));
      }
    };
    measure();
    const watcher = new ResizeObserver(() => flushSync(measure));
    watcher.observe(element);
    return () => watcher.disconnect();
  }, [grid, shape]);
  /* The grid laid out another way is cut by the columns last read for that
     way from the render that changes it: cut by those of the way it was laid
     out before, every card was made twice, once in blocks of the old size and
     again in the new ones once they were read. */
  return read.shape === shape ? read.columns : (counted.get(shape) ?? null);
}
