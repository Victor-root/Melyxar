/*
 * The button that plays the trailer of a title over the page, or leads to it
 * on a site that offers no player.
 */

import { useState } from "react";
import { TrailerDialog } from "../components/trailer";
import { TrailerIcon } from "../icons";
import { useSettings } from "../settings";
import { hostedOf } from "../trailers";
import type { Hosted } from "../trailers";

export function TrailerButton({ trailers, title }: { trailers: string[]; title: string }) {
  const { t } = useSettings();
  const [playing, setPlaying] = useState<Hosted | null>(null);
  const hosted = trailers.map(hostedOf).find((one) => one !== null) ?? null;
  if (hosted) {
    return (
      <>
        <button type="button" className="button button-large" onClick={() => setPlaying(hosted)}>
          <TrailerIcon size={22} />
          {t("work.trailer")}
        </button>
        {playing && <TrailerDialog trailer={playing} title={title} onClose={() => setPlaying(null)} />}
      </>
    );
  }
  return trailers.length > 0 ? (
    <a className="button button-large" href={trailers[0]} target="_blank" rel="noreferrer noopener">
      <TrailerIcon size={22} />
      {t("work.trailer")}
    </a>
  ) : null;
}
