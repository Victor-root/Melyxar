/*
 * The whole page of one title that may not be on the server, read the way
 * the page of a title that is: its backdrop and poster, what it is, what it
 * is about, who made it and who is in it, and for a series its seasons. What
 * is said comes from the provider; what is offered beside it is asking for
 * the title, or opening it once it is here.
 */

import { useState } from "react";
import type { ReactNode } from "react";
import { useParams } from "react-router-dom";
import { useAsked } from "../asking";
import { CreditNames } from "../components/credit-names";
import { LongRow } from "../components/long-row";
import { Row, RowHead } from "../components/row";
import { Panel } from "../components/panel";
import { useShownPicture } from "../components/picture";
import { BasketIcon, DiscIcon, EyeOffIcon, FilmIcon, HeartIcon, PeopleIcon, PlaybackIcon, StarIcon } from "../icons";
import { QuietLink } from "../navigating";
import { elsewhere, groupCrew } from "../screens/work";
import { howLong, howMany, outOfTen, readableDay, numberOfOne } from "../readable";
import { useSettings } from "../settings";
import { requestsApi } from "./api";
import type { Catalogue, Found, Reason, Release, TitlePage, TitlePerson } from "./api";
import { AskDialog } from "./ask";
import { gatheredAddress } from "./gathered";
import { somebodyAddress } from "./person";
import { usePutAside } from "./quick";
import { ReleaseLine } from "./releases";
import { releaseWords } from "./release-words";
import { StandingBar } from "./standing-bar";
import { useRequests } from "./store";
import { Tile } from "./tile";
import { TrailerButton } from "./trailer-button";
import { useTabPage } from "../tab-page";

function Face({ person }: { person: TitlePerson }) {
  const [failed, setFailed] = useState(false);
  return (
    <article className="card card-standing card-person" data-card>
      <div className="card-picture">
        {person.photo && !failed ? (
          <img
            src={person.photo}
            alt=""
            loading="lazy"
            decoding="async"
            draggable={false}
            onError={() => setFailed(true)}
          />
        ) : (
          <span className="card-initial" aria-hidden="true">
            {person.name.slice(0, 1)}
          </span>
        )}
        <QuietLink className="card-open" to={somebodyAddress(person.id)} title={person.name} draggable={false}>
          <span className="visually-hidden">{person.name}</span>
        </QuietLink>
      </div>
      <span className="card-line">
        <span className="card-title">{person.name}</span>
      </span>
      <span className="card-year">{person.character ?? ""}</span>
    </article>
  );
}

