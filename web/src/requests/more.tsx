/*
 * Many more titles of one shelf of suggestions: the most popular of a
 * catalogue, in a genre when one is named. Reached from "see more" under a
 * shelf.
 */

import { useParams, useSearchParams } from "react-router-dom";
import { useSettings } from "../settings";
import { requestsApi } from "./api";
import { TitlesByPage } from "./by-page";

export function MoreTitles() {
  const { t, language } = useSettings();
  const { catalogue } = useParams();
  const [parameters] = useSearchParams();
  if (catalogue !== "films" && catalogue !== "series") {
    return <p className="notice">{t("error.not_found")}</p>;
  }
  const genre = parameters.get("genre");
  const name = parameters.get("name");
  return (
    <TitlesByPage
      key={`${catalogue}:${genre ?? ""}:${language}`}
      name={name ? t("requests.suggested_genre", { genre: name }) : t("requests.suggested_popular")}
      kind={t(`requests.catalogue.${catalogue}`)}
      read={(page, signal) => requestsApi.popular(catalogue, genre, page, language, signal)}
    />
  );
}
