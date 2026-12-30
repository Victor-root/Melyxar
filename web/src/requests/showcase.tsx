/*
 * What the page of requests offers before anything is typed: what goes with
 * all this account watched and likes, what it left unfinished, what everybody looks at, somebody it keeps meeting, a gem,
 * and what cinemas show.
 */

import { Link } from "react-router-dom";
import { useAsked } from "../asking";
import { useShownPicture } from "../components/picture";
import { Row, RowHead } from "../components/row";
import { useSettings } from "../settings";
import { requestsApi } from "./api";
import type { FamiliarFace, Found, OfferedRow, Showcase } from "./api";
import { alikeAddress, moreAddress } from "./addresses";
import { Gem } from "./leading";
import { somebodyAddress } from "./person";
import { useRequests } from "./store";
import { Tile } from "./tile";
import { Unfinished } from "./unfinished";

function nameOf(found: Found): string {
  return `${found.catalogue}:${found.tmdb_id}`;
}

/** A row without the titles put aside, here or a moment ago. */
function Tiles({ titles }: { titles: Found[] }) {
  const { asideOf } = useRequests();
  return (
    <Row>
      {titles
        .filter((one) => asideOf(one.catalogue, one.tmdb_id) !== true)
        .map((one) => (
          <Tile key={nameOf(one)} found={one} mayPutAside />
        ))}
    </Row>
  );
}

function Offered({ row }: { row: OfferedRow }) {
  const { t } = useSettings();
  const { because } = row;
  const { picture, itDidNotLoad } = useShownPicture(because.poster);
  if (because.title === null || because.catalogue === null || because.tmdb_id === null) {
    return (
      <section className="section">
        {because.of === "taste" ? (
          <RowHead title={t("requests.because.taste")} to="/requests/recommended" />
        ) : (
          <RowHead title={t("requests.suggested_popular")} to={moreAddress(row.catalogue)}>
            <span className="request-kind">{t(`requests.catalogue.${row.catalogue}`)}</span>
          </RowHead>
        )}
        <Tiles titles={row.items} />
      </section>
    );
  }
  return (
    <section className="section">
      <RowHead
        mark={
          picture && (
            <img
              className="row-seed"
              src={picture.src}
              srcSet={picture.srcSet}
              sizes="38px"
              alt=""
              onError={itDidNotLoad}
            />
          )
        }
        above={t(`requests.because.${because.of}`)}
        title={because.title}
        to={alikeAddress(because.catalogue, because.tmdb_id, because.title)}
      />
      <Tiles titles={row.items} />
    </section>
  );
}

function Face({ face }: { face: FamiliarFace }) {
  const { t } = useSettings();
  const { picture, itDidNotLoad } = useShownPicture(
    face.photo ? [{ url: face.photo, width: null, height: null }] : [],
  );
  return (
    <section className="section familiar">
      {picture && (
        <img className="familiar-photo" src={picture.src} alt="" loading="lazy" decoding="async" onError={itDidNotLoad} />
      )}
      <div className="familiar-words">
        <p className="familiar-kind">{t("requests.face")}</p>
        <h2>{face.name}</h2>
        <p>{t("requests.face_met", { count: face.titles, title: face.last_title })}</p>
        <Link className="button" to={somebodyAddress(face.id)}>
          {t("requests.face_all")}
        </Link>
      </div>
      <div className="familiar-titles">
        <Tiles titles={face.items} />
      </div>
    </section>
  );
}

/** What cinemas show, asked for on its own: telling the films out no other way
 *  from the rest takes a question for each. */
function InCinemas() {
  const { t, language } = useSettings();
  const films = useAsked((signal) => requestsApi.cinemas(1, language, signal), [language], `requests:cinemas:${language}`);
  if (!films.answer?.length) {
    return null;
  }
  return (
    <section className="section">
      <RowHead title={t("requests.in_cinemas")} to="/requests/cinemas" />
      <p className="offered-lead">{t("requests.in_cinemas_why")}</p>
      <Tiles titles={films.answer} />
    </section>
  );
}

export function ShowcaseRows({ showcase }: { showcase: Showcase }) {
  const { t } = useSettings();
  const { asideOf } = useRequests();
  const wanted = (found: Found) => asideOf(found.catalogue, found.tmdb_id) !== true;
  const [first, ...others] = showcase.rows;
  const unfinished = showcase.unfinished.filter((one) => wanted(one.missing));
  return (
    <>
      {first && <Offered row={first} />}
      {unfinished.length > 0 && (
        <section className="section">
          <RowHead title={t("requests.unfinished")} />
          <div className="unfinished-ones">
            {unfinished.map((one) => (
              <Unfinished key={nameOf(one.missing)} one={one} />
            ))}
          </div>
        </section>
      )}
      {showcase.week.length > 0 && (
        <section className="section">
          <RowHead title={t("requests.week")} to="/requests/week" />
          <Row>
            {showcase.week.map((one, place) => (
              <Tile key={nameOf(one)} found={one} rank={place + 1} />
            ))}
          </Row>
        </section>
      )}
      {showcase.face && <Face face={showcase.face} />}
      {others.map((row) => (
        <Offered key={row.because.tmdb_id ?? row.catalogue} row={row} />
      ))}
      {showcase.gem && wanted(showcase.gem.found) && <Gem gem={showcase.gem} />}
      <InCinemas />
      <p className="offered-source">{t("requests.release.source")}</p>
    </>
  );
}
