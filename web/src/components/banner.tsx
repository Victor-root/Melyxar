/*
 * A banner across the top of a page: a few works, shown one at a time and full
 * width, each over its own picture. The home page opens on one, and so does
 * the page of requests; what is said of each work is theirs to say.
 *
 * It moves on by itself, slowly, and stops the moment anybody touches it. A
 * banner that carries on sliding while somebody is reading it is a banner
 * that reads its own text out from under them, and one that slides while the
 * pointer is over its buttons is a banner that changes what a click is about
 * to do.
 */

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { useLocation } from "react-router-dom";
import type { Picture } from "../api";
import { ChevronLeftIcon, ChevronRightIcon } from "../icons";
import { keep, recall } from "../kept";
import { useSettings } from "../settings";
import { useShownPicture } from "./picture";

/** One work of a banner: what it is told from the others by, its name, and
 *  its wide picture, or its own colour until that comes. */
export interface BannerItem {
  key: string;
  title: string;
  backdrop: Picture[];
  color?: string | null;
}

/** What is said of the work in front. The synopsis is apart, because it is
 *  given what room the rest leaves. */
export interface BannerWords {
  above: ReactNode;
  overview: string | null;
  buttons: ReactNode;
  below?: ReactNode;
}

/** How long one work stands before the next takes its place. */
const EACH_STANDS_FOR = 9000;

/**
 * The fewest lines of synopsis worth drawing, and the most.
 *
 * One line, cut short, is still a synopsis beginning, so the synopsis is
 * drawn whenever a single line of it will go in. It goes only where not even
 * that fits, which is the one case where drawing it means pushing the buttons
 * off the foot of the banner. Over a dozen it stops being what the film is
 * about and becomes the whole of the page: a banner set to fill a tall screen
 * would otherwise hand over thirty lines of it.
 */
const FEWEST_LINES = 1;
const MOST_LINES = 12;

/**
 * How many whole lines fit in the room left over, and none at all when not
 * even one does.
 *
 * Whole ones: a box given the room for three lines and a third draws the
 * third one cut off along the middle of its letters, and a banner is the one
 * place on the screen where that is unmissable. The text that will not fit is
 * cut short with an ellipsis, which the stylesheet does; this only says how
 * many lines there are to cut it to.
 *
 * Exported for its own test: it is the one piece of arithmetic here whose
 * answer nobody can check by looking at the screen, since a banner that shows
 * one line too few looks exactly like a banner with a short synopsis.
 */
export function linesThatFit(room: number, lineHeight: number): number {
  if (!(lineHeight > 0)) {
    return FEWEST_LINES;
  }
  const fit = Math.floor(room / lineHeight);
  return fit < FEWEST_LINES ? 0 : Math.min(fit, MOST_LINES);
}

/**
 * What is left of the block for the synopsis: the block's own room, less each
 * of the other lines with its margins, less one gap between every two of
 * them.
 *
 * Nothing here knows about the bar at the top of the screen. The block keeps
 * clear of it with a padding of its own, so what is measured here is already
 * room the bar cannot be standing in.
 *
 * The synopsis itself is left out of the sum on purpose. That is what makes
 * the answer the same whether it is drawn long, short or not at all, and so
 * what stops the sum chasing its own result round in a circle.
 */
function roomLeftOver(box: HTMLElement, text: HTMLElement): number {
  const around = getComputedStyle(box);
  const others = (Array.from(box.children) as HTMLElement[]).filter(
    (child) => child !== text,
  );

  let room =
    box.clientHeight - parseFloat(around.paddingTop) - parseFloat(around.paddingBottom);
  for (const other of others) {
    const its = getComputedStyle(other);
    room -= other.offsetHeight + parseFloat(its.marginTop) + parseFloat(its.marginBottom);
  }
  return room - (parseFloat(around.rowGap) || 0) * others.length;
}

/** How far a finger has to travel sideways to turn the banner over, and how
 *  much more sideways than up it has to be: a page being scrolled is not a
 *  banner being turned. */
const SWIPE_FAR = 50;
const SWIPE_FLAT = 1.5;

