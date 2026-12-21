/*
 * The bar drawn again, unseen, when the window comes back while it is away.
 *
 * A window out of sight has the browser throw away everything it had drawn,
 * and coming back it draws again only what is on the screen: the bar, stepped
 * aside above the top, is left undrawn. The first move back up then asked for
 * its glass in the middle of bringing it out, and the browser held that frame
 * back rather than show it half drawn: measured on a modest desktop, one frame
 * lost every time, never once while the window stayed in sight.
 *
 * Drawn in its place is not enough: the browser keeps a drawing of the bar
 * for the way back only once it has seen it slide away, which is what always
 * happened while the window stayed in sight. So, as soon as the window is
 * back, the bar is put in its place and slid away again as it always is,
 * faint enough not to be seen and out of reach, then given its colour back
 * once it is above the top.
 */

import { useEffect, useState } from "react";

/** How long the bar stands in its place, unseen, for the browser to draw it. */
const UNSEEN_MS = 300;

/** How long it is given to slide away unseen: the slide and some to spare. */
const LEAVING_MS = 400;

/** Where the bar is in being drawn again: in its place unseen, sliding away
 *  unseen, or back above the top for a moment without moving, asked out in
 *  the middle of it. */
export type Redrawing = "unseen" | "leaving" | "settling" | null;

/**
 * Draws the bar again unseen whenever the window comes back while the bar is
 * `away`. Returns where that stands, and whether the bar is to be held away:
 * asked out in the middle of it, the bar goes back above the top for a moment
 * first, so that it comes out sliding down as it always does.
 */
export function useRedrawnOnReturn(away: boolean): { redrawing: Redrawing; heldAway: boolean } {
  const [redrawing, setRedrawing] = useState<Redrawing>(null);

  useEffect(() => {
    if (!away) {
      return;
    }
    const onReturn = () => {
      if (document.visibilityState === "visible") {
        setRedrawing("unseen");
      }
    };
    document.addEventListener("visibilitychange", onReturn);
    return () => document.removeEventListener("visibilitychange", onReturn);
  }, [away]);

  useEffect(() => {
    if (redrawing !== "unseen" && redrawing !== "leaving") {
      return;
    }
    if (!away) {
      setRedrawing("settling");
      return;
    }
    const timer = window.setTimeout(
      () => setRedrawing(redrawing === "unseen" ? "leaving" : null),
      redrawing === "unseen" ? UNSEEN_MS : LEAVING_MS,
    );
    return () => window.clearTimeout(timer);
  }, [redrawing, away]);

  /* Held above the top for two frames, the time for the browser to draw it
     there, before it slides down. */
  useEffect(() => {
    if (redrawing !== "settling") {
      return;
    }
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => setRedrawing(null));
    });
    return () => cancelAnimationFrame(frame);
  }, [redrawing]);

  return { redrawing, heldAway: redrawing === "settling" || (redrawing !== null && !away) };
}
