/*
 * The card or the line under the pointer, lit by a mark on it, `data-lit`,
 * which the stylesheet reads instead of its own hover.
 *
 * A pointer left on a page being scrolled has card after card pass beneath
 * it. The browser only looks again at what lies there at the end of the
 * scroll, or when the page is laid out on the way, as a grid is each time a
 * block of it comes near. The card found then grew, which had the page laid
 * out again, so the browser looked again, found the next one, and so on for as
 * long as the scroll went: on the grids of an entry-level PC, half of the
 * frames lost went that way. The mark waits for the end of the scroll.
 */

import { onceScrolled } from "./still";

/** What is lit whole under a hand, and there are many of on a page. */
const LIT_WHOLE = ".card, .music-song, .request-card";

let under: Element | null = null;
let lit: Element | null = null;
let giveUp = () => {};

export function lightWhatIsUnderTheHand(): void {
  /* Nothing on a touch screen, as with every hover (see hover-only.mjs): a
     finger leaves behind it a mouse that never goes away. */
  const pointed = window.matchMedia("(hover: hover)");
  document.addEventListener("mouseover", (event) => {
    comeTo(pointed.matches && event.target instanceof Element ? event.target.closest(LIT_WHOLE) : null);
  });
  document.documentElement.addEventListener("mouseleave", () => comeTo(null));
}

function comeTo(it: Element | null): void {
  if (it === under) {
    return;
  }
  under = it;
  giveUp();
  lit?.removeAttribute("data-lit");
  lit = null;
  if (it) {
    giveUp = onceScrolled(() => {
      lit = it;
      it.setAttribute("data-lit", "");
    });
  }
}
