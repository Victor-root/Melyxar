/*
 * When the server is used, as a week of hours: every playback the journal
 * keeps, laid over the hours of this browser, and the quietest stretch of the
 * week for a maintenance.
 *
 * Sorted here rather than on the server, which keeps its instants in
 * universal time and cannot know the hours of whoever looks: a playback falls
 * in the hour it really happened in, here, the summer's as well as the
 * winter's.
 */

import type { UsagePlayback } from "../../api";

export const DAYS = 7;
export const HOURS = 24;
const CELLS = DAYS * HOURS;

const MINUTE_MS = 60_000;
const HOUR_MS = 60 * MINUTE_MS;
export const WEEK_MS = 7 * 24 * HOUR_MS;

/** The week of hours, Monday first, midnight first in each day. */
export interface WeekOfHours {
  /** Minutes played per week on average, one cell per hour of the week. */
  minutes: number[];
  /** How many weeks the average is over. */
  weeks: number;
  /** Whether anything was played at all. */
  played: boolean;
}

/** The place of an instant's hour in the week, Monday at midnight first. */
export function cellOf(at: Date): number {
  return ((at.getDay() + 6) % DAYS) * HOURS + at.getHours();
}

/**
 * The minutes played in each hour of the week, on average per week, for one
 * account or for everybody, since an instant.
 *
 * Averaged over the weeks the journal really covers: on a server a fortnight
 * old, three months mean a fortnight, or its first weeks would be diluted by
 * weeks it did not exist. Never under one week, so a single evening does not
 * read as a habit seven times over.
 */
export function weekOfHours(
  playbacks: readonly UsagePlayback[],
  { account, since, now }: { account: number | null; since: number; now: number },
): WeekOfHours {
  const minutes = new Array<number>(CELLS).fill(0);
  let earliest = now;
  let played = false;
  for (const playback of playbacks) {
    const start = Date.parse(playback.from);
    const end = Math.min(start + playback.seconds * 1000, now);
    earliest = Math.min(earliest, start);
    if (end <= since || (account !== null && playback.account !== account)) {
      continue;
    }
    played = true;
    let at = Math.max(start, since);
    while (at < end) {
      const moment = new Date(at);
      /* The next hour of this browser's clock, which is not always an hour
         later on the day the clocks change. */
      let next = new Date(
        moment.getFullYear(),
        moment.getMonth(),
        moment.getDate(),
        moment.getHours() + 1,
      ).getTime();
      if (next <= at) {
        next = at + HOUR_MS;
      }
      minutes[cellOf(moment)] += (Math.min(next, end) - at) / MINUTE_MS;
      at = next;
    }
  }
  const weeks = Math.max(1, (now - Math.max(since, earliest)) / WEEK_MS);
  return { minutes: minutes.map((total) => total / weeks), weeks, played };
}

/** The quietest stretch of the week: where it starts, and what is played in it. */
export interface Quietest {
  /** Its first hour, by its place in the week. */
  start: number;
  hours: number;
  /** Minutes played in it per week on average. */
  minutes: number;
}

/** Below this, two stretches are as quiet as each other. */
const AS_QUIET = 1e-6;

/**
 * The stretch of `hours` hours of the week in which the least is played,
 * the week going round from Sunday night into Monday morning.
 *
 * Several are often as quiet, every hour of the night at nought: the one
 * chosen is in the middle of the longest run of them, as far as can be from
 * the hours somebody does watch.
 */
export function quietest(minutes: readonly number[], hours: number): Quietest {
  const sums = minutes.map((_, start) => {
    let sum = 0;
    for (let hour = 0; hour < hours; hour++) {
      sum += minutes[(start + hour) % CELLS];
    }
    return sum;
  });
  const least = Math.min(...sums);
  const quiet = sums.map((sum) => sum - least < AS_QUIET);
  if (quiet.every(Boolean)) {
    return { start: 0, hours, minutes: least };
  }
  /* Runs are counted from a stretch that is not quiet, so the one that goes
     round the end of the week is counted whole. */
  const first = quiet.indexOf(false);
  let best = { start: 0, length: 0 };
  let run = { start: 0, length: 0 };
  for (let step = 1; step <= CELLS; step++) {
    const start = (first + step) % CELLS;
    if (quiet[start]) {
      run = run.length === 0 ? { start, length: 1 } : { ...run, length: run.length + 1 };
      if (run.length > best.length) {
        best = run;
      }
    } else {
      run = { start: 0, length: 0 };
    }
  }
  return {
    start: (best.start + Math.floor((best.length - 1) / 2)) % CELLS,
    hours,
    minutes: least,
  };
}
