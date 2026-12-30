/*
 * The longer lists behind the rows of the page of requests: what goes with all
 * an account likes or with one title, what everybody looks at this week, what
 * cinemas show and what is popular in a catalogue.
 */

import { useParams, useSearchParams } from "react-router-dom";
import { useSettings } from "../settings";
import { requestsApi } from "./api";
import type { Found } from "./api";
import { TitlesByPage } from "./by-page";

export type Longer = "more" | "recommended" | "week" | "cinemas" | "alike";

/** The lists that are the same whoever opens them from wherever. */
const NAMED = {
  recommended: "requests.because.taste",
  week: "requests.week_all",
  cinemas: "requests.in_cinemas",
} as const;

interface List {
  key: string;
  name: string;
  /** What it gathers, beside its name; nothing when the name says it. */
  kind?: string;
  read: (page: number, signal: AbortSignal) => Promise<Found[]>;
}

export function MoreTitles({ of }: { of: Longer }) {
  const { t, language } = useSettings();
  const { catalogue, id = "" } = useParams();
  const [parameters] = useSearchParams();

  let list: List;
  if (of !== "more" && of !== "alike") {
    list = {
      key: of,
      name: t(NAMED[of]),
      read: (page, signal) => requestsApi[of](page, language, signal),
    };
  } else if (catalogue !== "films" && catalogue !== "series") {
    return <p className="notice">{t("error.not_found")}</p>;
  } else if (of === "more") {
    list = {
      key: catalogue,
      name: t("requests.suggested_popular"),
      kind: t(`requests.catalogue.${catalogue}`),
      read: (page, signal) => requestsApi.popular(catalogue, page, language, signal),
    };
  } else {
    list = {
      key: `${catalogue}:${id}`,
      name: t("requests.alike_to", { title: parameters.get("title") ?? "" }),
      read: (page, signal) => requestsApi.alike(catalogue, id, { page, here: false, language }, signal),
    };
  }
  const { key, ...told } = list;
  return <TitlesByPage key={`${key}:${language}`} {...told} />;
}
