/*
 * What the page opens on.
 *
 * Five works at the most, shown one at a time and full width. The first is
 * what somebody left halfway, because reaching for the film you were watching
 * is what people come here to do; then what an administrator put in front of
 * everybody, then what has just arrived, then what the server offers. The
 * server decided all that when it filled the row, and says why on each one,
 * so this never works it out a second time.
 *
 * It is a module, and the day the home page can be arranged by hand it is one
 * of the ones that can be turned off. Nothing here assumes it is always
 * drawn: an empty one draws nothing at all.
 */

import { useMemo } from "react";
import { Link, useNavigate } from "react-router-dom";
import { useMarks } from "../marks";
import type { HeroItem } from "../api";
import { howLong, whatTheFileHolds, whichEpisode } from "../readable";
import { useSettings } from "../settings";
import { InfoIcon, PlayIcon } from "../icons";
import { lengthOfAPlay } from "../watching";
import { Banner, BannerTitle } from "./banner";

/** How many genres are named beside a title. Two: past that it is a list of
 *  everything the film could be filed under rather than what it is. */
const GENRES_NAMED = 2;

export function Hero({ items }: { items: HeroItem[] }) {
  const { t } = useSettings();
  /* The same list from one drawing to the next, for the banner to know it
     holds the same works. */
  const works = useMemo(() => items.map((item) => ({ ...item, key: item.id })), [items]);
  return (
    <Banner
      items={works}
      label={t("home.hero")}
      words={(item) => ({
        above: (
          <>
            {item.tagline && <p className="hero-tagline">{item.tagline}</p>}
            {/* An episode is named by its series, which is the only name
                anybody remembers it by. */}
            <BannerTitle name={item.series_title ?? item.title} logo={item.logo} />
            <HeroFacts item={item} />
          </>
        ),
        overview: item.overview,
        buttons: (
          <>
            <HeroPlay item={item} />
            {/* A second way to the page only beside a button that plays: when
                the first one already opens it, two buttons would say the
                same. */}
            {opensThePage(item) || (
              <Link className="button button-large" to={`/work/${item.id}`}>
                <InfoIcon size={24} />
                {t("home.hero.open")}
              </Link>
            )}
          </>
        ),
        /* How far in it already is, under the buttons that carry on with it. */
        below: <HeroProgress item={item} />,
      })}
    />
  );
}

/** One line: what the film is, and then what the copy on the disk holds. They
 *  were two lines, and the second cost the synopsis one of its own, which is
 *  the line somebody actually reads. */
function HeroFacts({ item }: { item: HeroItem }) {
  const { t } = useSettings();
  return (
    <p className="hero-facts">
      <span>
        {[
          // An episode leads with which episode it is: the title above is
          // its series, so without this nobody knows where they left off.
          whichEpisode(item, t),
          item.year,
          item.runtime_minutes ? howLong(item.runtime_minutes, t) : null,
          ...item.genres.slice(0, GENRES_NAMED),
          item.episodes > 0 && item.watched_marks ? t("card.unwatched", { count: item.unwatched }) : null,
        ]
          .filter(Boolean)
          .join(" · ")}
      </span>

      {/* What the file itself holds. Beside the rest because it is what
          decides whether somebody watches this one here or on the screen in
          the other room, and because it is the one thing a catalogue cannot
          promise: it was read off the copy on the disk. */}
      <HeroBadges item={item} />
    </p>
  );
}

/** What the copy on the disk holds, as badges. Nothing at all for a work
 *  whose file nobody has analysed, rather than a row of empty pills. */
function HeroBadges({ item }: { item: HeroItem }) {
  const badges = whatTheFileHolds(item);

  if (badges.length === 0) {
    return null;
  }
  return (
    <span className="hero-badges">
      {badges.map((badge) => (
        <span className="hero-badge" key={badge}>
          {badge}
        </span>
      ))}
    </span>
  );
}

/**
 * How far in it already is.
 *
 * Where it stopped and how long it is, both spelled out: "one hour twelve of
 * two hours forty six" says at once how much was watched and how much is
 * left, which a bar alone never says and a count of minutes left says only
 * half of.
 */
function HeroProgress({ item }: { item: HeroItem }) {
  const { t } = useSettings();
  const resume = useMarks().resumeOf(item);

  const whole = lengthOfAPlay(item);
  if (resume === null || whole === null) {
    return null;
  }
  const done = Math.min(resume, whole);

  return (
    <p className="progress-line">
      <span className="progress-bar" aria-hidden="true">
        <span className="progress-done" style={{ width: `${(done / whole) * 100}%` }} />
      </span>
      <span>
        {t("home.hero.progress", {
          done: howLong(Math.round(done / 60), t),
          whole: howLong(Math.round(whole / 60), t),
        })}
      </span>
    </p>
  );
}

/** Whether the first button opens the page of the work rather than playing
 *  it: a series is opened, and so is a work with nothing on the disk. */
function opensThePage(item: HeroItem): boolean {
  return item.source === null || item.kind === "series";
}

/** Carry on, or start: what the button says comes from why the server put
 *  this work here, so the two never disagree. */
function HeroPlay({ item }: { item: HeroItem }) {
  const { t } = useSettings();
  const navigate = useNavigate();

  if (opensThePage(item)) {
    return (
      <Link className="button button-accent button-large" to={`/work/${item.id}`}>
        <PlayIcon size={30} />
        {t("home.hero.open")}
      </Link>
    );
  }
  return (
    <button
      type="button"
      className="button button-accent button-large"
      onClick={() => navigate(`/work/${item.id}?play`)}
    >
      <PlayIcon size={20} />
      {t(item.because === "started" ? "home.hero.carry_on" : "work.play")}
    </button>
  );
}