export function Banner<Item extends BannerItem>({
  items,
  label,
  className,
  words: wordsOf,
}: {
  items: Item[];
  /** What the banner is, said to a screen reader. */
  label: string;
  className?: string;
  words: (item: Item) => BannerWords;
}) {
  const { t } = useSettings();
  /* Where the banner stood and whether a hand had stopped it, kept for this
     visit of the page: walked back to from a work opened from it, the banner
     carries on from the same picture as though nobody had left. */
  const standing = `hero-at:${useLocation().key}`;
  const [at, setAt] = useState(() => recall<number>(standing)?.value ?? 0);
  /* Set by the first touch of any kind and never unset: a banner that starts
     moving again the moment somebody looks away is worse than one that never
     moved, because it moves exactly when nobody is watching for it. */
  const [held, setHeld] = useState(() => recall<boolean>(`${standing}:held`)?.value ?? false);
  useEffect(() => {
    keep(standing, at);
    keep(`${standing}:held`, held);
  }, [standing, at, held]);
  /* The last picture asked for so far. The one in front and the one after
     it, to begin with: that is all the banner needs to move on without a
     hole, and the others would only stand in the queue in front of the
     posters of the rows, at the width of the whole screen. */
  const [farthest, setFarthest] = useState(1);
  const holder = useRef<HTMLElement>(null);
  const words = useRef<HTMLDivElement>(null);
  const synopsis = useRef<HTMLParagraphElement>(null);
  const [lines, setLines] = useState(FEWEST_LINES + 1);
  const touched = useRef<{ x: number; y: number } | null>(null);

  const many = items.length > 1;
  /* Nothing at all while the banner holds nothing, which is answered further
     down by drawing nothing at all. It is worked out up here because the sum
     below is redone whenever it changes. */
  const shown = items[Math.min(at, items.length - 1)];

  /* Turning only while it can be seen: scrolled away, each turn still drew
     the page again and read the words of the next work for nobody. */
  const [inView, setInView] = useState(true);
  useEffect(() => {
    const element = holder.current;
    if (!element) {
      return;
    }
    const watcher = new IntersectionObserver(([entry]) => setInView(entry.isIntersecting));
    watcher.observe(element);
    return () => watcher.disconnect();
  }, [many]);

  /* Each press anywhere gives the one shown its whole time again: a turn is a
     picture to unpack and draw, and would stall whatever the press set moving,
     a sheet coming down or the page under the finger. */
  useEffect(() => {
    if (!many || held || !inView) {
      return;
    }
    let step = 0;
    const startOver = () => {
      window.clearInterval(step);
      step = window.setInterval(() => setAt((was) => (was + 1) % items.length), EACH_STANDS_FOR);
    };
    startOver();
    window.addEventListener("pointerdown", startOver, true);
    return () => {
      window.clearInterval(step);
      window.removeEventListener("pointerdown", startOver, true);
    };
  }, [many, held, inView, items.length]);

  useEffect(() => setFarthest((was) => Math.max(was, at + 1)), [at]);

  // Somebody who asked their system for less movement is not shown a banner
  // that moves on by itself at all.
  useEffect(() => {
    const asked = window.matchMedia("(prefers-reduced-motion: reduce)");
    if (asked.matches) {
      setHeld(true);
    }
  }, []);

  /*
   * How many lines of synopsis there is room for, worked out again whenever
   * anything it depends on moves: the window, the height the banner is set
   * to, the work being shown, a drawn title arriving, a quotation that runs
   * to three lines on one work and to none on the next.
   *
   * Watching every part of the block rather than only the block itself, since
   * the block is as tall as the banner and stays that way while what is
   * inside it changes. The synopsis is watched too and costs nothing: the sum
   * leaves it out, so it lands on the same answer and stops there.
   */
  useLayoutEffect(() => {
    const box = words.current;
    const text = synopsis.current;
    if (!box || !text) {
      return;
    }
    const reckon = () =>
      setLines(
        linesThatFit(roomLeftOver(box, text), parseFloat(getComputedStyle(text).lineHeight)),
      );

    const watch = new ResizeObserver(reckon);
    watch.observe(box);
    for (const child of Array.from(box.children)) {
      watch.observe(child);
    }
    return () => watch.disconnect();
  }, [shown]);

  if (items.length === 0) {
    return null;
  }
  const said = wordsOf(shown);

  const go = (to: number) => {
    setHeld(true);
    setAt((to + items.length) % items.length);
  };

  /* A finger drawn across the banner turns it over, to the left for the next
     and to the right for the one before. Where the finger went down is all
     that is kept: the page itself is left to the browser, which keeps the
     vertical scrolling and gives this the sideways one. */
  const swipe = {
    onPointerDown: (event: React.PointerEvent) => {
      touched.current =
        many && event.pointerType === "touch" ? { x: event.clientX, y: event.clientY } : null;
    },
    onPointerUp: (event: React.PointerEvent) => {
      const from = touched.current;
      touched.current = null;
      if (!from) {
        return;
      }
      const across = event.clientX - from.x;
      const up = event.clientY - from.y;
      if (Math.abs(across) >= SWIPE_FAR && Math.abs(across) >= Math.abs(up) * SWIPE_FLAT) {
        go(across < 0 ? at + 1 : at - 1);
      }
    },
    onPointerCancel: () => {
      touched.current = null;
    },
  };

  /* Where it is in the five, drawn twice for the two places it stands: in
     the corner beside the arrows, and on a phone, which draws no arrows, at
     the end of the row of buttons. Each is shown where it belongs and the
     other not at all. */
  const dots = (
    <div className="hero-dots">
      {items.map((item, rank) => (
        <button
          key={item.key}
          type="button"
          className={`hero-dot${rank === at ? " hero-dot-on" : ""}`}
          aria-label={item.title}
          aria-current={rank === at}
          onClick={() => go(rank)}
        />
      ))}
    </div>
  );

  return (
    <section
      className={`hero${className ? ` ${className}` : ""}`}
      ref={holder}
      aria-label={label}
      onPointerEnter={() => setHeld(true)}
      onFocusCapture={() => setHeld(true)}
      {...swipe}
    >
      {/* Every one of them is drawn, and only the one in front is shown: the
          next picture is then already in the browser when the banner moves
          on, so it changes rather than blinking through a hole. Each is
          asked for one step ahead of being shown, and all of them the moment
          somebody takes the banner in hand, when any of them can be picked.

          All of them under one box, which is what wears the fade at the
          banner's foot. Worn by each picture instead, the same fade was
          five of them, and a browser keeps a layer of its own for every
          box it has to fade out. */}
      <div className="hero-pictures">
        {items.map((item, rank) => (
          <BannerBackdrop
            key={item.key}
            item={item}
            shown={rank === at}
            wanted={held || rank <= farthest}
          />
        ))}
      </div>

      <div
        className="hero-words"
        ref={words}
        style={{ ["--hero-lines" as string]: lines }}
      >
        {said.above}

        {said.overview && (
          <p
            className={`hero-overview${lines === 0 ? " hero-overview-no-room" : ""}`}
            ref={synopsis}
          >
            {said.overview}
          </p>
        )}

        <div className="hero-buttons">
          {said.buttons}
          {many && <div className="hero-dots-slot">{dots}</div>}
        </div>

        {said.below}
      </div>

      {/* Where it is in the five and the two ways to move through them, in
          one place at the bottom corner. Over the picture rather than over
          the words, and never again across the middle of the banner, where
          an arrow sat between somebody and what they were reading. */}
      {many && (
        <div className="hero-steps">
          <button
            type="button"
            className="hero-step"
            aria-label={t("home.hero.previous")}
            onClick={() => go(at - 1)}
          >
            <ChevronLeftIcon size={26} />
          </button>

          {dots}

          <button
            type="button"
            className="hero-step"
            aria-label={t("home.hero.next")}
            onClick={() => go(at + 1)}
          >
            <ChevronRightIcon size={26} />
          </button>
        </div>
      )}
    </section>
  );
}

