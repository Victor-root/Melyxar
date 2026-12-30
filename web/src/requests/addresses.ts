/*
 * Where the longer lists behind the rows of the page of requests are.
 */

import type { Catalogue } from "./api";

/** The most popular titles of a catalogue. */
export function moreAddress(catalogue: Catalogue): string {
  return `/requests/more/${catalogue}`;
}

/** What goes with a title. The name goes along: the provider answers the
 *  titles without it. */
export function alikeAddress(catalogue: Catalogue, tmdbId: string, title: string): string {
  return `/requests/alike/${catalogue}/${encodeURIComponent(tmdbId)}?${new URLSearchParams({ title })}`;
}
