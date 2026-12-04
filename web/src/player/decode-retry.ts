/*
 * A browser can lose its video decoder while a film is paused: the machine
 * slept, the graphics driver was reset, the tab was frozen for a while. It
 * says so when the film is started again, as a decoding error on the element,
 * and the same pieces handed to a new decoder play without a problem. So the
 * first answer to that error is to open the film again where the viewer stands,
 * not to tell them their browser cannot read it.
 *
 * Once, not for good: a decoding error that comes back right after is the
 * film's own, and is told to the viewer as before.
 */

/** A decoding error closer than this to the last try is not a lost decoder. */
export const TRY_THE_DECODER_AGAIN_AFTER_MS = 30_000;

/** Whether a decoding error at `now` is worth opening the film again for,
 *  given when that last was done, if ever. */
export function mayOpenAgainAfterDecodeError(lastTriedAt: number | null, now: number): boolean {
  return lastTriedAt === null || now - lastTriedAt >= TRY_THE_DECODER_AGAIN_AFTER_MS;
}
