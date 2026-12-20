/*
 * What a search found among the episodes by their own title: a row above the
 * grid, which keeps to what stands on its own and leaves an episode inside
 * its season.
 *
 * Each card leads with its series and says where the episode sits in it, as
 * the row of what comes next does: the title alone would be a title nobody
 * placed.
 */

import { useEffect, useState } from "react";
import { api } from "../api";
import type { EpisodeCard, LibraryKind } from "../api";
import { Card } from "./card";
import { InOrder } from "./in-order";
import { Row, RowHead } from "./row";
import type { QuickLine } from "../music/search";
import { whichEpisode } from "../readable";
import type { Wording } from "../readable";
import { useSettings } from "../settings";

/** What these words find among the episodes, in this scope, read again
 *  whenever either changes. Nothing is asked while [looks] is false. */
export function useEpisodesFound(
  words: string,
  scope: { library?: string; kind?: LibraryKind },
  looks: boolean,
): EpisodeCard[] | null {
  const [found, setFound] = useState<EpisodeCard[] | null>(null);
  const { library, kind } = scope;
  useEffect(() => {
    if (!looks || !words.trim()) {
      setFound(null);
      return;
    }
    const stop = new AbortController();
    api
      .episodes(words.trim(), { library, kind }, stop.signal)
      .then(setFound)
      .catch(() => {});
    return () => stop.abort();
  }, [words, library, kind, looks]);
  return found;
}

/** Where an episode sits, short enough for a line of the search field: its
 *  season and number, then its series, which is what a line too short cuts
 *  rather than the number, as the cards of the rows say it. */
function placeOf(episode: EpisodeCard, t: Wording): string {
  if (episode.season_number === null || episode.episode_number === null) {
    return episode.series_title;
  }
  const which = t("home.up_next.short", {
    season: episode.season_number,
    episode: episode.episode_number,
  });
  return `${which} · ${episode.series_title}`;
}

/** The episodes found, as a few lines of the search field. */
export function quickLinesOfEpisodes(found: EpisodeCard[], room: number, t: Wording): QuickLine[] {
  return found.slice(0, room).map((episode) => ({
    key: `episode:${episode.id}`,
    to: `/work/${episode.id}`,
    title: episode.title,
    note: placeOf(episode, t),
    pictures: episode.wide.length > 0 ? episode.wide : episode.poster,
    color: episode.color,
    shape: "square" as const,
  }));
}

export function EpisodesFound({ found }: { found: EpisodeCard[] | null }) {
  const { t } = useSettings();
  if (!found || found.length === 0) {
    return null;
  }
  return (
    <section className="section">
      <RowHead title={t("search.episodes")} />
      <InOrder cards={found}>
        <Row single>
          {found.map((episode) => (
            <Card
              key={episode.id}
              card={episode}
              shape="lying"
              lead={episode.series_title}
              note={whichEpisode(episode, t)}
            />
          ))}
        </Row>
      </InOrder>
    </section>
  );
}
