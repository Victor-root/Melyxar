/*
 * Where the titles on the screen are out, asked for together and held for the
 * whole visit.
 *
 * Every tile of a page of requests has a line for it, and the page would
 * otherwise put one question for each: the ones drawn together are asked
 * about together, a few at a time so that the first lines come early.
 */

import { useCallback, useSyncExternalStore } from "react";
import { AbroadIcon, CinemaIcon, ClockIcon } from "../icons";
import { useSettings } from "../settings";
import { requestsApi } from "./api";
import type { Catalogue, Release } from "./api";
import { releaseWords } from "./release-words";

/** How many titles one question is about. */
const ASKED_TOGETHER = 20;

/** What is known, by language, catalogue and number; nothing for a title the
 *  server would not answer for. */
const known = new Map<string, Release | null>();
/** Who waits for each. */
const waiting = new Map<string, Set<() => void>>();
/** The titles asked about or about to be, and those of them no question was
 *  put for yet. */
const asked = new Set<string>();
let wanted: string[] = [];

function askTogether() {
  const languages = new Map<string, string[]>();
  for (const name of wanted) {
    const [language, ...title] = name.split(":");
    languages.set(language, [...(languages.get(language) ?? []), title.join(":")]);
  }
  wanted = [];
  for (const [language, titles] of languages) {
    for (let at = 0; at < titles.length; at += ASKED_TOGETHER) {
      void askAbout(titles.slice(at, at + ASKED_TOGETHER), language);
    }
  }
}

async function askAbout(titles: string[], language: string) {
  const answered = await requestsApi.releases(titles, language).catch(() => null);
  const found = new Map(answered?.map((one) => [`${one.catalogue}:${one.tmdb_id}`, one]));
  for (const title of titles) {
    const name = `${language}:${title}`;
    // Asked again by the next tile of it when the server could not be reached.
    if (answered) {
      known.set(name, found.get(title) ?? null);
    } else {
      asked.delete(name);
    }
    waiting.get(name)?.forEach((tell) => tell());
  }
}

/** Where a title is out: nothing yet, or null when it could not be told. */
export function useRelease(catalogue: Catalogue, tmdbId: string): Release | null | undefined {
  const { language } = useSettings();
  const name = `${language}:${catalogue}:${tmdbId}`;
  const follow = useCallback(
    (tell: () => void) => {
      const others = waiting.get(name) ?? new Set();
      waiting.set(name, others.add(tell));
      if (!asked.has(name)) {
        asked.add(name);
        if (wanted.push(name) === 1) {
          queueMicrotask(askTogether);
        }
      }
      return () => {
        others.delete(tell);
        if (others.size === 0) {
          waiting.delete(name);
        }
      };
    },
    [name],
  );
  return useSyncExternalStore(follow, () => known.get(name));
}

const MARKS = { abroad: AbroadIcon, cinemas: CinemaIcon, coming: ClockIcon };

/** The line under a title saying where it is out. Its room is kept until it
 *  is known, so nothing moves when it comes. */
export function ReleaseLine({ catalogue, tmdbId }: { catalogue: Catalogue; tmdbId: string }) {
  const { t } = useSettings();
  const said = releaseWords(useRelease(catalogue, tmdbId), t);
  const Mark = said && said.stage !== "out" ? MARKS[said.stage] : null;
  return (
    <span className="release-line" data-stage={said?.stage} title={said?.words}>
      {Mark && <Mark size={14} />}
      <span>{said?.words}</span>
    </span>
  );
}
