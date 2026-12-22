/*
 * What an answer read again keeps of the one it replaces.
 *
 * A page read again after a mark gets every card as a new object, equal to
 * the old one in all but a handful, and each new object is a card drawn
 * again. Handing back the old object wherever the two say the same thing
 * leaves those cards exactly as they are.
 */

type Named = { id: unknown };

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isNamed(value: unknown): value is Named {
  return isObject(value) && "id" in value;
}

/**
 * The new answer, with every part of it that says what the old one said
 * replaced by that old part, down to the whole of it when nothing changed.
 * The items of a list are told apart by their id when they have one, and by
 * their place otherwise. For what the server answers, which is nothing but
 * plain values, lists and objects.
 */
export function keepWhatSaysTheSame<T>(before: unknown, after: T): T {
  if (Array.isArray(before) && Array.isArray(after)) {
    const held = before.every(isNamed) ? new Map(before.map((item) => [item.id, item])) : null;
    const kept = after.map((item, place) =>
      keepWhatSaysTheSame(held && isNamed(item) ? held.get(item.id) : before[place], item),
    );
    return (sameItems(kept, before) ? before : kept) as T;
  }
  if (isObject(before) && isObject(after)) {
    const names = Object.keys(after);
    const kept = Object.fromEntries(names.map((name) => [name, keepWhatSaysTheSame(before[name], after[name])]));
    const same =
      names.length === Object.keys(before).length && names.every((name) => name in before && kept[name] === before[name]);
    return (same ? before : kept) as T;
  }
  return after;
}

/** Hands back, for each item of a list that arrives in pieces, what it keeps of
 *  the item of the old list with the same id. */
export function keepTheUnchanged<T extends { id: string }>(before: readonly T[]): (item: T) => T {
  const held = new Map(before.map((item) => [item.id, item]));
  return (item) => keepWhatSaysTheSame(held.get(item.id), item);
}

/** Whether two lists hold the very same items in the same order, which is when
 *  putting one in place of the other would change nothing. */
export function sameItems<T>(one: readonly T[], other: readonly T[]): boolean {
  return one.length === other.length && one.every((item, index) => item === other[index]);
}
