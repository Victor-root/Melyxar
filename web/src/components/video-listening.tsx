/*
 * One video subtitled by listening to it, in the window of its subtitles:
 * where it stands, the button that starts it at once, and how far it has got.
 *
 * It is a job of the server's, which the pass over the library stands aside
 * for. The end of it is asked of the server rather than read off the list of
 * jobs: that list only says that everything is over, and a pass can go on for
 * days after this video is done.
 */

import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { refusalOf, useAsked, useTold } from "../asking";
import { refusalKey } from "../i18n";
import { VoiceIcon } from "../icons";
import { lookWhileSeen } from "../polling";
import { outOfAHundred } from "../readable";
import { useRunning } from "../running";
import { useSettings } from "../settings";

/** How often it is asked whether this video is done. */
const LOOKED_AT_EVERY_MS = 2000;

export function VideoListening({
  sourceId,
  read,
  only,
  onWritten,
}: {
  sourceId: string;
  /** Counted up when the subtitles of the copy changed. */
  read: number;
  /** Whether this is the only way this video can get subtitles, which is when
      a server that cannot listen yet is worth saying so. */
  only: boolean;
  /** Told once this video is done or left, whatever was written. */
  onWritten: () => void;
}) {
  const { t } = useSettings();
  const { jobs, watch } = useRunning();
  const asked = useAsked((signal) => api.videoListening(sourceId, signal), [sourceId, read]);
  const [cutShort, setCutShort] = useState(false);
  const told = useTold(async (doing: () => Promise<unknown>) => {
    setCutShort(false);
    await doing();
    watch();
    asked.look();
  });

  const standing = asked.answer?.standing;
  const underWay = asked.answer?.under_way === true;
  const { look } = asked;
  useEffect(() => (underWay ? lookWhileSeen(look, LOOKED_AT_EVERY_MS) : undefined), [underWay, look]);

  const wasUnderWay = useRef(false);
  useEffect(() => {
    if (wasUnderWay.current && !underWay) {
      setCutShort(standing === "to_listen" || standing === "to_translate");
      onWritten();
    }
    wasUnderWay.current = underWay;
  }, [underWay, standing, onWritten]);

  if (!standing || standing === "no_sound" || (standing === "not_set_up" && !only)) {
    return null;
  }

  const job = jobs.find((one) => one.kind === "subtitle_one_video" && one.target === sourceId);
  const toDo = standing === "to_listen" || standing === "to_translate";
  return (
    <section className="subtitles-listening" aria-label={t("video_listening.title")}>
      <VoiceIcon size={24} />
      <div className="subtitles-listening-words">
        <h3 className="subtitles-listening-title">{t("video_listening.title")}</h3>
        <p className="subtitles-listening-why" aria-live="polite">
          {underWay
            ? t(job?.step ? `jobs.step.${job.step}` : "video_listening.starting")
            : t(`video_listening.${standing}`)}
        </p>
        {underWay && (
          <span className="meter">
            {job?.ratio != null ? (
              <span className="meter-fill" style={{ width: `${outOfAHundred(job.ratio)}%` }} />
            ) : (
              <span className="meter-fill meter-fill-working" />
            )}
          </span>
        )}
        {cutShort && !underWay && (
          <p className="panel-notice panel-notice-trouble">{t("video_listening.cut_short")}</p>
        )}
        {told.failure && <p className="notice">{t(refusalKey(refusalOf(told.failure)))}</p>}
      </div>
      {underWay
        ? job && (
            <button
              type="button"
              className="button button-small"
              disabled={told.busy}
              onClick={() => told.tell(() => api.cancelJob(job.id))}
            >
              {t("video_listening.stop")}
            </button>
          )
        : toDo && (
            <button
              type="button"
              className="button button-small button-accent"
              disabled={told.busy}
              onClick={() => told.tell(() => api.listenToVideo(sourceId))}
            >
              {t(standing === "to_listen" ? "video_listening.listen" : "video_listening.translate")}
            </button>
          )}
    </section>
  );
}
