/*
 * The week of hours the server is used, under the maintenance it is there to
 * help place: for everybody or one account, over a period, with the quietest
 * stretch for a maintenance of the length chosen.
 *
 * Looked at again whenever a line of the journal is written: every playback
 * that ends is one.
 */

import { useMemo, useState } from "react";
import type { CSSProperties } from "react";
import { api } from "../../api";
import { useAsked } from "../../asking";
import { Panel, Picker, Setting } from "../../components/panel";
import { ClockIcon } from "../../icons";
import { useJournalNews } from "../../live";
import { howMany, writtenMoment } from "../../readable";
import { useSettings } from "../../settings";
import { DAYS, HOURS, quietest, WEEK_MS, weekOfHours } from "./week-of-hours";

/** The periods offered, in weeks; none for everything the journal keeps. */
const PERIODS = { "4": 4, "13": 13, all: null } as const;
type Period = keyof typeof PERIODS;

/** The lengths of maintenance the quietest stretch is looked for, in hours. */
const LENGTHS = ["1", "2", "4"] as const;
type Length = (typeof LENGTHS)[number];

const EVERYBODY = "everybody";

/** The hours named over the table, every third one. */
const NAMED_EVERY = 3;

/** How dark a cell is drawn, from nought to one: an hour with anything
 *  played in it never as pale as one with nothing. */
function levelOf(minutes: number, most: number): number {
  return minutes > 0 && most > 0 ? 0.14 + 0.86 * (minutes / most) : 0;
}

/** An hour as the language says it, without the nought some put ahead of
 *  the hours before ten: "6 h" rather than "06 h", "6 AM" as it is. */
function hourOf(hour: number, language: string): string {
  return hourFormat(language)
    .formatToParts(new Date(2024, 0, 1, hour))
    .map((part) => (part.type === "hour" ? String(Number(part.value)) : part.value))
    .join("");
}

const hourFormats = new Map<string, Intl.DateTimeFormat>();

function hourFormat(language: string): Intl.DateTimeFormat {
  let format = hourFormats.get(language);
  if (!format) {
    format = new Intl.DateTimeFormat(language, { hour: "numeric" });
    hourFormats.set(language, format);
  }
  return format;
}