/** The wide picture behind one work, or its own colour when it has none or
 *  it is not asked for yet. */
function BannerBackdrop({ item, shown, wanted }: { item: BannerItem; shown: boolean; wanted: boolean }) {
  const { picture, itDidNotLoad } = useShownPicture(item.backdrop);

  return (
    <div
      className={`hero-backdrop${shown ? " hero-backdrop-shown" : ""}`}
      style={{ ["--card-color" as string]: item.color ?? "var(--surface-raised)" }}
      aria-hidden={!shown}
    >
      {picture && wanted && (
        <img
          src={picture.src}
          srcSet={picture.srcSet}
          sizes="100vw"
          alt=""
          decoding="async"
          /* The one in front is the largest thing on the page and the first
             thing looked at; the ones behind it wait for the posters. */
          fetchPriority={shown ? "high" : "low"}
          onError={itDidNotLoad}
        />
      )}
    </div>
  );
}

/** A title as its own designers drew it, or written out when there is none: a
 *  work nobody drew one for still has a name. */
export function BannerTitle({ name, logo }: { name: string; logo: Picture[] }) {
  const { picture, itDidNotLoad } = useShownPicture(logo);

  if (!picture) {
    return <h2 className="hero-title">{name}</h2>;
  }
  return (
    <h2 className="hero-title hero-title-drawn">
      <img
        src={picture.src}
        srcSet={picture.srcSet}
        /* The room a drawn title really has: a box a few hundred points
           across, never the width of the window, which is what is assumed of
           a picture offered in several sizes and asked for without this. A
           fine screen still takes the larger of the two by itself. */
        sizes="340px"
        alt={name}
        decoding="async"
        onError={itDidNotLoad}
      />
    </h2>
  );
}
