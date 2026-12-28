/*
 * Liquid glass over the whole interface: the page passes behind what stands
 * over it and bends at its edges, as in the Android applications drawn with
 * Backdrop.
 *
 * Chosen on a device and kept on it: what it costs is the device's to bear.
 * Only offered where it shows, which is a browser built on Chromium: no other
 * bends what is behind an element.
 *
 * Put on from here alone. What is made of glass is found by name (pieces.ts)
 * as it comes to the page and let go of as it leaves, so no component has to
 * know of it.
 */

import { deviceChoice } from "../device-switch";
import { blurOf, denseBlurOf } from "./bend";
import { AT_THE_TOP, EVERYWHERE } from "./pieces";
import type { Glass } from "./pieces";
import { rimLayers, wear } from "./wear";
import type { Worn } from "./wear";

/** Whether this browser bends what is behind an element. Asked of its name:
 *  the others accept the rule and draw nothing. */
export const bendsBehind = /Chrom(e|ium)\//.test(navigator.userAgent);

/** What is made of it: nothing, the bar at the top alone, which costs a phone
 *  less than the frosted glass it replaces, or everything. */
export const LIQUID = ["none", "bar", "everywhere"] as const;
export type Liquid = (typeof LIQUID)[number];

/** How much of the accent the glass takes, from none to all of it. */
export const ACCENT_MOST = 10;
const ACCENT_AT_FIRST = 3;
const accents = Array.from({ length: ACCENT_MOST + 1 }, (_, amount) => String(amount));

const liquid = deviceChoice<Liquid>("melyxar.liquid", LIQUID, glaze);
const accent = deviceChoice<string>(
  "melyxar.liquid_accent",
  [String(ACCENT_AT_FIRST), ...accents.filter((amount) => amount !== String(ACCENT_AT_FIRST))],
  colour,
);

/** What is made of liquid glass on this device, and the way to choose. */
export const useLiquid = liquid.useChoice;

/** How much of the accent it takes, and the way to choose. */
export function useLiquidAccent(): [number, (amount: number) => void] {
  const [amount, choose] = accent.useChoice();
  return [Number(amount), (next) => choose(String(next))];
}

/** Starts with what this device chose, before anything is drawn. */
export function startLiquid() {
  colour(accent.current());
  glaze(liquid.current());
}

function colour(amount: string) {
  document.documentElement.style.setProperty("--liquid-accent", `${(Number(amount) / ACCENT_MOST) * 100}%`);
}

/** Every piece fitted to its size, and what it wears. */
const worn = new Map<HTMLElement, Worn>();
let stop: (() => void) | null = null;

function glaze(chosen: Liquid) {
  stop?.();
  stop = null;
  const root = document.documentElement;
  if (chosen === "none" || !bendsBehind) {
    delete root.dataset.liquid;
    return;
  }
  root.dataset.liquid = chosen;
  stop = putOn(chosen === "bar" ? AT_THE_TOP : EVERYWHERE);
}

function putOn(pieces: readonly (readonly [Glass, string])[]): () => void {
  const any = pieces.map(([, names]) => names).join(",");

  const mark = (element: HTMLElement) => {
    const glass = pieces.find(([, names]) => element.matches(names))?.[0];
    if (!glass || element.dataset.glass) {
      return;
    }
    element.dataset.glass = glass;
    // The cards have the rim of their corners from the root.
    if (glass !== "card" && glass !== "laid") {
      worn.set(element, wear(element, glass !== "still"));
    }
  };
  const look = (within: Element) => {
    if (within instanceof HTMLElement && within.matches(any)) {
      mark(within);
    }
    within.querySelectorAll<HTMLElement>(any).forEach(mark);
  };

  look(document.body);
  /* Told of a piece before the page it came with is drawn. */
  const watcher = new MutationObserver((changes) => {
    let left = false;
    for (const { addedNodes, removedNodes } of changes) {
      addedNodes.forEach((added) => added instanceof Element && look(added));
      left ||= removedNodes.length > 0;
    }
    if (left) {
      for (const [element, glass] of worn) {
        if (!element.isConnected) {
          glass.takeOff();
          worn.delete(element);
          delete element.dataset.glass;
        }
      }
    }
  });
  watcher.observe(document.body, { childList: true, subtree: true });

  const stopFitting = followTheScreen(() => worn.forEach((glass) => glass.refit()));

  return () => {
    watcher.disconnect();
    stopFitting();
    worn.forEach((glass) => glass.takeOff());
    worn.clear();
    document.querySelectorAll<HTMLElement>("[data-glass]").forEach((element) => delete element.dataset.glass);
  };
}

/** The radii the cards of the pages have, as theme.css names them. */
const CARD_CORNERS = ["--radius-panel", "--radius-card"];

/** What is drawn for the pixels of this screen, again whenever the window goes
 *  to another or is zoomed. */
function followTheScreen(refit: () => void): () => void {
  const root = document.documentElement;
  let watched: MediaQueryList | null = null;
  const fit = () => {
    const ratio = window.devicePixelRatio;
    root.style.setProperty("--glass-blur", `${blurOf(ratio).toFixed(3)}px`);
    root.style.setProperty("--glass-blur-dense", `${denseBlurOf(ratio).toFixed(3)}px`);
    for (const corner of CARD_CORNERS) {
      const radius = parseFloat(getComputedStyle(root).getPropertyValue(corner));
      root.style.setProperty(`--glass-rim${corner.slice(8)}`, rimLayers({ width: 400, height: 400, radius }, ratio));
    }
    watched?.removeEventListener("change", again);
    watched = window.matchMedia(`(resolution: ${ratio}dppx)`);
    watched.addEventListener("change", again);
  };
  const again = () => {
    fit();
    refit();
  };
  fit();
  return () => watched?.removeEventListener("change", again);
}
