import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ChevronDownIcon } from "../icons";
import { useBackClosesIt } from "./back-closes";

/** How long a sheet takes to go back up, as the style sheet draws it. */
const LEAVES_IN_MS = 200;

/** Whether a sheet has been opened since the application started. */
let sheetDrawn = false;

/** How long each sheet is drawn unseen, ahead of the one somebody opens: long
 *  enough for the graphics chip to finish what it has never done. */
const REHEARSAL_MS = 1200;

/** When the graphics chip is free of the sheets being drawn ahead of time. */
let chipFreeAt = 0;

/**
 * Has `begin` called once the application is idle, and `end` a moment later,
 * one sheet after the other: two together would ask of the chip what each
 * asks alone. The returned function calls it all off.
 */
function rehearse(begin: () => void, end: () => void): () => void {
  let later: number | undefined;
  let ended: number | undefined;
  const book = () => {
    const wait = Math.max(0, chipFreeAt - performance.now());
    chipFreeAt = performance.now() + wait + REHEARSAL_MS;
    later = window.setTimeout(() => {
      begin();
      ended = window.setTimeout(end, REHEARSAL_MS);
    }, wait);
  };
  // Safari has no idle moments to offer, so it is given a second instead.
  const idle = typeof window.requestIdleCallback === "function";
  const waited = idle ? window.requestIdleCallback(book, { timeout: 3000 }) : window.setTimeout(book, 1000);
  return () => {
    if (idle) {
      window.cancelIdleCallback(waited);
    } else {
      window.clearTimeout(waited);
    }
    window.clearTimeout(later);
    window.clearTimeout(ended);
  };
}

/**
 * A word that opens a short list under it.
 *
 * Closes on a click anywhere else and on the escape key, which are the two
 * ways anybody ever tries to close one, and on the back key of a phone, where
 * the bell's list is a sheet over the whole width.
 *
 * The list is drawn at the end of the page rather than inside the bar, and
 * placed against the window by hand. That is not a preference: the pieces
 * of the bar are frosted glass, and an element that frosts what is behind
 * it becomes the backdrop of everything inside it. A list that frosts the
 * page from in there frosts the inside of its own piece, which is nothing
 * at all, and comes out as clear glass over whatever film is playing
 * underneath. Outside it, there is a page behind it to frost.
 */