export function UsageHoursPanel() {
  const { t, language } = useSettings();
  const usage = useAsked((signal) => api.usageHours(signal));
  useJournalNews(usage.look);
  const [account, setAccount] = useState<string>(EVERYBODY);
  const [period, setPeriod] = useState<Period>("13");
  const [length, setLength] = useState<Length>("2");

  const accounts = usage.answer?.accounts ?? [];
  const chosen = accounts.findIndex((one) => one.id === account);
  const week = useMemo(() => {
    const now = Date.now();
    const weeks = PERIODS[period];
    return weekOfHours(usage.answer?.playbacks ?? [], {
      account: chosen === -1 ? null : chosen,
      since: weeks === null ? 0 : now - weeks * WEEK_MS,
      now,
    });
  }, [usage.answer, chosen, period]);
  const calmest = useMemo(() => quietest(week.minutes, Number(length)), [week, length]);
  const most = Math.max(...week.minutes);

  /* The first of January 2024 was a Monday. */
  const dayName = (day: number, weekday: "long" | "short" = "long") =>
    writtenMoment(new Date(2024, 0, 1 + (day % DAYS)), language, { weekday });
  const hourName = (hour: number) => hourOf(hour % HOURS, language);
  const minutesIn = (minutes: number) =>
    minutes > 0 && minutes < 0.5
      ? t("usage_hours.under_a_minute")
      : t("work.minutes", { count: Math.round(minutes) });
  const advised = (cell: number) =>
    (cell - calmest.start + DAYS * HOURS) % (DAYS * HOURS) < calmest.hours;

  const endCell = calmest.start + calmest.hours;
  /* A stretch that ends at midnight is said to end the next day. */
  const sameDay =
    Math.floor(calmest.start / HOURS) === Math.floor(endCell / HOURS);
  const where = {
    day: dayName(Math.floor(calmest.start / HOURS)),
    from: hourName(calmest.start % HOURS),
    to: hourName(endCell % HOURS),
    other_day: dayName(Math.floor(endCell / HOURS)),
  };

  return (
    <Panel icon={ClockIcon} title={t("usage_hours.title")} lead={t("usage_hours.lead")} wide>
      <div className="setting-tiles">
        <Setting stacked label={t("usage_hours.account")}>
          <Picker
            label={t("usage_hours.account")}
            value={chosen === -1 ? EVERYBODY : account}
            options={[
              [EVERYBODY, t("usage_hours.everybody")] as const,
              ...accounts.map((one) => [one.id, one.name] as const),
            ]}
            onPick={setAccount}
          />
        </Setting>
        <Setting stacked label={t("usage_hours.period")}>
          <Picker
            label={t("usage_hours.period")}
            value={period}
            options={(Object.keys(PERIODS) as Period[]).map(
              (one) => [one, t(`usage_hours.period_${one}`)] as const,
            )}
            onPick={setPeriod}
          />
        </Setting>
        <Setting stacked label={t("usage_hours.length")}>
          <Picker
            label={t("usage_hours.length")}
            value={length}
            options={LENGTHS.map(
              (hours) => [hours, howMany(Number(hours), "usage_hours.hours", t)] as const,
            )}
            onPick={setLength}
          />
        </Setting>
      </div>

      {usage.failure && (
        <p className="panel-notice panel-notice-trouble">{t("error.unreachable")}</p>
      )}
      {usage.answer && !week.played && <p className="empty-line">{t("usage_hours.none")}</p>}
      {usage.answer && week.played && (
        <>
          <p className="panel-say usage-advice">
            {t(sameDay ? "usage_hours.quietest" : "usage_hours.quietest_across", where)}{" "}
            <span className="usage-advice-how">
              {calmest.minutes < 0.5
                ? t("usage_hours.quietest_nobody")
                : t("usage_hours.quietest_minutes", { minutes: minutesIn(calmest.minutes) })}
            </span>
          </p>
          <div className="usage-week" role="table" aria-label={t("usage_hours.title")}>
            <div className="usage-row" role="row">
              <span aria-hidden="true" />
              {Array.from({ length: HOURS }, (_, hour) => (
                <span key={hour} className="usage-hour" role="columnheader">
                  {hour % NAMED_EVERY === 0 ? hourName(hour) : ""}
                </span>
              ))}
            </div>
            {Array.from({ length: DAYS }, (_, day) => (
              <div key={day} className="usage-row" role="row">
                <span className="usage-day" role="rowheader">
                  {dayName(day, "short")}
                </span>
                {Array.from({ length: HOURS }, (_, hour) => {
                  const cell = day * HOURS + hour;
                  const minutes = week.minutes[cell];
                  const said = t("usage_hours.cell", {
                    day: dayName(day),
                    from: hourName(hour),
                    to: hourName(hour + 1),
                    minutes: minutesIn(minutes),
                  });
                  return (
                    <span
                      key={hour}
                      role="cell"
                      className={`usage-cell${advised(cell) ? " usage-cell-advised" : ""}`}
                      style={{ "--level": levelOf(minutes, most) } as CSSProperties}
                      title={said}
                      aria-label={said}
                    />
                  );
                })}
              </div>
            ))}
          </div>
          <div className="usage-foot">
            <span className="usage-legend">
              {t("usage_hours.less")}
              <span className="usage-scale" aria-hidden="true" />
              {t("usage_hours.more")}
            </span>
            <span className="usage-legend">
              <span className="usage-cell usage-cell-advised usage-key" aria-hidden="true" />
              {t("usage_hours.advised")}
            </span>
            <span className="usage-over">
              {week.weeks < 1.5
                ? t("usage_hours.over_one_week")
                : t("usage_hours.over_weeks", { count: Math.round(week.weeks) })}
            </span>
          </div>
        </>
      )}
    </Panel>
  );
}
