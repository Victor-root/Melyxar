/*
 * Whether the page is being scrolled, for work that stands aside meanwhile.
 *
 * What is made or fetched ahead of a scroll costs a frame of it when it lands
 * in the middle of one, which is the very thing it is there to spare.
 */

/** How long a page stays still before that work goes on. */
const STILL_AFTER_MS = 250;

/** Whether the page is moving, and who goes on once it stops. One listener
 *  and one timer for all of them: a home page holds a dozen rows, and each
 *  listening for itself set and cleared a timer of its own on every step of
 *  every scroll. */
let moving = 0;
const waiting = new Set<() => void>();

function moved() {
  window.clearTimeout(moving);
  moving = window.setTimeout(() => {
    moving = 0;
    for (const goOn of waiting) {
      goOn();
    }
  }, STILL_AFTER_MS);
}

/** Whether the page has moved a moment ago, known for as long as somebody
 *  waits for it to stand still. */
export function isPageMoving(): boolean {
  return moving !== 0;
}

/** Has `goOn` called each time the page stands still again, until the
 *  returned function is called. */
export function whenStill(goOn: () => void): () => void {
  if (waiting.size === 0) {
    window.addEventListener("scroll", moved, { capture: true, passive: true });
  }
  waiting.add(goOn);
  return () => {
    waiting.delete(goOn);
    if (waiting.size === 0) {
      window.removeEventListener("scroll", moved, { capture: true });
      window.clearTimeout(moving);
      moving = 0;
    }
  };
}