export function Dropdown({
  label,
  className,
  reachable,
  icon,
  listClassName,
  placed = true,
  onOpen,
  children,
}: {
  label: React.ReactNode;
  /** What this one is, for the few that are not a word in the bar. */
  className?: string;
  /** Whether what holds it is open. Folded away, the tab key passes it by
   *  and any list it had left hanging is shut. */
  reachable: boolean;
  /** Opened by an icon of the bar rather than a word: drawn as the other
   *  icons are, without the fold, and named for whoever cannot see it. */
  icon?: string;
  /** What the list is, for one that holds more than short lines. */
  listClassName?: string;
  /** Whether the list is put under what opened it. Said no where the style
   *  sheet places it itself, as a sheet over the whole width on a phone. */
  placed?: boolean;
  /** Told each time the list is opened. */
  onOpen?: () => void;
  children: React.ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const firstSheet = useRef(false);
  /* This sheet, drawn unseen once the application is idle. */
  const [rehearsing, setRehearsing] = useState(false);
  const rehearsed = useRef(false);
  const holder = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  /** Where the list goes: under what opened it, and ending where it ends. */
  const [under, setUnder] = useState({ top: 0, right: 0 });
  /* A sheet goes the way it came. A list under its word just goes. */
  const shut = useCallback(() => {
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (placed || still) {
      setOpen(false);
    } else {
      setLeaving(true);
    }
  }, [placed]);
  useBackClosesIt(shut, open);

  useEffect(() => {
    if (!leaving) {
      return;
    }
    const gone = window.setTimeout(() => {
      setOpen(false);
      setLeaving(false);
    }, LEAVES_IN_MS);
    return () => window.clearTimeout(gone);
  }, [leaving]);

  /* The first time a sheet is drawn makes the graphics chip do work it has
     never done, a quarter of a second of it on a modest machine, and the
     sheet stuttered through it as it came down. So each one is drawn once
     ahead of time, unseen and out of reach, when the application has nothing
     else to do: the one somebody opens then finds that work already done. */
  useEffect(() => {
    if (placed || rehearsed.current) {
      return;
    }
    const call = rehearse(
      () => {
        rehearsed.current = true;
        setRehearsing(true);
      },
      () => setRehearsing(false),
    );
    return () => {
      call();
      setRehearsing(false);
    };
  }, [placed]);

  /* Measured when it opens and again if the window changes shape. The bar it
     hangs from is fixed to the window, so a page scrolled underneath moves
     nothing here. A sheet is placed by the style sheet, and measuring it
     would only make the page lay itself out a second time as it opens. */
  useLayoutEffect(() => {
    if (!open || !placed) {
      return;
    }
    const place = () => {
      const it = holder.current?.getBoundingClientRect();
      if (it) {
        setUnder({ top: it.bottom + 6, right: Math.max(window.innerWidth - it.right, 0) });
      }
    };
    place();
    window.addEventListener("resize", place);
    return () => window.removeEventListener("resize", place);
  }, [open, placed]);

  useEffect(() => {
    if (!open) {
      return;
    }
    /* The list is no longer inside what opened it, so a press in it is a
       press outside as far as the page is concerned: both are asked. */
    const elsewhere = (event: MouseEvent) => {
      const on = event.target as Node;
      if (!holder.current?.contains(on) && !list.current?.contains(on)) {
        shut();
      }
    };
    const away = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        shut();
      }
    };
    document.addEventListener("mousedown", elsewhere);
    document.addEventListener("keydown", away);
    return () => {
      document.removeEventListener("mousedown", elsewhere);
      document.removeEventListener("keydown", away);
    };
  }, [open, shut]);

  /* Shut along with whatever folded it away, or it would be left hanging
     over a field that is no longer there. */
  useEffect(() => {
    if (!reachable) {
      setOpen(false);
    }
  }, [reachable]);

  const unseen = rehearsing && !open && !placed;

  return (
    <div className={`header-menu${className ? ` ${className}` : ""}`} ref={holder}>
      <button
        type="button"
        className={`${icon ? "header-icon" : "header-link"}${open ? " header-link-on" : ""}`}
        aria-expanded={open}
        aria-label={icon}
        title={icon}
        tabIndex={reachable ? undefined : -1}
        onClick={() => {
          if (open) {
            shut();
          } else {
            onOpen?.();
            firstSheet.current = !placed && !sheetDrawn;
            sheetDrawn = sheetDrawn || !placed;
            setOpen(true);
          }
        }}
      >
        {label}
        {!icon && <ChevronDownIcon size={15} />}
      </button>
      {(open || unseen) &&
        createPortal(
          <>
            {/* The page dimmed behind a sheet, on a layer of its own: part
                of the sheet, it would be moved with it at every image. */}
            {!placed && (
              <div
                className="top-sheet-over"
                data-leaving={leaving || undefined}
                data-unseen={unseen || undefined}
              />
            )}
            <div
              className={`header-menu-list${listClassName ? ` ${listClassName}` : ""}`}
              ref={list}
              data-leaving={leaving || undefined}
              data-first={firstSheet.current || undefined}
              data-unseen={unseen || undefined}
              inert={unseen || undefined}
              style={placed ? { top: under.top, right: under.right } : undefined}
              /* A press in the list leaves the focus where it was. Drawn at
                 the end of the page, the list is outside what opened it, and
                 a press taking the focus there read as leaving: the search
                 field, empty, folded away with its scope list under the hand
                 choosing from it. */
              onMouseDown={(event) => event.preventDefault()}
              onClick={shut}
            >
              {children}
            </div>
          </>,
          document.body,
          /* Opened over the one being drawn unseen, it is a new sheet, which
             comes down from the top and not from wherever that one got to. */
          unseen ? "unseen" : "open",
        )}
    </div>
  );
}