export function RequestTitlePage() {
  const { catalogue, id } = useParams();
  const { t, language } = useSettings();
  const { access, asideOf } = useRequests();
  const putAside = usePutAside();
  const title = useAsked(
    (signal) => requestsApi.title(catalogue as Catalogue, id ?? "", language, signal),
    [catalogue, id, language],
    `request-title:${language}:${catalogue}:${id}`,
  );
  const [asking, setAsking] = useState(false);
  /* A picture the provider does not hand over leaves the page as it is for a
     title without one, never a broken picture. */
  const [posterFailed, setPosterFailed] = useState(false);
  const [backdropFailed, setBackdropFailed] = useState(false);
  useTabPage(title.answer?.found.title);

  if (access === null) {
    return null;
  }
  if (!access.may_ask || (catalogue !== "films" && catalogue !== "series")) {
    return (
      <main className="page">
        <p className="notice">{t("error.not_found")}</p>
      </main>
    );
  }
  const page = title.answer;
  if (!page) {
    return (
      <main className="page" aria-busy={title.failure ? undefined : "true"}>
        {title.failure && <p className="notice">{t("error.unreachable")}</p>}
      </main>
    );
  }

  const { found } = page;
  const kind = catalogue === "films" ? "movie" : "series";
  const day = page.release_date ? readableDay(page.release_date, language) : null;
  const facts = [
    day ?? (found.year !== null ? String(found.year) : null),
    page.seasons.length > 0 ? howMany(page.seasons.length, "work.season_count", t) : null,
    page.runtime_minutes ? howLong(page.runtime_minutes, t) : null,
  ].filter((fact): fact is string => Boolean(fact));
  const links = [
    { provider: "tmdb", address: elsewhere("tmdb", found.tmdb_id, kind) },
    ...(page.imdb_id ? [{ provider: "imdb", address: elsewhere("imdb", page.imdb_id, kind) }] : []),
  ];
  const aside = asideOf(found.catalogue, found.tmdb_id) ?? page.put_aside;

  return (
    <main className="work">
      {page.backdrop && !backdropFailed && (
        <div className="work-backdrop" aria-hidden="true">
          <img src={page.backdrop} alt="" fetchPriority="high" onError={() => setBackdropFailed(true)} />
        </div>
      )}

      <section className="work-top">
        <div className="work-poster">
          {page.big_poster && !posterFailed ? (
            <img src={page.big_poster} alt="" onError={() => setPosterFailed(true)} />
          ) : (
            <div className="work-poster-empty" aria-hidden="true">
              <FilmIcon size={64} />
            </div>
          )}
        </div>

        <div className="work-body">
          <h1 className="work-title">{found.title}</h1>
          {page.tagline && <p className="work-tagline">{page.tagline}</p>}

          <p className="work-facts">
            {page.rating !== null && page.rating > 0 && (
              <span className="work-rating" title={t("rating.tmdb")}>
                <span className="work-rating-mark work-rating-tmdb" aria-hidden="true">
                  TMDB
                </span>
                {outOfTen(page.rating)}
              </span>
            )}
            {facts.length > 0 && <span>{facts.join(" · ")}</span>}
            {page.age_rating && <span className="work-badge">{page.age_rating}</span>}
            {page.genres.length > 0 && <span>{page.genres.join(", ")}</span>}
          </p>

          <div className="work-actions">
            <StandingBar found={found} onAsk={() => setAsking(true)} large />
            <TrailerButton trailers={page.trailers} title={found.title} />
            {found.held === null && (
              <button
                type="button"
                className="button button-large"
                aria-pressed={aside}
                onClick={() => putAside(found, !aside)}
              >
                <EyeOffIcon size={20} />
                {t(aside ? "requests.offer_again" : "requests.not_wanted")}
              </button>
            )}
          </div>

          {found.overview ? (
            <div className="work-synopsis">
              <p className="work-overview">{found.overview}</p>
            </div>
          ) : (
            <p className="work-overview work-overview-empty">{t("work.no_overview")}</p>
          )}

          <dl className="work-credits">
            {groupCrew(page.crew).map(([role, people]) => (
              <div key={role} className="work-credit">
                <dt>{t(`credit.${role}`)}</dt>
                <CreditNames names={people.map((one) => ({ name: one.name, to: somebodyAddress(one.id) }))} />
              </div>
            ))}
            {page.studios.length > 0 && (
              <div className="work-credit">
                <dt>{t("media.studios")}</dt>
                <CreditNames
                  names={page.studios.map((one) => ({
                    name: one.name,
                    to: gatheredAddress("studio", one.id, one.name),
                  }))}
                />
              </div>
            )}
            {page.collection && (
              <div className="work-credit">
                <dt>{t("work.saga")}</dt>
                <CreditNames
                  names={[
                    {
                      name: page.collection.name,
                      to: gatheredAddress("saga", page.collection.id, page.collection.name),
                    },
                  ]}
                />
              </div>
            )}
            <div className="work-credit">
              <dt>{t("media.links")}</dt>
              <dd className="work-links">
                {links.map((link) => (
                  <a
                    key={link.provider}
                    className="work-link"
                    href={link.address}
                    target="_blank"
                    rel="noreferrer noopener"
                  >
                    {t(`provider.${link.provider}`)}
                  </a>
                ))}
              </dd>
            </div>
          </dl>
        </div>
      </section>

      <WhyAndWhere page={page} />

      {page.seasons.length > 0 && (
        <section className="section">
          <RowHead mark={<FilmIcon size={24} />} title={t("work.seasons")} />
          <ul className="request-season-list">
            {page.seasons.map((season) => (
              <li key={season.number} className="request-season-item">
                <span className="request-season-name">{numberOfOne("season", season.number, t)}</span>
                <span className="request-others">{t("requests.episodes", { count: season.episodes })}</span>
                {season.held && <span className="state-pill state-ok">{t("requests.season_here")}</span>}
              </li>
            ))}
          </ul>
        </section>
      )}

      <Faces title={t("work.cast")} people={page.cast} />
      {found.catalogue === "series" && <Guests series={found.tmdb_id} />}

      <Alike found={found} />

      {asking && <AskDialog found={found} onClose={() => setAsking(false)} />}
    </main>
  );
}

/** People with their faces, all of them: somebody's own page leads to every
 *  title that credits them. */
function Faces({ title, people }: { title: string; people: TitlePerson[] }) {
  if (people.length === 0) {
    return null;
  }
  return (
    <section className="section">
      <RowHead mark={<PeopleIcon size={24} />} title={title} />
      <LongRow>
        {people.map((person, index) => (
          <Face key={`${person.id}-${index}`} person={person} />
        ))}
      </LongRow>
    </section>
  );
}

