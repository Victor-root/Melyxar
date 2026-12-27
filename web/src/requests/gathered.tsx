/*
 * What a studio made, or the films of a saga, whether they are here or not:
 * reached from their name on the page of a title.
 */

import { useParams, useSearchParams } from "react-router-dom";
import { useSettings } from "../settings";
import { requestsApi } from "./api";
import { TitlesByPage } from "./by-page";

export type Gathering = "studio" | "saga";

/** Where all of it is. The name goes along: the provider answers the titles
 *  without it. */
export function gatheredAddress(by: Gathering, id: string, name: string): string {
  return `/requests/${by}/${encodeURIComponent(id)}?${new URLSearchParams({ name })}`;
}

export function GatheredTitles({ by }: { by: Gathering }) {
  const { t, language } = useSettings();
  const { id = "" } = useParams();
  const [parameters] = useSearchParams();
  return (
    <TitlesByPage
      key={`${by}:${id}:${language}`}
      name={parameters.get("name") ?? ""}
      kind={t(by === "saga" ? "work.saga" : "requests.studio")}
      read={(page, signal) => requestsApi.gathered(by, id, page, language, signal)}
    />
  );
}
