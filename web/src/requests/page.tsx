/*
 * The requests, on a page of their own for an account that may make them:
 * what to ask for, chosen for it or looked up, and the requests it made.
 * Reached from a button of the bar at the top, which shows only while
 * requests are on and this account may ask.
 */

import { useMemo } from "react";
import type { ReactNode } from "react";
import { refusalAbout, useAsked } from "../asking";
import { clearOfTheBar } from "../bar-room";
import { PageBackdrop } from "../components/backdrop";
import { TabsBar } from "../components/tabs-bar";
import { recall } from "../kept";
import { useGoTo } from "../navigating";
import { useSettings } from "../settings";
import { requestsApi } from "./api";
import type { Showcase } from "./api";
import { GatheredTitles } from "./gathered";
import type { Gathering } from "./gathered";
import { LeadingTitles } from "./leading";
import { MyRequests } from "./mine";
import { MoreTitles } from "./more";
import type { Longer } from "./more";
import { AskAnswers, AskField, useWordsLookedFor } from "./search";
import { ShowcaseRows } from "./showcase";
import { useRequests } from "./store";
import { useTabPage } from "../tab-page";

export function RequestsPage({ view }: { view: "ask" | "mine" | Longer | Gathering }) {
  const { t } = useSettings();
  const { access } = useRequests();
  useTabPage(t("requests.title"));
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
  return (
    <>
      <PageBackdrop />
      {view === "ask" ? (
        <Discovering />
      ) : (
        <main className="page requests-page">
          <Head open={view === "mine" ? "mine" : "ask"} />
          {view === "mine" ? (
            <MyRequests />
          ) : view === "studio" || view === "saga" ? (
            <GatheredTitles by={view} />
          ) : (
            <MoreTitles of={view} />
          )}
        </main>
      )}
    </>
  );
}

/** The name of the page and its tabs, in the band at the top. */
function Head({ open }: { open: "ask" | "mine" }) {
  const { t } = useSettings();
  const goTo = useGoTo();
  /* The same list from one drawing to the next: the bar of tabs measures
     itself again whenever it is handed another. */
  const tabs = useMemo(
    () =>
      [
        ["ask", t("requests.tab_ask")],
        ["mine", t("requests.tab_mine")],
      ] as const,
    [t],
  );
  return (
    <div className="browse-head" ref={clearOfTheBar}>
      <div className="section-head">
        <h1>{t("requests.title")}</h1>
      </div>
      {/* The same tabs as a library of music's, in the band at the top on a
          phone. A longer list of titles is part of what there is to ask for. */}
      <div className="browse-bar">
        <TabsBar
          tabs={tabs}
          open={open}
          onOpen={(tab) => goTo(tab === "mine" ? "/requests/mine" : "/requests")}
          label={t("requests.title")}
        />
      </div>
    </div>
  );
}

/** How long the page composed for an account stands. Composed again each time
 *  it is walked back to, its banner lost the title just asked for from its own
 *  page, and the others moved up under the hand. */
const STANDS_FOR_MS = 10 * 60_000;

let composed: { name: string; at: number } | null = null;

/** The page composed for this account, or the one of a moment ago. */
function useShowcase() {
  const { language } = useSettings();
  const name = `requests:showcase:${language}`;
  return useAsked(
    async (signal) => {
      const held = composed?.name === name && Date.now() - composed.at < STANDS_FOR_MS ? recall<Showcase>(name) : undefined;
      if (held) {
        return held.value;
      }
      const fresh = await requestsApi.showcase(language, signal);
      composed = { name, at: Date.now() };
      return fresh;
    },
    [language],
    name,
  );
}

/** What there is to ask for: chosen for this account, or found under what it
 *  types. The banner runs up behind the bar at the top, and the name of the
 *  page and the field stand over it. */
function Discovering() {
  const { t } = useSettings();
  const { asideOf } = useRequests();
  const words = useWordsLookedFor();
  const showcase = useShowcase();
  const page = showcase.answer;
  const leading = useMemo(
    () => page?.banner.filter(({ found }) => asideOf(found.catalogue, found.tmdb_id) !== true) ?? [],
    [page, asideOf],
  );

  let shown: ReactNode;
  if (words) {
    shown = <AskAnswers words={words} />;
  } else if (page) {
    shown = <ShowcaseRows showcase={page} />;
  } else if (showcase.failure) {
    shown = <p className="notice">{t(refusalAbout(showcase.failure, "requests"))}</p>;
  } else {
    shown = <Awaited />;
  }
  const wide = !words && (leading.length > 0 || (!page && !showcase.failure));
  return (
    <main className={`requests-page requests-discovering${wide ? " requests-wide" : ""}`} aria-busy={!page && !words}>
      {wide && (page ? <LeadingTitles titles={leading} /> : <div className="skeleton hero-offered-awaited" />)}
      <div className="requests-over">
        <Head open="ask" />
        <AskField />
      </div>
      <div className="requests-rows">{shown}</div>
    </main>
  );
}

/** The shape of what is coming, so nothing jumps when it does. */
function Awaited() {
  return [0, 1].map((row) => (
    <section className="section" key={row}>
      <div className="skeleton skeleton-heading" />
      <div className="row-view">
        <div className="row-track">
          {[0, 1, 2, 3, 4, 5, 6, 7].map((card) => (
            <div className="skeleton skeleton-card" key={card} />
          ))}
        </div>
      </div>
    </section>
  ));
}
