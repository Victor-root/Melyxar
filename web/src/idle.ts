/*
 * Work that can wait for the browser to have nothing better to do.
 */

/** How long it is given instead where the browser offers no idle moments,
 *  which Safari does not. */
const WITHOUT_IDLE_MOMENTS_MS = 1000;

/** Does `work` at the next idle moment, and at the latest after `latest`
 *  milliseconds, unless the returned function is called first. */
export function whenIdle(work: () => void, latest: number): () => void {
  if (typeof window.requestIdleCallback === "function") {
    const asked = window.requestIdleCallback(work, { timeout: latest });
    return () => window.cancelIdleCallback(asked);
  }
  const asked = window.setTimeout(work, Math.min(latest, WITHOUT_IDLE_MOMENTS_MS));
  return () => window.clearTimeout(asked);
}
