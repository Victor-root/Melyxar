/*
 * Where a title is out, in the few words that fit under its name: the service
 * that shows it, how else it can be had, or how far it is from being out.
 */

import type { Release } from "./api";

export interface ReleaseWords {
  words: string;
  /** What the words are drawn as: out, or which way it is not yet. */
  stage: NonNullable<Release["stage"]>;
}

/** Nothing when nobody can tell: a line saying so under half the titles would
 *  tell less than none. */
export function releaseWords(
  release: Release | null | undefined,
  t: (key: string) => string,
): ReleaseWords | null {
  if (!release?.stage) {
    return null;
  }
  if (release.stage !== "out") {
    return { words: t(`requests.release.${release.stage}`), stage: release.stage };
  }
  const words =
    release.streaming[0] ??
    (release.on_demand.length > 0
      ? t("requests.release.on_demand")
      : t(release.on_disc ? "requests.release.on_disc" : "requests.release.out"));
  return { words, stage: "out" };
}
