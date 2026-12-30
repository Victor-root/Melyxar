/*
 * What is done with a title in one press, wherever it is offered: asking for
 * it, and putting it aside. Each says it was done with the way to take it
 * back, since neither asks first.
 */

import { useCallback, useState } from "react";
import { refusalAbout } from "../asking";
import { useToast } from "../notifications/toasts";
import { useSettings } from "../settings";
import type { Found } from "./api";
import { useRelease } from "./releases";
import { useRequests } from "./store";

/** What is worth knowing of a title asked for before it is out here. */
export function useWarning(found: Found): string | null {
  const { t } = useSettings();
  const stage = useRelease(found.catalogue, found.tmdb_id)?.stage;
  return stage && stage !== "out" ? t(`requests.release.${stage}_note`) : null;
}

/** Asks for a film, or for seasons of a series, at once. */
export function useQuickAsk(found: Found): { ask: (seasons?: number[]) => void; busy: boolean } {
  const { t, language } = useSettings();
  const toast = useToast();
  const { ask: send, withdraw } = useRequests();
  const warning = useWarning(found);
  const [busy, setBusy] = useState(false);

  const ask = useCallback(
    async (seasons: number[] = []) => {
      setBusy(true);
      const trouble = (title: string) => (error: unknown) =>
        toast({ state: "trouble", title: t(title), detail: t(refusalAbout(error, "requests")) });
      try {
        const made = await send({
          catalogue: found.catalogue,
          tmdb_id: found.tmdb_id,
          seasons,
          note: "",
          language,
        });
        toast({
          state: "ok",
          title: t("requests.sent"),
          detail: [found.title, warning].filter(Boolean).join(" · "),
          action: {
            words: t("requests.undo"),
            run: () => void withdraw(made.id).catch(trouble("requests.not_withdrawn")),
          },
        });
      } catch (error) {
        trouble("requests.not_sent")(error);
      } finally {
        setBusy(false);
      }
    },
    [found, language, send, t, toast, warning, withdraw],
  );
  return { ask: (seasons) => void ask(seasons), busy };
}

/** Puts a title aside, or takes it back. */
export function usePutAside(): (found: Found, aside: boolean) => void {
  const { t } = useSettings();
  const toast = useToast();
  const { putAside } = useRequests();
  return useCallback(
    (found: Found, aside: boolean) => {
      const change = (to: boolean) =>
        putAside(found.catalogue, found.tmdb_id, to).catch((error: unknown) =>
          toast({ state: "trouble", title: t("requests.failed"), detail: t(refusalAbout(error, "requests")) }),
        );
      void change(aside);
      if (aside) {
        toast({
          state: "ok",
          title: t("requests.put_aside"),
          detail: found.title,
          action: { words: t("requests.undo"), run: () => void change(false) },
        });
      }
    },
    [putAside, t, toast],
  );
}
