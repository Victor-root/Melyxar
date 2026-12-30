/*
 * What the server says about title requests, and what is asked of it:
 * whether this account may ask, looking a title up, its own requests, and
 * for the administrator the switch, who may ask and the decisions. Kept
 * apart from the rest of the interface's questions, as the rest of this
 * folder is.
 */

import { get, post, put, remove } from "../api";
import type { Named, Picture } from "../api";
import type { FacePicture } from "../faces";

export type Catalogue = "films" | "series";

export type RequestState = "pending" | "accepted" | "refused" | "added";

export type Decision = "accepted" | "refused" | "added";

export interface RequestAccess {
  enabled: boolean;
  may_ask: boolean;
}

/** One answer of a search, and where it stands. */
export interface Found {
  catalogue: Catalogue;
  tmdb_id: string;
  title: string;
  original_title: string | null;
  year: number | null;
  overview: string | null;
  poster: string | null;
  /** Here already: the work to open when this account may, and for a series
      the seasons it holds. */
  held: { work_id: string; seasons: number[] } | null;
  /** How many accounts asked for it and wait. */
  asked_by: number;
  /** This account's own request for it, while it waits. */
  mine: string | null;
}

/** Where a title is out, in the country that goes with the language read. */
export interface Release {
  /** Two letters. */
  country: string;
  /** Out there, out in another country only, in cinemas and out no other way,
      or not out at all yet. Nothing when nobody can tell. */
  stage: "out" | "abroad" | "cinemas" | "coming" | null;
  /** The services that show it, the most used first, and those that rent or
      sell it. */
  streaming: string[];
  on_demand: string[];
  on_disc: boolean;
}

/** Why a title is offered: a title this account watched or keeps among its
    favourites, all it likes at once, or nothing but what everybody likes. */
export interface Because {
  of: "watched" | "favourite" | "taste" | "popular";
  title: string | null;
  catalogue: Catalogue | null;
  tmdb_id: string | null;
  poster: Picture[];
}

/** One title put forward on its own. */
export interface PutForward {
  found: Found;
  tagline: string | null;
  backdrop: string | null;
  logo: string | null;
  runtime_minutes: number | null;
  rating: number | null;
  genres: string[];
  trailers: string[];
}

export interface OfferedRow {
  because: Because;
  catalogue: Catalogue;
  items: Found[];
}

/** One film of a saga, or one season of a series. */
export interface Step {
  title: string | null;
  season: number | null;
  poster: string | null;
  seen: boolean;
  missing: boolean;
}

/** A saga or a series in the middle of being watched, and what comes next of
    it that is not here. */
export interface Unfinished {
  name: string;
  /** The film missing, or the series a season is missing of. */
  missing: Found;
  missing_season: number | null;
  steps: Step[];
}

/** Somebody met in many of the titles watched. */
export interface FamiliarFace {
  id: string;
  name: string;
  photo: string | null;
  titles: number;
  last_title: string;
  items: Found[];
}

/** The page of requests, composed for this account. */
export interface Showcase {
  banner: (PutForward & { because: Because })[];
  rows: OfferedRow[];
  unfinished: Unfinished[];
  week: Found[];
  face: FamiliarFace | null;
  gem: (PutForward & { genre: string | null }) | null;
}

/** Somebody of a title met in titles watched. */
interface Met {
  name: string;
  titles: number;
  last_title: string;
  poster: Picture[];
}

/** Why a title should please this account. */
export type Reason =
  | ({ for: "director" } & Met)
  | ({ for: "actor" } & Met)
  | { for: "genres"; names: string[] };

/** One season of a series, as it may be asked for. */
export interface SeasonChoice {
  number: number;
  episodes: number;
  held: boolean;
}

/** One person of the cast, as the provider names them. */
export interface TitlePerson {
  id: string;
  name: string;
  character: string | null;
  photo: string | null;
}

/** A title as the provider describes it, whole, with where it stands here. */
export interface TitlePage {
  /** The same answer a search gives, which asking for it starts from. */
  found: Found;
  tagline: string | null;
  imdb_id: string | null;
  release_date: string | null;
  end_date: string | null;
  runtime_minutes: number | null;
  rating: number | null;
  age_rating: string | null;
  genres: string[];
  studios: Named[];
  collection: Named | null;
  big_poster: string | null;
  backdrop: string | null;
  /** Where each trailer can be watched, the official ones first. */
  trailers: string[];
  cast: TitlePerson[];
  crew: { id: string; name: string; role: string }[];
  seasons: SeasonChoice[];
  release: Release | null;
  reasons: Reason[];
  /** Whether this account asked not to be offered it. */
  put_aside: boolean;
}

/** Somebody as the provider describes them, and everything they made, newest
    first. */
export interface Somebody {
  name: string;
  biography: string | null;
  born_on: string | null;
  died_on: string | null;
  birthplace: string | null;
  photo: string | null;
  works: Found[];
}

/** One account's request, as kept. */
export interface TitleRequest {
  id: string;
  user_name: string;
  catalogue: Catalogue;
  tmdb_id: string;
  /** The same title as IMDb names it, when known. */
  imdb_id: string | null;
  title: string;
  year: number | null;
  poster: string | null;
  overview: string | null;
  /** None for a film or a whole series. */
  seasons: number[];
  note: string;
  state: RequestState;
  answer: string;
  work_id: string | null;
  created_at: string;
  decided_at: string | null;
}

