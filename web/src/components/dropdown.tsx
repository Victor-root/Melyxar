import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ChevronDownIcon } from "../icons";
import { useBackClosesIt } from "./back-closes";
import { useDrawnFirst, useMadeReady } from "./made-ready";
import { LEAVES_IN_MS, TopSheet } from "./top-sheet";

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
 *
 * On a phone the few that hold more than short lines are a sheet let down
 * from the top of the screen instead (see `top-sheet.tsx`).
 */
export function Dropdown({
  label,
  className,
  reachable,
  icon,
  listClassName,
  sheet,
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
  /** The title of the sheet the list is, where it is one rather than a list
   *  under what opened it, and what is drawn before that title. */
  sheet?: { title: string; before?: React.ReactNode };
  /** Told each time the list is opened. */
  onOpen?: () => void;
  children: React.ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const [ready, makeReady, onceReady] = useMadeReady();
  const holder = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  /** Where the list goes: under what opened it, and ending where it ends; and
   *  how tall it may be, down to the foot of the window or to the keyboard. */
  const [under, setUnder] = useState({ top: 0, right: 0, room: 0 });
  /* A sheet goes the way it came. A list under its word just goes. */
  const isSheet = sheet !== undefined;
  const shut = useCallback(() => {
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (isSheet && !still) {
      setLeaving(true);
    } else {
      setOpen(false);
    }
  }, [isSheet]);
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

  useDrawnFirst(list, open && !isSheet);

  /* Measured when it opens and again if the window changes shape. The bar it
     hangs from is fixed to the window, so a page scrolled underneath moves
     nothing here. A sheet is placed by the style sheet, and measuring it
     would only make the page lay itself out a second time as it opens. */
  useLayoutEffect(() => {
    if (!open || isSheet) {
      return;
    }
    const place = () => {
      const it = holder.current?.getBoundingClientRect();
      if (it) {
        const top = it.bottom + 6;
        const seen = window.visualViewport?.height ?? window.innerHeight;
        setUnder({ top, right: Math.max(window.innerWidth - it.right, 0), room: seen - top - 12 });
      }
    };
    place();
    window.addEventListener("resize", place);
    return () => window.removeEventListener("resize", place);
  }, [open, isSheet]);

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

  return (
    <div className={`header-menu${className ? ` ${className}` : ""}`} ref={holder}>
      <button
        type="button"
        /* Under its own sheet, what opened it is out of sight: lit there, the
           bar would be drawn again for nobody as the sheet comes down. */
        className={`${icon ? "header-icon" : "header-link"}${open && !isSheet ? " header-link-on" : ""}`}
        aria-expanded={open}
        aria-label={icon}
        title={icon}
        tabIndex={reachable ? undefined : -1}
        onPointerDown={isSheet && !open ? makeReady : undefined}
        onClick={() => {
          if (open) {
            shut();
          } else {
            onOpen?.();
            if (isSheet) {
              onceReady(() => setOpen(true));
            } else {
              setOpen(true);
            }
          }
        }}
      >
        {label}
        {!icon && <ChevronDownIcon size={15} />}
      </button>
      {sheet ? (
        <TopSheet
          ref={list}
          at={open ? (leaving ? "leaving" : "down") : ready ? "ready" : undefined}
          title={sheet.title}
          before={sheet.before}
          className={listClassName}
          onShut={shut}
        >
          {children}
        </TopSheet>
      ) : (
        open &&
        createPortal(
          <div
            className={`header-menu-list${listClassName ? ` ${listClassName}` : ""}`}
            ref={list}
            style={{ top: under.top, right: under.right, maxHeight: under.room }}
            /* A press in the list leaves the focus where it was. Drawn at
               the end of the page, the list is outside what opened it, and
               a press taking the focus there read as leaving: the search
               field, empty, folded away with its scope list under the hand
               choosing from it. */
            onMouseDown={(event) => event.preventDefault()}
            onClick={shut}
          >
            {children}
          </div>,
          document.body,
        )
      )}
    </div>
  );
}
