/*
 * How the lines of the journal are told apart from one read to the next, and
 * how the tags ticked last time are read back and kept on offer.
 */

import { describe, expect, it } from "vitest";
import type { JournalLine } from "../api";
import { lineKeys, tagsOffered, tickedBefore } from "./journal";

function line(at: string, message: string): JournalLine {
  return { at, level: "info", tag: "scan", module: "melyxar_app::scan", message };
}

describe("the keys of the lines of the journal", () => {
  it("stay the same for a line however far up the list it has moved", () => {
    const before = [line("10:00:01", "a"), line("10:00:02", "b"), line("10:00:03", "c")];
    const after = [...before.slice(1), line("10:00:04", "d")];
    expect(lineKeys(after).slice(0, 2)).toEqual(lineKeys(before).slice(1));
  });

  it("tell apart lines written at the same instant", () => {
    const keys = lineKeys([line("10:00:01", "a"), line("10:00:01", "b"), line("10:00:02", "c")]);
    expect(new Set(keys).size).toBe(3);
  });
});

describe("the tags ticked last time", () => {
  it("come back as they were kept", () => {
    expect(tickedBefore(JSON.stringify(["page", "playback"]))).toEqual(["page", "playback"]);
  });

  it("are none when nothing was kept or what was kept is not a list of words", () => {
    expect(tickedBefore(null)).toEqual([]);
    expect(tickedBefore("not json")).toEqual([]);
    expect(tickedBefore(JSON.stringify({ page: true }))).toEqual([]);
    expect(tickedBefore(JSON.stringify(["page", 3, null]))).toEqual(["page"]);
  });
});

describe("the tags offered", () => {
  it("keep a ticked tag the server has no line under yet, at nought", () => {
    const written = [{ name: "playback", lines: 12 }];
    expect(tagsOffered(written, ["page", "playback"])).toEqual([
      { name: "playback", lines: 12 },
      { name: "page", lines: 0 },
    ]);
  });

  it("are the server's own when every ticked tag has lines", () => {
    const written = [{ name: "page", lines: 3 }, { name: "playback", lines: 12 }];
    expect(tagsOffered(written, ["page"])).toEqual(written);
  });
});
