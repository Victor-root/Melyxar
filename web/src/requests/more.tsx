/*
 * The longer lists behind the rows of the page of requests: what is popular
 * in a catalogue, what everybody looks at this week, what cinemas show and
 * what goes with one title.
 */

import { useParams, useSearchParams } from "react-router-dom";
import { useSettings } from "../settings";
import { requestsApi } from "./api";
import type { Found } from "./api";
import { TitlesByPage } from "./by-page";

export type Longer = "more" | "week" | "cinemas" | "alike";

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
  if (of === "week" || of === "cinemas") {
    list = {
      key: of,
      name: t(of === "week" ? "requests.week_all" : "requests.in_cinemas"),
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
      read: (page, signal) => requestsApi.alike(catalogue, id, page, language, signal),
    };
  }
  const { key, ...told } = list;
  return <TitlesByPage key={`${key}:${language}`} {...told} />;
}
