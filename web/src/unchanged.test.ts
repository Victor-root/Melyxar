import { describe, expect, it } from "vitest";
import { keepTheUnchanged, keepWhatSaysTheSame, sameItems } from "./unchanged";

describe("keeping what did not change", () => {
  it("hands back the old object for an item that says the same", () => {
    const before = [{ id: "a", title: "A" }];
    const after = [{ id: "a", title: "A" }];

    expect(after.map(keepTheUnchanged(before))[0]).toBe(before[0]);
  });

  it("hands back another object for an item that changed", () => {
    const before = [{ id: "a", title: "A" }];
    const after = [{ id: "a", title: "B" }];
    const kept = after.map(keepTheUnchanged(before))[0];

    expect(kept).not.toBe(before[0]);
    expect(kept).toEqual(after[0]);
  });

  it("follows the order and the content of the new list", () => {
    const before = [{ id: "a" }, { id: "b" }];
    const after = [{ id: "b" }, { id: "c" }];
    const kept = after.map(keepTheUnchanged(before));

    expect(kept.map((item) => item.id)).toEqual(["b", "c"]);
    expect(kept[0]).toBe(before[1]);
    expect(kept[1]).toBe(after[1]);
  });

  it("copes with an empty old list", () => {
    const after = [{ id: "a" }];

    expect(after.map(keepTheUnchanged<{ id: string }>([]))[0]).toBe(after[0]);
  });
});

describe("telling whether anything changed", () => {
  const [a, b] = [{ id: "a" }, { id: "b" }];

  it("is the same for the same items in the same order", () => {
    expect(sameItems([a, b], [a, b])).toBe(true);
  });

  it("is not for another order, another length or another item", () => {
    expect(sameItems([a, b], [b, a])).toBe(false);
    expect(sameItems([a, b], [a])).toBe(false);
    expect(sameItems([a, b], [a, { id: "b" }])).toBe(false);
  });
});

describe("keeping the parts of an answer that say the same", () => {
  const before = { rows: [{ id: "a", at: { x: 1 } }, { id: "b", at: { x: 2 } }], count: 2, none: null };

  it("hands back the whole old answer when nothing changed", () => {
    expect(keepWhatSaysTheSame(before, structuredClone(before))).toBe(before);
  });

  it("changes only the item that changed, wherever it now stands", () => {
    const after = { rows: [{ id: "b", at: { x: 3 } }, { id: "a", at: { x: 1 } }], count: 2, none: null };
    const kept = keepWhatSaysTheSame(before, after);

    expect(kept).toEqual(after);
    expect(kept.rows[1]).toBe(before.rows[0]);
    expect(kept.rows[0]).not.toBe(before.rows[1]);
  });

  it("follows what was added, taken away or emptied", () => {
    for (const after of [
      { rows: before.rows.slice(0, 1), count: 1, none: null },
      { rows: [...before.rows, { id: "c", at: { x: 1 } }], count: 3, none: null },
      { rows: [], count: 0, none: "some" },
      { rows: before.rows, count: 2 },
    ]) {
      expect(keepWhatSaysTheSame(before, structuredClone(after))).toEqual(after);
    }
  });

  it("copes with no old answer, and with lists of plain values", () => {
    expect(keepWhatSaysTheSame(undefined, { a: 1 })).toEqual({ a: 1 });
    expect(keepWhatSaysTheSame([1, 2, 3], [1, 3])).toEqual([1, 3]);
  });
});
