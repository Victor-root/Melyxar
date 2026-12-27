/*
 * Subtitles nobody typed: the models that listen to personal videos and write
 * down what is said, and those that put it into another language. Which are in
 * use, which are on the disk, and the buttons that fetch and forget them.
 */

import { useEffect } from "react";
import { api } from "../../api";
import type { SpeechEffort, SpeechModel, SpeechStatus } from "../../api";
import { refusalAbout, useAsked, useTold } from "../../asking";
import { Panel, Picker, Setting } from "../../components/panel";
import { DeleteIcon, LanguagesIcon, SubtitlesIcon } from "../../icons";
import { languageName, METADATA_LANGUAGES } from "../../languages";
import { lookWhileSeen } from "../../polling";
import { amountOfData } from "../../readable";
import { useSettings } from "../../settings";

/** Every effort listening may take, as it is kept. */
const EFFORTS: SpeechEffort[] = ["quiet", "balanced", "maximum"];

/** How often a download is looked at again while one is under way. */
const WHILE_DOWNLOADING_MS = 3_000;

type Tell = (act: () => Promise<unknown>) => Promise<void>;

export function SpeechPanels() {
  const { t } = useSettings();
  const asked = useAsked((signal) => api.speech(signal), []);
  const shown = asked.answer;
  const downloading = [...(shown?.models ?? []), ...(shown?.translation.models ?? [])].some(
    (model) => model.downloading,
  );

  useEffect(() => {
    if (!downloading) return;
    return lookWhileSeen(asked.look, WHILE_DOWNLOADING_MS);
  }, [downloading, asked.look]);

  const told = useTold(async (act: () => Promise<unknown>) => {
    await act();
    asked.look();
  });

  return (
    <>
      <Panel
        icon={SubtitlesIcon}
        title={t("admin.speech")}
        lead={t("admin.speech_lead")}
      >
        {shown && !shown.tool_found && (
          <p className="panel-notice panel-notice-trouble">
            {t("admin.speech_no_tool")}
          </p>
        )}
        {shown && shown.tool_found && (
          <>
            {shown.models.map((model) => (
              <ModelLine
                key={model.id}
                model={model}
                name="admin.speech_model"
                inUse={shown.chosen === model.id}
                busy={told.busy}
                tell={told.tell}
                use={api.chooseSpeechModel}
                download={api.downloadSpeechModel}
                forget={api.forgetSpeechModel}
              />
            ))}
            <Setting
              label={t("admin.speech_effort")}
              why={t("admin.speech_effort_why")}
            >
              <Picker
                label={t("admin.speech_effort")}
                value={shown.effort}
                options={EFFORTS.map(
                  (effort) => [effort, t(`admin.speech_effort.${effort}`)] as const,
                )}
                disabled={told.busy}
                onPick={(effort) => told.tell(() => api.setSpeechEffort(effort))}
              />
            </Setting>
            {shown.chosen === null && (
              <p className="panel-notice">{t("admin.speech_none_chosen_note")}</p>
            )}
          </>
        )}
        {told.failure && (
          <p className="panel-notice panel-notice-trouble">
            {t(refusalAbout(told.failure, "speech"))}
          </p>
        )}
      </Panel>
      {shown && <TranslationPanel shown={shown} busy={told.busy} tell={told.tell} />}
    </>
  );
}

/** What puts the subtitles written by listening into another language. A
    language and a model are what switch it on, so what is missing of the two
    is said. */
function TranslationPanel({ shown, busy, tell }: { shown: SpeechStatus; busy: boolean; tell: Tell }) {
  const { t, language } = useSettings();
  const translation = shown.translation;
  const languages = METADATA_LANGUAGES.map((code) => [code, languageName(code, language)] as const).sort(
    ([, one], [, other]) => one.localeCompare(other, language),
  );
  return (
    <Panel
      icon={LanguagesIcon}
      title={t("admin.translation")}
      lead={t("admin.translation_lead")}
    >
      {translation.tool_found ? (
        <>
          <Setting
            label={t("admin.translation_language")}
            why={t("admin.translation_language_why")}
          >
            <Picker
              label={t("admin.translation_language")}
              value={translation.language ?? ""}
              options={[["", t("admin.translation_none")] as const, ...languages]}
              disabled={busy}
              onPick={(code) => tell(() => api.setTranslationLanguage(code || null))}
            />
          </Setting>
          {translation.models.map((model) => (
            <ModelLine
              key={model.id}
              model={model}
              name="admin.translation_model"
              inUse={translation.chosen === model.id}
              busy={busy}
              tell={tell}
              use={api.chooseTranslationModel}
              download={api.downloadTranslationModel}
              forget={api.forgetTranslationModel}
            />
          ))}
          {translation.language !== null && translation.chosen === null && (
            <p className="panel-notice">{t("admin.translation_no_model")}</p>
          )}
          {translation.language === null && translation.chosen !== null && (
            <p className="panel-notice">{t("admin.translation_no_language")}</p>
          )}
        </>
      ) : (
        <p className="panel-notice panel-notice-trouble">
          {t("admin.translation_no_tool")}
        </p>
      )}
    </Panel>
  );
}

/** One model on its line: what it is worth, what it is at, and what can be
    done with it. */
function ModelLine({
  model,
  name,
  inUse,
  busy,
  tell,
  use,
  download,
  forget,
}: {
  model: SpeechModel;
  /** What the words naming the models of this kind begin with. */
  name: string;
  inUse: boolean;
  busy: boolean;
  tell: Tell;
  use: (id: string | null) => Promise<unknown>;
  download: (id: string) => Promise<unknown>;
  forget: (id: string) => Promise<unknown>;
}) {
  const { t, language } = useSettings();
  const state = inUse
    ? "admin.speech_in_use"
    : model.downloading
      ? "admin.speech_downloading"
      : model.downloaded
        ? "admin.speech_ready"
        : "admin.speech_absent";
  return (
    <Setting
      label={`${t(`${name}.${model.id}`)} (${amountOfData(model.bytes, language)})`}
      why={t(`${name}.${model.id}_why`)}
    >
      <span className="opensubtitles-actions">
        <span
          className={`state-pill ${inUse ? "state-ok" : model.downloaded ? "" : "state-attention"}`}
        >
          <span className="state-dot" aria-hidden="true" />
          {t(state)}
        </span>
        {model.downloaded && !inUse && (
          <button
            type="button"
            className="button button-small button-accent"
            disabled={busy}
            onClick={() => tell(() => use(model.id))}
          >
            {t("admin.speech_use")}
          </button>
        )}
        {inUse && (
          <button
            type="button"
            className="button button-small button-quiet"
            disabled={busy}
            onClick={() => tell(() => use(null))}
          >
            {t("admin.speech_stop")}
          </button>
        )}
        {!model.downloaded && !model.downloading && (
          <button
            type="button"
            className="button button-small button-accent"
            disabled={busy}
            onClick={() => tell(() => download(model.id))}
          >
            {t("admin.speech_download")}
          </button>
        )}
        {model.downloaded && (
          <button
            type="button"
            className="button button-small button-quiet"
            disabled={busy}
            onClick={() => tell(() => forget(model.id))}
          >
            <DeleteIcon size={15} />
            {t("admin.speech_forget")}
          </button>
        )}
      </span>
    </Setting>
  );
}
