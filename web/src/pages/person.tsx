/*
 * The page of one person.
 *
 * Their face, when they were born and where, their life in a few lines, and
 * then what of theirs this server holds, films and series in a row each, the
 * same rows as everywhere else. The top is one screen, the way the page of a
 * work is: the life gives way when the screen is short, and says so.
 */

import { useParams } from "react-router-dom";
import { api } from "../api";
import { useAsked } from "../asking";
import { AboutSomebody } from "../components/about-somebody";
import { Card } from "../components/card";
import { InOrder } from "../components/in-order";
import { Row, RowHead } from "../components/row";
import { FilmIcon, SeriesIcon } from "../icons";
import { useSettings } from "../settings";
import { PageBackdrop } from "../components/backdrop";
import { useTabPage } from "../tab-page";

export function PersonPage() {
  const { id } = useParams();
  const { t } = useSettings();
  const asked = useAsked(
    (signal) => (id ? api.person(id, signal) : Promise.resolve(null)),
    [id],
    id ? `person:${id}` : undefined,
  );
  const person = asked.waiting ? null : asked.answer;
  useTabPage(person?.name);

  if (asked.failure) {
    return (
      <main className="page">
        <p className="notice">
          {t(asked.failure.code === "not_found" ? "error.not_found" : "error.unreachable")}
        </p>
      </main>
    );
  }
  /* The first opening waits on the provider, once: the shape of the page
     stands in the meantime rather than an empty screen. */
  if (!person) {
    return <main className="page" aria-busy="true" />;
  }

  const films = person.works.filter((card) => card.kind === "movie");
  const series = person.works.filter((card) => card.kind !== "movie");

  return (
    <>
      <PageBackdrop />
      <main className="work person">
        <AboutSomebody id={person.id} person={person} />

        {films.length > 0 && (
          <section className="section">
            <RowHead mark={<FilmIcon size={24} />} title={t("person.films")} />
            <InOrder cards={films}>
              <Row>
                {films.map((card) => (
                  <Card key={card.id} card={card} />
                ))}
              </Row>
            </InOrder>
          </section>
        )}

        {series.length > 0 && (
          <section className="section">
            <RowHead mark={<SeriesIcon size={24} />} title={t("person.series")} />
            <InOrder cards={series}>
              <Row>
                {series.map((card) => (
                  <Card key={card.id} card={card} />
                ))}
              </Row>
            </InOrder>
          </section>
        )}
      </main>
    </>
  );
}
