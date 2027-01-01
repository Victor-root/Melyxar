/*
 * What is made of liquid glass, and of which: the one list, so that a piece
 * wears it wherever it is drawn and a new one is a name added here.
 *
 * Each piece found is marked with the glass it is made of, which is what
 * styles/liquid.css draws from.
 */

/** Clear, for what the page passes behind: the bar at the top, what is done
 *  with chosen cards, the music player. */
const CLEAR_AT_THE_TOP = [".header-piece", ".header-glass-run", ".music-tabs-glass-run"];
const CLEAR = [...CLEAR_AT_THE_TOP, ".selection-bar", ".music-bar-dock"];

/** The same to the eye, for what only ever has the painting of the page behind
 *  it: soft lights, which look the same bent or not, so nothing is bent. */
const STILL = [".browse-piece", ".letters", ".search-pill", ".music-listened-switch"];

/** Denser and more blurred, for what opens over the page to be read. */
const DENSE = [
  ".modal",
  ".sheet",
  ".header-menu-list",
  ".top-sheet-window",
  ".quick-search",
  ".colour-picker",
  ".toast",
  ".player-menu",
  ".player-window",
];

/** The cards a page is laid out in, not bent either for the same reason:
 *  measured on a page of settings, the graphics card would work two fifths
 *  more for a picture nobody could tell apart. */
const CARDS = [
  ".panel",
  ".side",
  ".section-list-card",
  ".notes-page .notes",
  ".link-card",
  ".request-card",
];

/** What stands on glass already: a tint and a line, without a glass of its
 *  own, which would see nothing but the one under it. */
const LAID = [
  ".stat",
  ".gauge",
  ".fact",
  ".library-task",
  ".job-card",
  ".setting-tiles > .setting",
  ".setting-tile-wide",
  ".asker",
  ".access-choice",
  ".finder-head",
  ".finder-offer",
  ".identify-form",
  ".identify-choice",
  ".pictures-tile",
  ".pictures-choice",
  ".subtitles-search",
  ".subtitles-listening",
  ".tag-dialog-album",
  ".tag-dialog-song",
  ".request-season-item",
  ".ratings-guide",
  ".log",
];

export type Glass = "clear" | "still" | "dense" | "card" | "laid";

export const AT_THE_TOP: readonly (readonly [Glass, string])[] = [["clear", CLEAR_AT_THE_TOP.join(",")]];

export const EVERYWHERE: readonly (readonly [Glass, string])[] = [
  ["clear", CLEAR.join(",")],
  ["still", STILL.join(",")],
  ["dense", DENSE.join(",")],
  ["card", CARDS.join(",")],
  ["laid", LAID.join(",")],
];
