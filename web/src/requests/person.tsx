/*
 * The page of somebody credited on a title that may not be here: who they
 * are, then everything they made, films and series apart, each with where it
 * stands and the way to ask for it.
 */

import { useRef, useState } from "react";
import { useParams } from "react-router-dom";
import { useAsked } from "../asking";
import { AboutSomebody } from "../components/about-somebody";
import { PageBackdrop } from "../components/backdrop";
import { useMadeInTurn, waitingAt } from "../components/in-turn";
import { RowHead } from "../components/row";
import { FilmIcon, SeriesIcon } from "../icons";
import { useSettings } from "../settings";
import { useTabPage } from "../tab-page";
import { Answer } from "./answer";
import { requestsApi } from "./api";
import type { Found } from "./api";
import { AskDialog } from "./ask";
import { useRequests } from "./store";

/** How many titles are made at first, and at each turn after: a career runs
 *  to hundreds of them. */
const FIRST = 12;
const STEP = 24;

/** Where the page of somebody is. */
export function somebodyAddress(id: string): string {
  return `/requests/person/${encodeURIComponent(id)}`;
}

export function RequestPersonPage() {
  const { id = "" } = useParams();
  const { t, language } = useSettings();
  const { access } = useRequests();
  const asked = useAsked(
    (signal) => requestsApi.person(id, language, signal),
    [id, language],
    `request-person:${language}:${id}`,
  );
  const [asking, setAsking] = useState<Found | null>(null);
  const somebody = asked.waiting ? null : asked.answer;
  useTabPage(somebody?.name);

  if (access === null) {
    return null;
  }
  if (!access.may_ask) {
    return (
      <main className="page">
        <p className="notice">{t("error.not_found")}</p>
      </main>
    );
  }
  if (!somebody) {
    return (
      <main className="page" aria-busy={asked.failure ? undefined : "true"}>
        {asked.failure && <p className="notice">{t("error.unreachable")}</p>}
      </main>
    );
  }

  const photo = somebody.photo ? [{ url: somebody.photo, width: null, height: null }] : [];
  const films = somebody.works.filter((one) => one.catalogue === "films");
  const series = somebody.works.filter((one) => one.catalogue === "series");
  return (
    <>
      <PageBackdrop />
      <main className="work person">
        <AboutSomebody id={id} person={{ ...somebody, photo }} />
        {films.length > 0 && (
          <section className="section">
            <RowHead mark={<FilmIcon size={24} />} title={t("person.films")} />
            <Career name={`films:${id}`} works={films} onAsk={setAsking} />
          </section>
        )}
        {series.length > 0 && (
          <section className="section">
            <RowHead mark={<SeriesIcon size={24} />} title={t("person.series")} />
            <Career name={`series:${id}`} works={series} onAsk={setAsking} />
          </section>
        )}
        {asking && <AskDialog found={asking} onClose={() => setAsking(null)} />}
      </main>
    </>
  );
}

function Career({ name, works, onAsk }: { name: string; works: Found[]; onAsk: (found: Found) => void }) {
  const grid = useRef<HTMLDivElement>(null);
  const isMade = useMadeInTurn(grid, { count: works.length, first: FIRST, step: STEP, name });
  return (
    <div ref={grid} className="request-grid">
      {works.map((one, place) =>
        isMade(place) ? (
          <Answer key={one.tmdb_id} found={one} onAsk={() => onAsk(one)} />
        ) : (
          <div key={one.tmdb_id} className="request-card request-card-waiting" {...waitingAt(place)} />
        ),
      )}
    </div>
  );
}
