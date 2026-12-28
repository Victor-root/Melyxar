/*
 * Liquid glass on the bar at the top and the music player at the bottom: the
 * page passes behind them and bends at their edges, as on the headers of the
 * Android applications drawn with Backdrop.
 *
 * Chosen on a device and kept on it: what it costs is the device's to bear.
 * Only offered where it shows, which is a browser built on Chromium: no other
 * bends what is behind an element.
 *
 * A piece at rest is one picture of how it bends, which the graphics card
 * reads at every frame, so the less there is to read the better. While its
 * width changes, its two ends and its middle are laid apart instead, and only
 * moved: nothing is worked out again at every step.
 */

import { useEffect } from "react";
import type { RefObject } from "react";
import { deviceChoice } from "../device-switch";
import { bendOf, blurOf, endOf, furthest, rimOf } from "./bend";
import type { Columns, Drawn, Shape } from "./bend";

const MARK = "liquid";
const SVG = "http://www.w3.org/2000/svg";

/** How long a piece has kept its width before it is one picture again. */
const AT_REST_MS = 160;

/** Whether this browser bends what is behind an element. Asked of its name:
 *  the others accept the rule and draw nothing. */
export const bendsBehind = /Chrom(e|ium)\//.test(navigator.userAgent);

/** What wears it: nothing, the bar at the top, or the music player as well.
 *
 *  The player apart, since it is by far the largest piece. Scrolling the home
 *  page, the bar costs a phone less than the frosted glass it replaces, being
 *  blurred less; the player, which has no glass otherwise, added four
 *  milliseconds a frame on a phone of 2021 and nine on one of 2016. */
export const LIQUID = ["none", "bar", "everywhere"] as const;
export type Liquid = (typeof LIQUID)[number];

function mark(chosen: Liquid) {
  if (chosen !== "none" && bendsBehind) {
    document.documentElement.dataset[MARK] = chosen;
  } else {
    delete document.documentElement.dataset[MARK];
  }
}

const liquid = deviceChoice<Liquid>("melyxar.liquid", LIQUID, mark);

/** What wears liquid glass on this device, and the way to choose. */
export const useLiquid = liquid.useChoice;

/** Puts the mark for what this device chose, before anything is drawn. */
export function markLiquid() {
  mark(liquid.current());
}

/** Wears liquid glass on a piece of the bar at the top, or on the player, for
 *  as long as that is chosen and the piece is `there`. */
export function useLiquidGlass(piece: RefObject<HTMLElement | null>, part: "bar" | "player", there = true) {
  const [chosen] = useLiquid();
  const worn = bendsBehind && there && (chosen === "everywhere" || (chosen === "bar" && part === "bar"));
  useEffect(() => {
    const element = piece.current;
    return worn && element ? wear(element) : undefined;
  }, [piece, worn]);
}

/** What a piece is drawn with whatever its width, as addresses of pictures. */
interface Slices {
  start: string;
  middle: string;
  finish: string;
}

/** Its two ends and the middle between them. */
function slicesOf(shape: Shape, draw: (columns: Columns) => Drawn): Slices {
  const end = endOf(shape);
  const width = 2 * end + 4;
  return {
    start: address(draw({ width, from: 0, to: end })),
    middle: address(draw({ width, from: end, to: end + 4 })),
    finish: address(draw({ width, from: width - end, to: width })),
  };
}

interface Made {
  bend: Slices;
  /** The rim, as the layers of a background. */
  rim: string;
}

/** Each shape is drawn once: the pieces of the bar all have the same. */
const alreadyMade = new Map<string, Made>();

function madeFor(shape: Shape, ratio: number): Made {
  const key = `${shape.height}|${shape.radius}|${ratio}`;
  const known = alreadyMade.get(key);
  if (known) {
    return known;
  }
  const end = endOf(shape);
  const { start, middle, finish } = slicesOf(shape, (columns) => rimOf(shape, columns, ratio));
  const made = {
    bend: slicesOf(shape, (columns) => bendOf(shape, columns)),
    rim:
      `url("${start}") 0 0 / ${end}px 100% no-repeat border-box,` +
      `url("${finish}") 100% 0 / ${end}px 100% no-repeat border-box,` +
      `url("${middle}") ${end}px 0 / calc(100% - ${2 * end}px) 100% no-repeat border-box,`,
  };
  alreadyMade.set(key, made);
  return made;
}

function address({ columns, rows, pixels }: Drawn): string {
  const canvas = document.createElement("canvas");
  canvas.width = columns;
  canvas.height = rows;
  canvas.getContext("2d")?.putImageData(new ImageData(pixels, columns, rows), 0, 0);
  return canvas.toDataURL();
}

function node(name: string, given: Record<string, string | number>, ...inside: SVGElement[]): SVGElement {
  const element = document.createElementNS(SVG, name);
  for (const [attribute, value] of Object.entries(given)) {
    element.setAttribute(attribute, String(value));
  }
  element.append(...inside);
  return element;
}