export interface Asking {
  catalogue: Catalogue;
  tmdb_id: string;
  seasons: number[];
  note: string;
  language: string;
}

export interface Asker {
  id: string;
  name: string;
  /** Where its profile picture is, when it chose one. */
  avatar: string | null;
  face_picture: FacePicture;
  administrator: boolean;
  may_ask: boolean;
}

/** One title asked for, and every open request for it, oldest first. */
export interface Waiting {
  catalogue: Catalogue;
  tmdb_id: string;
  imdb_id: string | null;
  accepted: boolean;
  requests: TitleRequest[];
}

export interface RequestsAdministration {
  enabled: boolean;
  askers: Asker[];
  waiting: Waiting[];
}

export const requestsApi = {
  access: (language: string, signal?: AbortSignal) =>
    get<RequestAccess>(`/api/v1/requests/access?language=${language}`, signal),
  search: (query: string, language: string, signal?: AbortSignal) =>
    get<Found[]>(
      `/api/v1/requests/search?query=${encodeURIComponent(query)}&language=${language}`,
      signal,
    ),
  showcase: (language: string, signal?: AbortSignal) =>
    get<Showcase>(`/api/v1/requests/showcase?language=${language}`, signal),
  popular: (catalogue: Catalogue, page: number, language: string, signal?: AbortSignal) =>
    get<Found[]>(
      `/api/v1/requests/popular?catalogue=${catalogue}&page=${page}&language=${language}`,
      signal,
    ),
  cinemas: (page: number, language: string, signal?: AbortSignal) =>
    get<Found[]>(`/api/v1/requests/cinemas?page=${page}&language=${language}`, signal),
  week: (page: number, language: string, signal?: AbortSignal) =>
    get<Found[]>(`/api/v1/requests/week?page=${page}&language=${language}`, signal),
  recommended: (page: number, language: string, signal?: AbortSignal) =>
    get<Found[]>(`/api/v1/requests/recommended?page=${page}&language=${language}`, signal),
  /** What goes with a title, what is `here` told too or left out. */
  alike: (
    catalogue: Catalogue,
    tmdbId: string,
    asked: { page: number; here: boolean; language: string },
    signal?: AbortSignal,
  ) =>
    get<Found[]>(
      `/api/v1/requests/alike/${catalogue}/${encodeURIComponent(tmdbId)}?page=${asked.page}&here=${asked.here}&language=${asked.language}`,
      signal,
    ),
  /** Where some titles are out, each named by its catalogue and its number. */
  releases: (titles: string[], language: string) =>
    get<(Release & { catalogue: Catalogue; tmdb_id: string })[]>(
      `/api/v1/requests/releases?titles=${titles.map(encodeURIComponent).join(",")}&language=${language}`,
    ),
  /** Has a title offered no more, or offered again. */
  putAside: (catalogue: Catalogue, tmdbId: string, aside: boolean) => {
    const address = `/api/v1/requests/aside/${catalogue}/${encodeURIComponent(tmdbId)}`;
    return aside ? put<null>(address, {}) : remove<null>(address);
  },
  seasons: (tmdbId: string, language: string, signal?: AbortSignal) =>
    get<SeasonChoice[]>(
      `/api/v1/requests/series/${encodeURIComponent(tmdbId)}/seasons?language=${language}`,
      signal,
    ),
  title: (catalogue: Catalogue, tmdbId: string, language: string, signal?: AbortSignal) =>
    get<TitlePage>(
      `/api/v1/requests/title/${catalogue}/${encodeURIComponent(tmdbId)}?language=${language}`,
      signal,
    ),
  /** Everybody who came into an episode of a series, apart from its regulars. */
  guests: (tmdbId: string, language: string, signal?: AbortSignal) =>
    get<TitlePerson[]>(
      `/api/v1/requests/series/${encodeURIComponent(tmdbId)}/guests?language=${language}`,
      signal,
    ),
  person: (tmdbId: string, language: string, signal?: AbortSignal) =>
    get<Somebody>(`/api/v1/requests/person/${encodeURIComponent(tmdbId)}?language=${language}`, signal),
  /** What a studio or a saga gathers, a page at a time. */
  gathered: (by: "studio" | "saga", tmdbId: string, page: number, language: string, signal?: AbortSignal) =>
    get<Found[]>(
      `/api/v1/requests/${by}/${encodeURIComponent(tmdbId)}?page=${page}&language=${language}`,
      signal,
    ),
  mine: (signal?: AbortSignal) => get<TitleRequest[]>("/api/v1/requests", signal),
  ask: (asking: Asking) => post<TitleRequest>("/api/v1/requests", asking),
  withdraw: (id: string) => remove<null>(`/api/v1/requests/${id}`),
  administration: (signal?: AbortSignal) =>
    get<RequestsAdministration>("/api/v1/system/requests", signal),
  switch: (enabled: boolean) => put<null>("/api/v1/system/requests/enabled", { enabled }),
  allow: (account: string, may_ask: boolean) =>
    put<null>(`/api/v1/system/requests/askers/${account}`, { may_ask }),
  decide: (catalogue: Catalogue, tmdb_id: string, decision: Decision, answer: string) =>
    post<null>("/api/v1/system/requests/decisions", { catalogue, tmdb_id, decision, answer }),
};
