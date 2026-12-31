package app.melyxar.server

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/*
 * What the server says of title requests, as it writes it: kept apart from
 * the rest, as the requests are everywhere else.
 */

/** Whether requests are on, and whether this account may make them. */
@Serializable
data class RequestAccess(val enabled: Boolean = false, val mayAsk: Boolean = false)

/** A title found here already: the work to open, and for a series the
 *  seasons it holds. */
@Serializable
data class TitleHeld(val workId: String, val seasons: List<Int> = emptyList())

/** A title of the provider, and where it stands here. */
@Serializable
data class Found(
    /** films or series. */
    val catalogue: String,
    val tmdbId: String,
    val title: String,
    val year: Int? = null,
    val overview: String? = null,
    /** Its whole address, at the provider. */
    val poster: String? = null,
    val held: TitleHeld? = null,
    /** How many accounts asked for it and wait. */
    val askedBy: Int = 0,
    /** This account's own request for it, while it waits. */
    val mine: String? = null,
) {
    /** A film and a series may carry the same number. */
    val key: String get() = "$catalogue:$tmdbId"
}

/** Where a title is out, in the country that goes with the language asked. */
@Serializable
data class Release(
    /** Two letters. */
    val country: String = "",
    /** out, abroad when it is in another country only, cinemas when it is out
     *  no other way, coming; nothing when nobody can tell. */
    val stage: String? = null,
    /** The services that show it, the most used first, and those that rent or
     *  sell it. */
    val streaming: List<String> = emptyList(),
    val onDemand: List<String> = emptyList(),
    val onDisc: Boolean = false,
    /** The title it is about, when several are asked about together. */
    val catalogue: String = "",
    val tmdbId: String = "",
)

/** Why a title is offered: watched, favourite, taste for all this account
 *  likes at once, or popular; the first two with the title it comes from. */
@Serializable
data class Because(
    val of: String = "popular",
    val title: String? = null,
    val catalogue: String? = null,
    val tmdbId: String? = null,
    val poster: List<Picture> = emptyList(),
)

/** One title put forward on its own: in the banner with its [because], or as
 *  the gem, picked in a [genre] when it was. */
@Serializable
data class PutForward(
    val found: Found,
    val because: Because = Because(),
    val genre: String? = null,
    val backdrop: String? = null,
    val logo: String? = null,
    val runtimeMinutes: Int? = null,
    val rating: Double? = null,
    val genres: List<String> = emptyList(),
    val trailers: List<String> = emptyList(),
)

@Serializable
data class OfferedRow(val because: Because = Because(), val catalogue: String, val items: List<Found> = emptyList())

/** One film of a saga, or one season of a series. */
@Serializable
data class SagaStep(
    val title: String? = null,
    val season: Int? = null,
    val poster: String? = null,
    val seen: Boolean = false,
    val missing: Boolean = false,
)

/** A saga or a series in the middle of being watched, and what comes next of
 *  it that is not here: a film, or a season of [missing]. */
@Serializable
data class UnfinishedTitle(
    val name: String,
    val missing: Found,
    val missingSeason: Int? = null,
    val steps: List<SagaStep> = emptyList(),
)

/** Somebody met in many of the titles watched. */
@Serializable
data class FamiliarFace(
    val id: String,
    val name: String,
    val photo: String? = null,
    val titles: Int = 0,
    val lastTitle: String = "",
    val items: List<Found> = emptyList(),
)

/** The page of requests, composed for this account. */
@Serializable
data class Showcase(
    val banner: List<PutForward> = emptyList(),
    val rows: List<OfferedRow> = emptyList(),
    val unfinished: List<UnfinishedTitle> = emptyList(),
    val week: List<Found> = emptyList(),
    val face: FamiliarFace? = null,
    val gem: PutForward? = null,
)

/** Why a title should please this account: its director or an actor met in
 *  [titles] it watched, or its genres, [names]. */
@Serializable
data class Reason(
    /** director, actor or genres. */
    @SerialName("for") val by: String,
    val name: String = "",
    val titles: Int = 0,
    val lastTitle: String = "",
    val poster: List<Picture> = emptyList(),
    val names: List<String> = emptyList(),
)

/** A season of a series, as it may be asked for. */
@Serializable
data class SeasonChoice(val number: Int, val episodes: Int = 0, val held: Boolean = false)

/** Somebody of the cast, as the provider names them. */
@Serializable
data class TitlePerson(val id: String, val name: String, val character: String? = null, val photo: String? = null)

/** A title as the provider describes it, whole, with where it stands here. */
@Serializable
data class TitlePage(
    val found: Found,
    val tagline: String? = null,
    val releaseDate: String? = null,
    val runtimeMinutes: Int? = null,
    val rating: Double? = null,
    val ageRating: String? = null,
    val genres: List<String> = emptyList(),
    val bigPoster: String? = null,
    val backdrop: String? = null,
    val cast: List<TitlePerson> = emptyList(),
    val seasons: List<SeasonChoice> = emptyList(),
    /** Where each trailer can be watched, the official ones first. */
    val trailers: List<String> = emptyList(),
    val release: Release? = null,
    val reasons: List<Reason> = emptyList(),
    /** Whether this account asked not to be offered it. */
    val putAside: Boolean = false,
)

/** Somebody as the provider describes them, and all they made, newest first. */
@Serializable
data class Somebody(
    val name: String,
    val biography: String? = null,
    val bornOn: String? = null,
    val diedOn: String? = null,
    val birthplace: String? = null,
    val photo: String? = null,
    val works: List<Found> = emptyList(),
)

/** One of this account's requests. */
@Serializable
data class TitleRequest(
    val id: String,
    val catalogue: String,
    val tmdbId: String,
    val title: String,
    val year: Int? = null,
    val poster: String? = null,
    /** None for a film or a whole series. */
    val seasons: List<Int> = emptyList(),
    val note: String = "",
    /** pending, accepted, refused or added. */
    val state: String,
    /** The administrator's word on it. */
    val answer: String = "",
    val workId: String? = null,
    val createdAt: String = "",
)

/** What is asked for. */
@Serializable
data class Asking(
    val catalogue: String,
    val tmdbId: String,
    val seasons: List<Int>,
    val note: String,
    val language: String,
)
