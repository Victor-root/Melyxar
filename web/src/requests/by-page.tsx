/*
 * Titles read a page at a time as far as the provider goes, the next one read
 * as the end of the list comes near: more of a row of the page of requests,
 * what a studio made, the films of a saga.
 */

import { useCallback, useEffect, useRef, useState } from "react";
import { useReachEnd } from "../components/reach-end";
import { Answer } from "./answer";
import type { Found } from "./api";
import { AskDialog } from "./ask";

/** Given another `read`, it is another list and has to be drawn anew: `key`
 *  is what tells one from the next. */
export function TitlesByPage({
  name,
  kind,
  read,
}: {
  name: string;
  /** What the list gathers, in a word beside its name. */
  kind?: string;
  read: (page: number, signal: AbortSignal) => Promise<Found[]>;
}) {
  const [titles, setTitles] = useState<Found[]>([]);
  const [page, setPage] = useState(1);
  const [ended, setEnded] = useState(false);
  const [waiting, setWaiting] = useState(true);
  const [asking, setAsking] = useState<Found | null>(null);
  const end = useRef<HTMLDivElement>(null);
  const readNext = useCallback(() => setPage((was) => was + 1), []);
  const reading = useRef(read);

  // The next page is read as the end comes near, one at a time, and the end
  // is watched again once a page is in, in case the list is still short.
  useReachEnd(end, waiting || ended ? null : readNext, 800);

  useEffect(() => {
    const stop = new AbortController();
    setWaiting(true);
    reading
      .current(page, stop.signal)
      .then((more) => {
        setTitles((held) => {
          const known = new Set(held.map(nameOf));
          return [...held, ...more.filter((one) => !known.has(nameOf(one)))];
        });
        setEnded(more.length === 0);
        setWaiting(false);
      })
      .catch(() => {
        if (!stop.signal.aborted) {
          setEnded(true);
          setWaiting(false);
        }
      });
    return () => stop.abort();
  }, [page]);

  return (
    <>
      <div className="section-head request-more-head">
        <h2>{name}</h2>
        {kind && <span className="request-kind">{kind}</span>}
      </div>
      <div className="request-grid">
        {titles.map((one) => (
          <Answer key={nameOf(one)} found={one} onAsk={() => setAsking(one)} />
        ))}
      </div>
      <div ref={end} />
      {asking && <AskDialog found={asking} onClose={() => setAsking(null)} />}
    </>
  );
}

/** A film and a series may carry the same number. */
function nameOf(found: Found): string {
  return `${found.catalogue}:${found.tmdb_id}`;
}
