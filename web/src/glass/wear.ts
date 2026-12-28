/*
 * One piece of liquid glass: how it bends what is behind it, fitted to it for
 * as long as it wears it.
 *
 * The browser bends with a filter told by a picture, which it hands to the
 * graphics card again at every frame: the less there is of it, the better. A
 * small piece at rest is one picture; a large one, or one whose size is
 * changing, is its corners and its sides laid apart, and only moved.
 */

import { bendOf, furthest, rimOf } from "./bend";
import type { Drawn, Piece } from "./bend";
import { cutOf, laid } from "./slices";
import type { Cut } from "./slices";

const SVG = "http://www.w3.org/2000/svg";

/** How long a piece has kept its size before it is one picture again. */
const AT_REST_MS = 160;

/** The largest piece told with a single picture, in square points: past it,
 *  the picture weighs more than putting the slices together. */
const ONE_PICTURE = 40_000;

/** The slices are the same for every piece with the same corners. */
const alreadyDrawn = new Map<string, string[]>();

function drawnOnce(kind: string, { model, slices }: Cut, draw: (piece: Piece, part: Cut["slices"][number]["part"]) => Drawn) {
  const key = `${kind}|${model.width}|${model.height}|${model.radius}|${model.flush ?? ""}`;
  let addresses = alreadyDrawn.get(key);
  if (!addresses) {
    addresses = slices.map(({ part }) => address(draw(model, part)));
    alreadyDrawn.set(key, addresses);
  }
  return addresses;
}

function address({ columns, rows, pixels }: Drawn): string {
  const canvas = document.createElement("canvas");
  canvas.width = columns;
  canvas.height = rows;
  canvas.getContext("2d")?.putImageData(new ImageData(pixels, columns, rows), 0, 0);
  return canvas.toDataURL();
}

