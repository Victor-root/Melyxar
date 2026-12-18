import { describe, expect, it } from "vitest";
import { cellOf, HOURS, quietest, WEEK_MS, weekOfHours } from "./week-of-hours";
import type { UsagePlayback } from "../../api";

/** Monday the 9th of March 2026, at an hour of this machine's clock. */
const monday = (hour: number, minute = 0) => new Date(2026, 2, 9, hour, minute);

const playing = (account: number, from: Date, minutes: number): UsagePlayback => ({
  account,
  from: from.toISOString(),
  seconds: minutes * 60,
});

const everybody = { account: null, since: 0 };

describe("cellOf", () => {
  it("puts Monday at midnight first and Sunday at eleven last", () => {
    expect(cellOf(monday(0))).toBe(0);
    expect(cellOf(monday(21))).toBe(21);
    expect(cellOf(new Date(2026, 2, 15, 23))).toBe(6 * HOURS + 23);
  });
});

describe("weekOfHours", () => {
  it("lays a playback over every hour it covers, cut where the hours change", () => {
    const week = weekOfHours([playing(0, monday(20, 30), 90)], {
      ...everybody,
      now: monday(20, 30).getTime() + WEEK_MS,
    });
    expect(week.minutes[20]).toBeCloseTo(30);
    expect(week.minutes[21]).toBeCloseTo(60);
    expect(week.minutes.reduce((sum, minutes) => sum + minutes, 0)).toBeCloseTo(90);
    expect(week.played).toBe(true);
  });

  it("carries a playback past midnight into the next day", () => {
    const week = weekOfHours([playing(0, monday(23, 30), 60)], {
      ...everybody,
      now: monday(23).getTime() + WEEK_MS,
    });
    expect(week.minutes[23]).toBeCloseTo(30);
    expect(week.minutes[HOURS]).toBeCloseTo(30);
  });

  it("keeps every minute on the day the clocks change, wherever this machine is", () => {
    const from = new Date(2026, 2, 29, 1, 30);
    const week = weekOfHours([{ account: 0, from: from.toISOString(), seconds: 3600 }], {
      ...everybody,
      now: from.getTime() + WEEK_MS,
    });
    expect(week.minutes.reduce((sum, minutes) => sum + minutes, 0)).toBeCloseTo(60);
    expect(week.minutes[cellOf(from)]).toBeGreaterThan(0);
    expect(week.minutes[cellOf(new Date(from.getTime() + 3600_000 - 1))]).toBeGreaterThan(0);
  });

  it("averages over the weeks the journal covers, never under one", () => {
    const first = playing(0, monday(21), 60);
    const fourWeeksLater = monday(21).getTime() + 4 * WEEK_MS;
    expect(weekOfHours([first], { ...everybody, now: fourWeeksLater }).minutes[21]).toBeCloseTo(15);
    expect(weekOfHours([first], { ...everybody, now: monday(23).getTime() }).weeks).toBe(1);
  });

  it("counts only what was played since the period began, and from then on", () => {
    const now = monday(21).getTime() + 8 * WEEK_MS;
    const since = now - 4 * WEEK_MS;
    const week = weekOfHours(
      [playing(0, monday(21), 60), playing(0, new Date(since - 30 * 60_000), 60)],
      { account: null, since, now },
    );
    expect(week.weeks).toBeCloseTo(4);
    expect(week.minutes.reduce((sum, minutes) => sum + minutes, 0)).toBeCloseTo(30 / 4);
  });

  it("narrows to one account, still averaged over the whole journal", () => {
    const now = monday(21).getTime() + 2 * WEEK_MS;
    const week = weekOfHours([playing(0, monday(21), 60), playing(1, monday(21), 60)], {
      account: 1,
      since: 0,
      now,
    });
    expect(week.minutes[21]).toBeCloseTo(30);
    expect(weekOfHours([playing(0, monday(21), 60)], { account: 1, since: 0, now }).played).toBe(false);
  });

  it("does not count past now a playback still said to go on", () => {
    const week = weekOfHours([playing(0, monday(21), 120)], { ...everybody, now: monday(21, 30).getTime() });
    expect(week.minutes.reduce((sum, minutes) => sum + minutes, 0)).toBeCloseTo(30);
  });
});

describe("quietest", () => {
  const busy = (quiet: number[]) => {
    const minutes = new Array<number>(7 * HOURS).fill(10);
    for (const hour of quiet) {
      minutes[hour] = 0;
    }
    return minutes;
  };

  it("finds the stretch where the least is played", () => {
    const minutes = busy([]);
    minutes[50] = 1;
    minutes[51] = 2;
    expect(quietest(minutes, 2)).toEqual({ start: 50, hours: 2, minutes: 3 });
  });

  it("picks the middle of the longest run of stretches as quiet as each other", () => {
    /* Nothing from 1 to 6 on Tuesday morning, and nothing at 3 on Monday. */
    const minutes = busy([3, 25, 26, 27, 28, 29, 30]);
    expect(quietest(minutes, 2)).toEqual({ start: 27, hours: 2, minutes: 0 });
  });

  it("goes round from Sunday night into Monday morning", () => {
    const minutes = busy([166, 167, 0, 1]);
    expect(quietest(minutes, 4)).toEqual({ start: 166, hours: 4, minutes: 0 });
  });

  it("starts the week when every stretch is as quiet", () => {
    expect(quietest(new Array<number>(7 * HOURS).fill(0), 1)).toEqual({ start: 0, hours: 1, minutes: 0 });
  });
});