/** Everybody who came into an episode of the series, asked for once its page
 *  stands. */
function Guests({ series }: { series: string }) {
  const { t, language } = useSettings();
  const { answer } = useAsked(
    (signal) => requestsApi.guests(series, language, signal),
    [series, language],
    `request-guests:${language}:${series}`,
  );
  return <Faces title={t("work.guest_stars")} people={answer ?? []} />;
}

/** One line of a panel: what it is about, and what is known of it. */
function Known({ mark, title, detail, off }: { mark: ReactNode; title: string; detail: string; off?: boolean }) {
  return (
    <li className={off ? "known known-off" : "known"}>
      <span className="known-mark" aria-hidden="true">
        {mark}
      </span>
      <span className="known-words">
        <strong>{title}</strong>
        <span>{detail}</span>
      </span>
    </li>
  );
}

function ReasonShown({ reason }: { reason: Reason }) {
  const { t } = useSettings();
  const { picture, itDidNotLoad } = useShownPicture(reason.for === "genres" ? [] : reason.poster);
  if (reason.for === "genres") {
    return (
      <Known mark={<HeartIcon size={20} filled={false} />} title={reason.names.join(", ")} detail={t("requests.why.genres")} />
    );
  }
  return (
    <Known
      mark={
        picture ? (
          <img src={picture.src} srcSet={picture.srcSet} sizes="40px" alt="" onError={itDidNotLoad} />
        ) : (
          <PeopleIcon size={20} />
        )
      }
      title={t(`requests.why.${reason.for}`, { name: reason.name })}
      detail={howMany(reason.titles, "requests.why.met", (key, values) => t(key, { title: reason.last_title, ...values }))}
    />
  );
}

/** Every way a title can be had, those nobody knows of said as such: a disc
 *  nobody wrote down may well be sold. */
function WaysOut({ release }: { release: Release }) {
  const { t } = useSettings();
  const unknown = t("requests.release.unknown");
  const ways = [
    { mark: <PlaybackIcon size={20} />, name: "streaming", by: release.streaming.join(", ") },
    { mark: <BasketIcon size={20} />, name: "on_demand", by: release.on_demand.join(", ") },
    { mark: <DiscIcon size={20} />, name: "on_disc", by: release.on_disc ? t("requests.release.out") : "" },
  ];
  return (
    <ul className="known-list">
      {ways.map((way) => (
        <Known
          key={way.name}
          mark={way.mark}
          title={t(`requests.release.way.${way.name}`)}
          detail={way.by || unknown}
          off={!way.by}
        />
      ))}
    </ul>
  );
}

/** Why the title should please this account, and where it is out. */
function WhyAndWhere({ page }: { page: TitlePage }) {
  const { t, language } = useSettings();
  const { found, release, reasons } = page;
  const country = release && new Intl.DisplayNames([language], { type: "region" }).of(release.country);
  const said = releaseWords(release, t);
  if (reasons.length === 0 && !release) {
    return null;
  }
  return (
    <div className="panels title-panels">
      {reasons.length > 0 && (
        <Panel icon={StarIcon} title={t("requests.why")}>
          <ul className="known-list">
            {reasons.map((reason) => (
              <ReasonShown key={reason.for === "genres" ? "genres" : `${reason.for}:${reason.name}`} reason={reason} />
            ))}
          </ul>
        </Panel>
      )}
      {release && (
        <Panel
          icon={PlaybackIcon}
          title={t("requests.release.where")}
          lead={country ?? undefined}
          action={said && said.stage !== "out" ? <ReleaseLine catalogue={found.catalogue} tmdbId={found.tmdb_id} /> : undefined}
        >
          <WaysOut release={release} />
          <p className="offered-source">{t("requests.release.source")}</p>
        </Panel>
      )}
    </div>
  );
}

/** What goes with the title, here or not. Asked for on its own: finding it
 *  takes a question for each thing the title is about, and the page does not
 *  wait for it. */
function Alike({ found }: { found: Found }) {
  const { t, language } = useSettings();
  const { catalogue, tmdb_id: id } = found;
  const alike = useAsked(
    (signal) => requestsApi.alike(catalogue, id, { page: 1, here: true, language }, signal),
    [catalogue, id, language],
    `request-alike:${language}:${catalogue}:${id}`,
  );
  if (!alike.answer?.length) {
    return null;
  }
  return (
    <section className="section">
      <RowHead mark={<FilmIcon size={24} />} title={t("requests.alike")} />
      <Row>
        {alike.answer.map((one) => (
          <Tile key={`${one.catalogue}:${one.tmdb_id}`} found={one} />
        ))}
      </Row>
    </section>
  );
}
