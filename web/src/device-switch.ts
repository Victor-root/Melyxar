/*
 * What is chosen for this device alone, a yes or no or one of a few, kept in
 * its browser's storage rather than with the account: what suits one screen
 * says nothing of the others the same person uses.
 */

import { useSyncExternalStore } from "react";
import { safeRead, safeWrite } from "./i18n";

export interface DeviceChoice<Choice> {
  /** What is chosen now, read outside a component. */
  current: () => Choice;
  /** What is chosen, read where it is shown, and the way to choose. */
  useChoice: () => [Choice, (choice: Choice) => void];
}

export interface DeviceSwitch {
  /** Where it is now, read outside a component. */
  isOn: () => boolean;
  /** Where it is, read where it is shown, and the switch for it. */
  useSwitch: () => [boolean, (on: boolean) => void];
}

/** The choice kept under that name, the first of `choices` until one is made,
 *  with what to do each time another is. */
export function deviceChoice<Choice extends string>(
  kept: string,
  choices: readonly [Choice, ...Choice[]],
  moved?: (choice: Choice) => void,
): DeviceChoice<Choice> {
  const read = safeRead(kept);
  let chosen = choices.find((choice) => choice === read) ?? choices[0];
  const listeners = new Set<() => void>();
  const follow = (listener: () => void) => {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  };
  const move = (next: Choice) => {
    chosen = next;
    safeWrite(kept, next);
    moved?.(next);
    listeners.forEach((listener) => listener());
  };
  return {
    current: () => chosen,
    useChoice: () => [useSyncExternalStore(follow, () => chosen), move],
  };
}

/** The switch kept under that name, with what to do each time it is moved. */
export function deviceSwitch(kept: string, moved?: (on: boolean) => void): DeviceSwitch {
  const choice = deviceChoice(kept, ["no", "yes"], (chosen) => moved?.(chosen === "yes"));
  return {
    isOn: () => choice.current() === "yes",
    useSwitch: () => {
      const [chosen, choose] = choice.useChoice();
      return [chosen === "yes", (on) => choose(on ? "yes" : "no")];
    },
  };
}
