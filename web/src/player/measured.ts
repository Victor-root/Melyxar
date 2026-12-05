/*
 * When the position a player tells the server was measured.
 *
 * The server keeps the freshest position of a film and refuses an older one,
 * which is what stops a device that reconnects from taking a film backwards.
 * That only works if the instant sent is the one the viewer last did
 * something: a film left paused sends the same position every few seconds,
 * and each of those said "now" would be fresher than anything done since on
 * another device. A film watched through on the other device after this one
 * was paused would then be put back where this one stopped, by a player
 * nobody was touching.
 *
 * So a paused film that has not moved says the instant it stopped, over and
 * over, and the server, which has heard of newer things, refuses it.
 */

/** A position, and the instant it was measured. */
export interface Measure {
  seconds: number;
  at: string;
}

/** What to say of `seconds`, given what was last said: the same instant for
 *  a paused film that has not moved, now for everything else. */
export function measuredAt(last: Measure | null, seconds: number, paused: boolean, now: Date): Measure {
  return paused && last !== null && last.seconds === seconds ? last : { seconds, at: now.toISOString() };
}
