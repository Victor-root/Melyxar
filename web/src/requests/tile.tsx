/*
 * One title offered, as a poster among others in a row: its name, where it is
 * out, and beside them the round button that asks for it at once.
 */

import { memo, useState } from "react";
import { Link } from "react-router-dom";
import { ROOM_IN_A_ROW } from "../components/card";
import { useReached } from "../components/reached";
import { AddIcon, EyeOffIcon, PlayIcon, TickIcon } from "../icons";
import { QuietLink } from "../navigating";
import { useSettings } from "../settings";
import type { Found } from "./api";
import { AskDialog } from "./ask";
import { titleAddress } from "./card";
import { usePutAside, useQuickAsk } from "./quick";
import { ReleaseLine } from "./releases";
import { standingOf } from "./standing";
import { useRequests } from "./store";

/** What the round button does goes by where the title stands: asks for it,
 *  leads to the request made, or opens it once it is here. A series is asked
 *  for by its seasons, which is a question of its own. */
function AskMark({ found }: { found: Found }) {
  const { t } = useSettings();
  const { mine } = useRequests();
  const { ask, busy } = useQuickAsk(found);
  const [choosing, setChoosing] = useState(false);
  const standing = standingOf(found, mine);
  if (standing.is === "here") {
    return (
      <Link className="ask-mark" to={`/work/${standing.workId}`} title={t("requests.open")} aria-label={t("requests.open")}>
        <PlayIcon size={15} />
      </Link>
    );
  }
  if (standing.is === "mine") {
    const said = t("requests.asked_by_you");
    return (
      <Link className="ask-mark ask-mark-done" to="/requests/mine" title={said} aria-label={said}>
        <TickIcon size={20} />
      </Link>
    );
  }
  return (
    <>
      <button
        type="button"
        className="ask-mark"
        disabled={busy}
        title={t("requests.ask")}
        aria-label={t("requests.ask_for", { title: found.title })}
        onClick={() => (found.catalogue === "films" ? ask() : setChoosing(true))}
      >
        <AddIcon size={20} />
      </button>
      {choosing && <AskDialog found={found} onClose={() => setChoosing(false)} />}
    </>
  );
}

export const Tile = memo(function Tile({
  found,
  mayPutAside = false,
  rank,
}: {
  found: Found;
  /** Whether it can be put aside from here, which a list that says what
      everybody looks at does not offer. */
  mayPutAside?: boolean;
  /** Its place in a list where that is the point. */
  rank?: number;
}) {
  const { t } = useSettings();
  const putAside = usePutAside();
  const [failed, setFailed] = useState(false);
  /* Made when a hand first comes to the tile, as on every card. */
  const { reached, enter, leave, reach } = useReached();
  const kind = t(`requests.catalogue.${found.catalogue}`);
  const here = found.held !== null;
  const tile = (
    <article
      className="card card-standing offered"
      data-card={rank === undefined ? found.tmdb_id : undefined}
      onPointerEnter={enter}
      onPointerLeave={leave}
      onFocus={reach}
    >
      <div className="card-picture">
        {found.poster && !failed ? (
          <img
            src={found.poster}
            sizes={ROOM_IN_A_ROW}
            alt=""
            loading="lazy"
            decoding="async"
            draggable={false}
            onError={() => setFailed(true)}
          />
        ) : (
          <span className="card-initial" aria-hidden="true">
            {found.title.slice(0, 1)}
          </span>
        )}
        <QuietLink className="card-open" to={titleAddress(found.catalogue, found.tmdb_id)} title={found.title} draggable={false}>
          <span className="visually-hidden">{found.title}</span>
        </QuietLink>
        {mayPutAside && reached && (
          <div className="card-hover">
            <button
              type="button"
              className="card-mark offered-aside"
              title={t("requests.not_wanted")}
              aria-label={t("requests.not_wanted_for", { title: found.title })}
              onClick={() => putAside(found, true)}
            >
              <EyeOffIcon size={17} />
            </button>
          </div>
        )}
      </div>
      <div className="offered-foot">
        <div className="offered-words">
          <span className="card-title">{found.title}</span>
          <span className="card-year">{found.year === null ? kind : `${kind} · ${found.year}`}</span>
        </div>
        <AskMark found={found} />
      </div>
      {here ? (
        <span className="release-line" data-stage="here">
          {t("requests.here")}
        </span>
      ) : (
        <ReleaseLine catalogue={found.catalogue} tmdbId={found.tmdb_id} />
      )}
    </article>
  );
  return rank === undefined ? (
    tile
  ) : (
    <div className="ranked" data-card={found.tmdb_id}>
      <span className="ranked-place" aria-hidden="true">
        {rank}
      </span>
      {tile}
    </div>
  );
});
