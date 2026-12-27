/*
 * The page of one studio: its name, and what of its making this server holds.
 */

import { useParams } from "react-router-dom";
import { api } from "../api";
import { useAsked } from "../asking";
import { PageBackdrop } from "../components/backdrop";
import { Card } from "../components/card";
import { Grid } from "../components/grid";
import { InOrder } from "../components/in-order";
import { useMarks } from "../marks";
import { howMany } from "../readable";
import { useSettings } from "../settings";
import { useTabPage } from "../tab-page";

export function StudioPage() {
  const { id } = useParams();
  const { t } = useSettings();
  const { goneOf } = useMarks();
  const asked = useAsked(
    (signal) => (id ? api.studio(id, signal) : Promise.resolve(null)),
    [id],
    id ? `studio:${id}` : undefined,
  );
  const studio = asked.waiting ? null : asked.answer;
  useTabPage(studio?.name);

  if (asked.failure) {
    return (
      <main className="page">
        <p className="notice">
          {t(asked.failure.code === "not_found" ? "error.not_found" : "error.unreachable")}
        </p>
      </main>
    );
  }
  if (!studio) {
    return <main className="page" aria-busy="true" />;
  }

  const works = studio.works.filter((card) => !goneOf(card.id));
  return (
    <>
      <PageBackdrop />
      <main className="page">
        <div className="section-head list-head">
          <h1>{studio.name}</h1>
          <span className="list-count">{howMany(works.length, "lists.count", t)}</span>
        </div>
        <InOrder cards={works}>
          <Grid>
            {works.map((card) => (
              <Card key={card.id} card={card} />
            ))}
          </Grid>
        </InOrder>
      </main>
    </>
  );
}
