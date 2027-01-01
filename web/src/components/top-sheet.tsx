/*
 * A sheet that a phone lets down from the top of the screen, as its own
 * notifications are: a title with the way out above, what it holds, which
 * scrolls, and a handle at the foot that is pulled up.
 *
 * It is in the page all along, laid out and hidden, and drawn as the finger
 * comes down on what opens it (see made-ready.ts). From then until it has gone,
 * nothing may change that has it drawn again: it would be drawn in the middle
 * of its way, and held back meanwhile. Where it stands and how much of it is
 * seen do not, both being said ahead of time to the browser. `inert` does,
 * which is why a sheet out of reach is hidden instead.
 */

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { CloseIcon } from "../icons";
import { whenIdle } from "../idle";
import { useSettings } from "../settings";

/** How far up the handle has to be pulled to put the sheet away, at most: a
 *  short sheet goes with a third of its height. */
const PULL_TO_CLOSE = 120;

/** How far a finger may wander on the handle and still be pressing it. */
const PRESS_SLACK = 6;

/** How long a sheet takes to come down and to go back up, as the style sheet
 *  draws it. */
const COMES_IN_MS = 300;
export const LEAVES_IN_MS = 200;

/** How long the sheet takes to come back down, once let go of too soon. */
const COMES_BACK_MS = 180;

/** At the latest when the sheet is drawn, an application busy or not. */
const DRAWN_WITHIN_MS = 3000;

/** How long what the sheet holds has to be left alone before a sheet out of
 *  sight is drawn again with it. */
const SETTLED_MS = 1000;

/** Where the sheet is: in place to be drawn and not to be seen, down over the
 *  page, or on its way back up. Nothing: hidden. */
export type SheetAt = "ready" | "down" | "leaving" | undefined;

export function TopSheet({
  ref: sheet,
  at,
  title,
  before,
  className,
  onShut,
  children,
}: {
  ref: React.RefObject<HTMLDivElement | null>;
  at: SheetAt;
  title: string;
  /** Drawn at the left of the title. */
  before?: ReactNode;
  /** What this sheet is, for one whose lines are laid out its own way. */
  className?: string;
  /** Any press in the sheet shuts it. */
  onShut: () => void;
  children: ReactNode;
}) {
  const { t } = useSettings();
  /* Drawn once the application has nothing better to do, or at the press that
     could not wait for that. */
  const [drawn, setDrawn] = useState(false);
  useEffect(() => (drawn ? undefined : whenIdle(() => setDrawn(true), DRAWN_WITHIN_MS)), [drawn]);
  const held = useSettled(children, at !== undefined);
  /* Said to the stylesheet, for what the sheet covers on its way. By a mark on
     the root: a rule asking whether the page holds a sheet that is down would
     be checked again at every change anywhere in the page. */
  const covers = at === "down" || at === "leaving";
  useLayoutEffect(() => {
    if (!covers) {
      return;
    }
    const root = document.documentElement;
    const { style } = sheet.current!;
    root.setAttribute("data-under-a-sheet", "");
    return () => {
      root.removeAttribute("data-under-a-sheet");
      /* As the handle left it. */
      style.transition = "";
    };
  }, [covers, sheet]);
  const [pulled, setPulled] = useState(false);
  const atRest = useAtRest(at === "down" && !pulled);

  if (!drawn && !at) {
    return null;
  }
  return createPortal(
    <>
      {/* The page dimmed behind the sheet, on a layer of its own: part of the
          sheet, it would be moved with it at every image. */}
      <div className="top-sheet-over" data-at={covers ? at : undefined} />
      <div
        ref={sheet}
        className={`top-sheet${className ? ` ${className}` : ""}`}
        data-at={at}
        data-at-rest={atRest || undefined}
        /* A press in the sheet leaves the focus where it was. */
        onMouseDown={(event) => event.preventDefault()}
        onClick={onShut}
      >
        <div className="top-sheet-window">
          <div className="top-sheet-head">
            {before}
            <span className="top-sheet-title">{title}</span>
            <button type="button" className="modal-step" aria-label={t("modal.close")}>
              <CloseIcon size={18} />
            </button>
          </div>
          <div className="top-sheet-body">{held}</div>
          <Handle sheet={sheet} onPull={setPulled} onPulledUp={onShut} />
        </div>
      </div>
    </>,
    document.body,
  );
}

