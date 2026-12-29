/*
 * Whether the page is being scrolled, for what stands aside meanwhile.
 *
 * What is made or fetched ahead of a scroll costs a frame of it when it lands
 * in the middle of one, which is the very thing it is there to spare. It goes
 * on once the page has stood still a moment, so as not to start again between
 * two turns of a wheel. What answers the hand goes on as soon as the scroll
 * is over.
 */

/** How long a page stays still before that work goes on. */
const STILL_AFTER_MS = 250;

/** Whether the page is moving, and who goes on once it stops. One listener
 *  and one timer for all of them: a home page holds a dozen rows, and each
 *  listening for itself set and cleared a timer of its own on every step of
 *  every scroll. */
let moving = 0;
const waiting = new Set<() => void>();

/** Whether a scroll is under way, and who goes on at its end: the browser
 *  says it, and where it does not, the page standing still does. */
let scrolling = false;
const atTheEnd = new Set<() => void>();

let listening = false;

function listen(): void {
  if (!listening) {
    listening = true;
    window.addEventListener("scroll", moved, { capture: true, passive: true });
    window.addEventListener("scrollend", ended, { capture: true, passive: true });
  }
}

function moved() {
  scrolling = true;
  window.clearTimeout(moving);
  moving = window.setTimeout(() => {
    moving = 0;
    ended();
    for (const goOn of waiting) {
      goOn();
    }
  }, STILL_AFTER_MS);
}

function ended() {
  scrolling = false;
  for (const then of atTheEnd) {
    atTheEnd.delete(then);
    then();
  }
}

/** Whether the page has moved a moment ago. */
export function isPageMoving(): boolean {
  listen();
  return moving !== 0;
}

/** Has `goOn` called each time the page stands still again, until the
 *  returned function is called. */
export function whenStill(goOn: () => void): () => void {
  listen();
  waiting.add(goOn);
  return () => {
    waiting.delete(goOn);
  };
}

/** Has `then` called at the end of the scroll under way, at once when there
 *  is none. The returned function gives up on it. */
export function onceScrolled(then: () => void): () => void {
  listen();
  if (!scrolling) {
    then();
    return () => {};
  }
  atTheEnd.add(then);
  return () => {
    atTheEnd.delete(then);
  };
}
