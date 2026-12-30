/*
 * The titles put forward one at a time on the page of requests: the banner it
 * opens on, and the gem further down, each over its own wide picture with why
 * it is there.
 */

import { useMemo, useState } from "react";
import type { Picture } from "../api";
import { Banner, BannerTitle } from "../components/banner";
import { useShownPicture } from "../components/picture";
import { EyeOffIcon, InfoIcon, StarIcon } from "../icons";
import { howLong, outOfTen } from "../readable";
import { useSettings } from "../settings";
import { Link } from "react-router-dom";
import type { Because, Found, PutForward, Showcase } from "./api";
import { AskDialog } from "./ask";
import { titleAddress } from "./card";
import { usePutAside } from "./quick";
import { ReleaseLine } from "./releases";
import { StandingBar } from "./standing-bar";
import { TrailerButton } from "./trailer-button";

/** How many genres are named beside a title. */
const GENRES_NAMED = 2;

/** A picture of the provider, whose size it does not say. */
function pictureAt(address: string | null): Picture[] {
  return address ? [{ url: address, width: null, height: null }] : [];
}

function Facts({ title }: { title: PutForward }) {
  const { t } = useSettings();
  return (
    <p className="hero-facts">
      {title.rating !== null && title.rating > 0 && (
        <span className="work-rating" title={t("rating.tmdb")}>
          <span className="work-rating-mark work-rating-tmdb" aria-hidden="true">
            TMDB
          </span>
          {outOfTen(title.rating)}
        </span>
      )}
      <span>
        {[
          t(`requests.catalogue.${title.found.catalogue}`),
          title.found.year,
          title.runtime_minutes ? howLong(title.runtime_minutes, t) : null,
          ...title.genres.slice(0, GENRES_NAMED),
        ]
          .filter(Boolean)
          .join(" · ")}
      </span>
    </p>
  );
}

/** Why a title is there, with the poster of the one it comes from. */
function Why({ because }: { because: Because }) {
  const { t } = useSettings();
  const { picture, itDidNotLoad } = useShownPicture(because.poster);
  return (
    <p className="offered-why">
      {picture && <img src={picture.src} srcSet={picture.srcSet} sizes="26px" alt="" onError={itDidNotLoad} />}
      <span>
        {t(`requests.because.${because.of}`)}
        {because.title && <strong> {because.title}</strong>}
      </span>
    </p>
  );
}

function Buttons({ title, onAsk }: { title: PutForward; onAsk: (found: Found) => void }) {
  const { t } = useSettings();
  const putAside = usePutAside();
  const { found } = title;
  return (
    <>
      <StandingBar found={found} onAsk={() => onAsk(found)} large />
      <TrailerButton trailers={title.trailers} title={found.title} />
      <Link className="button button-large" to={titleAddress(found.catalogue, found.tmdb_id)}>
        <InfoIcon size={24} />
        {t("home.hero.open")}
      </Link>
      <button
        type="button"
        className="button button-large offered-not-wanted"
        title={t("requests.not_wanted")}
        aria-label={t("requests.not_wanted_for", { title: found.title })}
        onClick={() => putAside(found, true)}
      >
        <EyeOffIcon size={22} />
      </button>
    </>
  );
}

export function LeadingTitles({ titles }: { titles: Showcase["banner"] }) {
  const { t } = useSettings();
  const [asking, setAsking] = useState<Found | null>(null);
  const items = useMemo(
    () =>
      titles.map((title) => ({
        key: `${title.found.catalogue}:${title.found.tmdb_id}`,
        title: title.found.title,
        backdrop: pictureAt(title.backdrop),
        told: title,
      })),
    [titles],
  );
  return (
    <>
      <Banner
        items={items}
        className="hero-offered"
        label={t("requests.leading")}
        words={({ told }) => ({
          above: (
            <>
              <Why because={told.because} />
              <BannerTitle name={told.found.title} logo={pictureAt(told.logo)} />
              <Facts title={told} />
            </>
          ),
          overview: told.found.overview,
          buttons: <Buttons title={told} onAsk={setAsking} />,
          below: <ReleaseLine catalogue={told.found.catalogue} tmdbId={told.found.tmdb_id} />,
        })}
      />
      {asking && <AskDialog found={asking} onClose={() => setAsking(null)} />}
    </>
  );
}

export function Gem({ gem }: { gem: NonNullable<Showcase["gem"]> }) {
  const { t } = useSettings();
  const [asking, setAsking] = useState(false);
  const { picture, itDidNotLoad } = useShownPicture(pictureAt(gem.backdrop));
  return (
    <section className="section gem">
      {picture && (
        <img className="gem-picture" src={picture.src} alt="" loading="lazy" decoding="async" onError={itDidNotLoad} />
      )}
      <div className="gem-words">
        <p className="gem-kind">
          <StarIcon size={17} />
          {t("requests.gem")}
        </p>
        <BannerTitle name={gem.found.title} logo={pictureAt(gem.logo)} />
        <Facts title={gem} />
        <p className="gem-overview">{gem.found.overview}</p>
        <p className="gem-why">
          {gem.genre ? t("requests.gem_in", { genre: gem.genre }) : t("requests.gem_why")}
        </p>
        <ReleaseLine catalogue={gem.found.catalogue} tmdbId={gem.found.tmdb_id} />
        <div className="hero-buttons">
          <Buttons title={gem} onAsk={() => setAsking(true)} />
        </div>
      </div>
      {asking && <AskDialog found={gem.found} onClose={() => setAsking(false)} />}
    </section>
  );
}