let shelf: SVGElement | null = null;
let count = 0;

/** Where the filters are kept, out of the page. */
function filterShelf(): SVGElement {
  if (!shelf) {
    shelf = node("svg", { width: 0, height: 0, class: "glass-filters", "aria-hidden": "true" });
    document.body.append(shelf);
  }
  return shelf;
}

function bending(...pictures: SVGElement[]) {
  const name = `glass-${++count}`;
  const displaced = node("feDisplacementMap", {
    in: "SourceGraphic",
    in2: "bend",
    xChannelSelector: "R",
    yChannelSelector: "G",
  });
  const filter = node(
    "filter",
    {
      id: name,
      x: 0,
      y: 0,
      filterUnits: "userSpaceOnUse",
      primitiveUnits: "userSpaceOnUse",
      "color-interpolation-filters": "sRGB",
    },
    ...pictures,
    displaced,
  );
  return {
    filter,
    name: `url("#${name}")`,
    /** Fits it to a piece this size, bending by `scale` at most. */
    fit(width: number, height: number, scale: number) {
      filter.setAttribute("width", String(width));
      filter.setAttribute("height", String(height));
      displaced.setAttribute("scale", String(scale));
    },
  };
}

const picture = (result: string) => node("feImage", { x: 0, y: 0, preserveAspectRatio: "none", result });

function place(image: SVGElement, url: string, x: number, width: number, height: number) {
  if (image.getAttribute("href") !== url) {
    image.setAttribute("href", url);
  }
  image.setAttribute("x", String(x));
  image.setAttribute("width", String(width));
  image.setAttribute("height", String(height));
}

/** Puts the glass on an element and keeps it fitted. Returns what takes it off. */
function wear(element: HTMLElement): () => void {
  const one = picture("bend");
  const resting = bending(one);

  const [start, middle, finish] = [picture("start"), picture("middle"), picture("finish")];
  const moving = bending(
    middle,
    start,
    finish,
    node("feMerge", { result: "bend" }, ...["middle", "start", "finish"].map((from) => node("feMergeNode", { in: from }))),
  );
  filterShelf().append(resting.filter, moving.filter);

  let size = "";
  let rest = 0;
  let gone = false;
  let ratioWatched: MediaQueryList | null = null;

  const fit = (width: number, height: number) => {
    const ratio = window.devicePixelRatio;
    const wanted = `${width}|${height}|${ratio}`;
    if (wanted === size || width === 0 || height === 0) {
      return;
    }
    const first = size === "";
    size = wanted;
    const radius = Math.min(parseFloat(getComputedStyle(element).borderTopLeftRadius) || 0, height / 2);
    const shape = { height, radius };
    const end = endOf(shape);
    const { bend, rim } = madeFor(shape, ratio);
    const scale = 2 * furthest(height);

    const settle = () => {
      const url = address(bendOf(shape, { width, from: 0, to: width }));
      const ready = new Image();
      ready.src = url;
      // Read before it is asked for by the filter, which would draw the glass
      // without it for a moment.
      void ready.decode().then(() => {
        if (gone || size !== wanted) {
          return;
        }
        place(one, url, 0, width, height);
        resting.fit(width, height, scale);
        element.style.setProperty("--glass-bend", resting.name);
      });
    };

    element.style.setProperty("--glass-rim", rim);
    element.style.setProperty("--glass-blur", `${blurOf(ratio).toFixed(3)}px`);
    window.clearTimeout(rest);
    if (first) {
      settle();
      return;
    }
    place(middle, bend.middle, 0, width, height);
    place(start, bend.start, 0, end, height);
    place(finish, bend.finish, width - end, end, height);
    moving.fit(width, height, scale);
    element.style.setProperty("--glass-bend", moving.name);
    rest = window.setTimeout(settle, AT_REST_MS);
  };

  const refit = () => {
    const { width, height } = element.getBoundingClientRect();
    fit(width, height);
    watchTheRatio();
  };
  /* The window taken to another screen, or zoomed: a piece can keep its size
     in points and still be drawn with more pixels. */
  function watchTheRatio() {
    ratioWatched?.removeEventListener("change", refit);
    ratioWatched = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
    ratioWatched.addEventListener("change", refit);
  }
  watchTheRatio();

  const watcher = new ResizeObserver(([seen]) => {
    const box = seen?.borderBoxSize[0];
    if (box) {
      fit(box.inlineSize, box.blockSize);
    }
  });
  watcher.observe(element, { box: "border-box" });

  return () => {
    gone = true;
    window.clearTimeout(rest);
    watcher.disconnect();
    ratioWatched?.removeEventListener("change", refit);
    for (const given of ["--glass-rim", "--glass-blur", "--glass-bend"]) {
      element.style.removeProperty(given);
    }
    resting.filter.remove();
    moving.filter.remove();
  };
}