function node(name: string, given: Record<string, string | number>): SVGElement {
  const element = document.createElementNS(SVG, name);
  for (const [attribute, value] of Object.entries(given)) {
    element.setAttribute(attribute, String(value));
  }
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

/** One picture of the bend and where it lies on the piece. */
interface Placed {
  url: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

/** A filter that bends as the pictures it is given say. */
function bending() {
  const name = `glass-${++count}`;
  const filter = node("filter", {
    id: name,
    x: 0,
    y: 0,
    filterUnits: "userSpaceOnUse",
    primitiveUnits: "userSpaceOnUse",
    "color-interpolation-filters": "sRGB",
  });
  filterShelf().append(filter);
  let images: SVGElement[] = [];
  let displaced: SVGElement | null = null;

  /* Straight ahead where no picture says otherwise, and the pictures over it. */
  const build = (pictures: number) => {
    images = Array.from({ length: pictures }, (_, at) =>
      node("feImage", { preserveAspectRatio: "none", result: pictures === 1 ? "bend" : `part-${at}` }),
    );
    displaced = node("feDisplacementMap", {
      in: "SourceGraphic",
      in2: "bend",
      xChannelSelector: "R",
      yChannelSelector: "G",
    });
    if (pictures === 1) {
      filter.replaceChildren(...images, displaced);
      return;
    }
    const merged = node("feMerge", { result: "bend" });
    merged.append(
      node("feMergeNode", { in: "ahead" }),
      ...images.map((image) => node("feMergeNode", { in: image.getAttribute("result") ?? "" })),
    );
    filter.replaceChildren(
      node("feFlood", { "flood-color": "rgb(128 128 0)", result: "ahead" }),
      ...images,
      merged,
      displaced,
    );
  };

  return {
    address: `url("#${name}")`,
    fit(piece: Piece, pictures: readonly Placed[]) {
      if (images.length !== pictures.length) {
        build(pictures.length);
      }
      filter.setAttribute("width", String(piece.width));
      filter.setAttribute("height", String(piece.height));
      displaced?.setAttribute("scale", String(2 * furthest(piece)));
      pictures.forEach(({ url, ...at }, index) => {
        const image = images[index]!;
        if (image.getAttribute("href") !== url) {
          image.setAttribute("href", url);
        }
        for (const [attribute, value] of Object.entries(at)) {
          image.setAttribute(attribute, String(value));
        }
      });
    },
    remove: () => filter.remove(),
  };
}

const lies = (cut: Cut, piece: Piece, index: number) => {
  const { across, down } = cut.slices[index]!;
  return {
    x: laid(across, cut.corner, piece.width),
    y: laid(down, cut.corner, piece.height, piece.flush === "top", piece.flush === "bottom"),
  };
};

/** The rim of a piece as the layers of a background: it follows the size of
 *  the piece on its own. */
export function rimLayers(piece: Piece, ratio: number): string {
  const cut = cutOf(piece);
  const { corner, slices } = cut;
  const addresses = drawnOnce(`rim ${ratio}`, cut, (model, part) => rimOf(model, part, ratio));
  const place = { start: "0", end: "100%", all: "0" };
  const along = (way: keyof typeof place | "between", flushStart: boolean, flushEnd: boolean) =>
    way === "between"
      ? {
          at: flushStart ? "0px" : `${corner}px`,
          long: `calc(100% - ${(flushStart ? 0 : corner) + (flushEnd ? 0 : corner)}px)`,
        }
      : { at: place[way], long: way === "all" ? "100%" : `${corner}px` };
  return slices
    .map(({ across, down }, index) => {
      const x = along(across, false, false);
      const y = along(down, piece.flush === "top", piece.flush === "bottom");
      return `url("${addresses[index]}") left ${x.at} top ${y.at} / ${x.long} ${y.long} no-repeat border-box,`;
    })
    .join("");
}

/** The side of an element whose corners are both square, being set against
 *  the edge of the screen. */
function flushSide(style: CSSStyleDeclaration): Piece["flush"] {
  const [topLeft, topRight, bottomLeft, bottomRight] = [
    style.borderTopLeftRadius,
    style.borderTopRightRadius,
    style.borderBottomLeftRadius,
    style.borderBottomRightRadius,
  ].map(parseFloat);
  if (!topLeft && !topRight && (bottomLeft || bottomRight)) {
    return "top";
  }
  return !bottomLeft && !bottomRight && (topLeft || topRight) ? "bottom" : undefined;
}

export interface Worn {
  /** Fits it again, to a screen that draws a point with other pixels. */
  refit: () => void;
  takeOff: () => void;
}

/** Puts glass on an element and keeps it fitted to its size: its rim, and how
 *  it bends when it `bends`. */
export function wear(element: HTMLElement, bends: boolean): Worn {
  const resting = bends ? bending() : null;
  const sliced = bends ? bending() : null;
  let size = "";
  let rest = 0;
  let gone = false;

  const fit = (width: number, height: number) => {
    const ratio = window.devicePixelRatio;
    const wanted = `${width}|${height}|${ratio}`;
    if (wanted === size || width < 1 || height < 1) {
      return;
    }
    const first = size === "";
    size = wanted;
    const style = getComputedStyle(element);
    const flush = flushSide(style);
    const radius = parseFloat(flush === "top" ? style.borderBottomLeftRadius : style.borderTopLeftRadius) || 0;
    const piece: Piece = { width, height, radius: Math.min(radius, width / 2, height / 2), ...(flush && { flush }) };
    const small = width * height <= ONE_PICTURE;

    element.style.setProperty("--glass-rim", rimLayers(piece, ratio));
    window.clearTimeout(rest);
    if (!resting || !sliced) {
      return;
    }

    const settle = () => {
      const url = address(bendOf(piece));
      const ready = new Image();
      ready.src = url;
      // Read before it is asked for by the filter, which would draw the glass
      // without it for a moment.
      void ready.decode().then(() => {
        if (gone || size !== wanted) {
          return;
        }
        resting.fit(piece, [{ url, x: 0, y: 0, width, height }]);
        element.style.setProperty("--glass-bend", resting.address);
      });
    };
    if (small && first) {
      settle();
      return;
    }

    const cut = cutOf(piece);
    const addresses = drawnOnce("bend", cut, bendOf);
    sliced.fit(
      piece,
      addresses.map((url, index) => {
        const { x, y } = lies(cut, piece, index);
        return { url, x: x.at, y: y.at, width: x.long, height: y.long };
      }),
    );
    element.style.setProperty("--glass-bend", sliced.address);
    if (small) {
      rest = window.setTimeout(settle, AT_REST_MS);
    }
  };

  const watcher = new ResizeObserver(([seen]) => {
    const box = seen?.borderBoxSize[0];
    if (box) {
      fit(box.inlineSize, box.blockSize);
    }
  });
  watcher.observe(element, { box: "border-box" });

  return {
    refit: () => {
      if (size) {
        fit(element.offsetWidth, element.offsetHeight);
      }
    },
    takeOff: () => {
      gone = true;
      window.clearTimeout(rest);
      watcher.disconnect();
      element.style.removeProperty("--glass-rim");
      element.style.removeProperty("--glass-bend");
      resting?.remove();
      sliced?.remove();
    },
  };
}
