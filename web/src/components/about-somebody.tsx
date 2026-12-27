/*
 * Who somebody is: the top of a page about them, which fits the screen. Their
 * face, when they were born and where, and their life in a few lines, which
 * gives way when the screen is short, and says so.
 */

import type { Person } from "../api";
import { useFittedText } from "../fitting";
import { lifeOf } from "../readable";
import { useSettings } from "../settings";
import { useShownPicture } from "./picture";

export function AboutSomebody({ id, person }: { id: string; person: Omit<Person, "id" | "works"> }) {
  const { t, language } = useSettings();
  const { picture: photo, itDidNotLoad } = useShownPicture(person.photo);
  const fitted = useFittedText([id, person.biography]);

  const { born, died } = lifeOf(person, language, t, new Date());

  return (
    <section className="work-top">
      <div className="work-poster">
        {photo ? (
          <img
            src={photo.src}
            srcSet={photo.srcSet}
            sizes="(max-width: 800px) 40vw, 300px"
            alt=""
            onError={itDidNotLoad}
          />
        ) : (
          <div className="work-poster-empty" aria-hidden="true">
            {person.name.slice(0, 1)}
          </div>
        )}
      </div>

      <div
        className={`work-body${fitted.fit.wide ? " work-body-wide" : ""}`}
        ref={fitted.column}
      >
        <div className="work-room" ref={fitted.ruler} aria-hidden="true" />
        <h1 className="work-title">{person.name}</h1>

        {(born || died || person.birthplace) && (
          <dl className="work-credits">
            {born && (
              <div className="work-credit">
                <dt>{t("person.born")}</dt>
                <dd>{born}</dd>
              </div>
            )}
            {died && (
              <div className="work-credit">
                <dt>{t("person.died")}</dt>
                <dd>{died}</dd>
              </div>
            )}
            {person.birthplace && (
              <div className="work-credit">
                <dt>{t("person.birthplace")}</dt>
                <dd>{person.birthplace}</dd>
              </div>
            )}
          </dl>
        )}

        {person.biography ? (
          <div className="work-synopsis">
            <p
              ref={fitted.text}
              className="work-overview"
              style={fitted.style}
              data-cut={fitted.cut ? "" : undefined}
            >
              {person.biography}
            </p>
            {fitted.fit.lines !== null && (
              <button className="link-button" onClick={fitted.toggle}>
                {t(fitted.open ? "work.less" : "work.more")}
              </button>
            )}
          </div>
        ) : (
          <p className="work-overview work-overview-empty">{t("person.no_biography")}</p>
        )}
      </div>
    </section>
  );
}