/**
 * What the sheet holds, as it is now while it is `seen`. Out of sight it is
 * only brought up to date once it has stopped changing: a bar that fills in
 * twice a second would otherwise be drawn twice a second for nobody.
 */
function useSettled(now: ReactNode, seen: boolean): ReactNode {
  const [settled, setSettled] = useState(now);
  useEffect(() => {
    if (seen) {
      return;
    }
    const timer = window.setTimeout(() => setSettled(now), SETTLED_MS);
    return () => window.clearTimeout(timer);
  }, [now, seen]);
  return seen ? now : settled;
}

/** Whether what is `standing` has had the time to come there and is still. */
function useAtRest(standing: boolean): boolean {
  const [arrived, setArrived] = useState(false);
  useEffect(() => {
    if (!standing) {
      return;
    }
    const timer = window.setTimeout(() => setArrived(true), COMES_IN_MS);
    return () => {
      window.clearTimeout(timer);
      setArrived(false);
    };
  }, [standing]);
  return standing && arrived;
}

/** The handle at the foot of the sheet: held and pulled up, the sheet follows
 *  the finger and goes if it was pulled far enough; pressed, it goes at once,
 *  as it does for any press in the sheet. */
function Handle({
  sheet,
  onPull,
  onPulledUp,
}: {
  sheet: React.RefObject<HTMLDivElement | null>;
  /** Told as the sheet starts to follow the finger, and as it is let go of. */
  onPull: (pulled: boolean) => void;
  onPulledUp: () => void;
}) {
  const { t } = useSettings();
  /* The pull in progress: where the finger went down, and whether it has moved
     since. */
  const pulled = useRef<{ from: number; moved: boolean } | null>(null);

  /** Hands the sheet back to the stylesheet, which takes it from where the
   *  finger left it. Pulled, it is moving already, and only slows down. */
  const letGo = (ms: number) => {
    const { style } = sheet.current!;
    style.transition = `transform ${ms}ms var(--ease)`;
    style.transform = "";
    onPull(false);
  };

  return (
    <button
      type="button"
      className="top-sheet-handle"
      aria-label={t("modal.close")}
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId);
        pulled.current = { from: event.clientY, moved: false };
      }}
      onPointerMove={(event) => {
        const pull = pulled.current;
        if (!pull) {
          return;
        }
        const up = Math.min(0, event.clientY - pull.from);
        if (!pull.moved && up < -PRESS_SLACK) {
          pull.moved = true;
          sheet.current!.style.transition = "none";
          onPull(true);
        }
        if (pull.moved) {
          sheet.current!.style.transform = `translateY(${up}px)`;
        }
      }}
      onPointerUp={(event) => {
        const pull = pulled.current;
        if (!pull?.moved) {
          return;
        }
        const up = pull.from - event.clientY;
        if (up > Math.min(PULL_TO_CLOSE, sheet.current!.offsetHeight * 0.3)) {
          letGo(LEAVES_IN_MS);
          onPulledUp();
        } else {
          letGo(COMES_BACK_MS);
        }
      }}
      onPointerCancel={() => {
        if (pulled.current?.moved) {
          letGo(COMES_BACK_MS);
        }
        pulled.current = null;
      }}
      onClick={(event) => {
        /* The press that ends a pull, which a mouse sends and a finger does
           not, is not a press on the handle. */
        if (pulled.current?.moved) {
          event.stopPropagation();
        }
        pulled.current = null;
      }}
    >
      <span aria-hidden="true" />
    </button>
  );
}
