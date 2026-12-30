/*
 * A saga or a series this account is in the middle of, with what comes next of
 * it that the server does not hold: what was watched, ticked, then what is
 * missing, lit, and the button that asks for it.
 */

import { TickIcon } from "../icons";
import { numberOfOne } from "../readable";
import { useSettings } from "../settings";
import type { Unfinished as One, Step } from "./api";
import { titleAddress } from "./card";
import { QuietLink } from "../navigating";
import { useQuickAsk } from "./quick";
import { ReleaseLine } from "./releases";
import { StandingBar } from "./standing-bar";

function StepShown({ step }: { step: Step }) {
  const { t } = useSettings();
  return (
    <li className={`step${step.missing ? " step-missing" : ""}${step.seen ? " step-seen" : ""}`}>
      <span className="step-poster">
        {step.poster && <img src={step.poster} alt="" loading="lazy" decoding="async" />}
        {step.seen && (
          <span className="step-tick" title={t("card.watched")}>
            <TickIcon size={14} />
          </span>
        )}
      </span>
      <span className="step-name">{step.title ?? numberOfOne("season", step.season, t)}</span>
    </li>
  );
}

export function Unfinished({ one }: { one: One }) {
  const { t } = useSettings();
  const { missing, missing_season: season } = one;
  const { ask } = useQuickAsk(missing);
  return (
    <article className="unfinished">
      <ol className="steps">
        {one.steps.map((step) => (
          <StepShown key={step.title ?? step.season} step={step} />
        ))}
      </ol>
      <div className="unfinished-words">
        <h3>
          <QuietLink to={titleAddress(missing.catalogue, missing.tmdb_id)}>{one.name}</QuietLink>
        </h3>
        <p>
          {season === null
            ? t("requests.unfinished.film", { title: missing.title })
            : t("requests.unfinished.season", { season })}
        </p>
        {/* Of a series, where the whole of it is out says nothing of this
            season. */}
        {season === null && <ReleaseLine catalogue={missing.catalogue} tmdbId={missing.tmdb_id} />}
        <StandingBar
          found={season === null ? missing : { ...missing, held: null }}
          onAsk={() => ask(season === null ? [] : [season])}
          words={season === null ? undefined : t("requests.ask_season", { season })}
        />
      </div>
    </article>
  );
}
