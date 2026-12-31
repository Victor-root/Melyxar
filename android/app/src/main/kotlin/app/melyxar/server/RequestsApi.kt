package app.melyxar.server

import kotlinx.serialization.SerializationException
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import okhttp3.HttpUrl

/*
 * The title requests, asked as the web's page of requests asks them, in the
 * [language] the screen reads in, which the provider answers in.
 */

suspend fun Api.requestAccess(): RequestAccess = get("/api/v1/requests/access", RequestAccess.serializer())

/** Titles answering [words]: a name, or an identifier or link of the provider. */
suspend fun Api.searchTitles(words: String, language: String): List<Found> =
    get(
        asking("/api/v1/requests/search") {
            addQueryParameter("query", words)
            addQueryParameter("language", language)
        },
        ListSerializer(Found.serializer()),
    )

/** The page of requests, composed for this account. */
suspend fun Api.titleShowcase(language: String): Showcase =
    get(asking("/api/v1/requests/showcase") { addQueryParameter("language", language) }, Showcase.serializer())

/** A page of one of the long lists: recommended, week or cinemas. */
suspend fun Api.titlesListed(list: String, page: Int, language: String): List<Found> = aPageOf(list, page, language)

/** A page of the most popular titles of a [catalogue]. */
suspend fun Api.popularTitles(catalogue: String, page: Int, language: String): List<Found> =
    aPageOf("popular", page, language) { addQueryParameter("catalogue", catalogue) }

/** A page of what goes with a title, what is [here] told too or left out. */
suspend fun Api.titlesAlike(catalogue: String, tmdbId: String, here: Boolean, page: Int, language: String): List<Found> =
    aPageOf("alike/$catalogue/$tmdbId", page, language) { addQueryParameter("here", here.toString()) }

private suspend fun Api.aPageOf(list: String, page: Int, language: String, also: HttpUrl.Builder.() -> Unit = {}): List<Found> =
    get(
        asking("/api/v1/requests/$list") {
            addQueryParameter("page", page.toString())
            addQueryParameter("language", language)
            also()
        },
        ListSerializer(Found.serializer()),
    )

/** Where some titles are out, each named by its catalogue and its number. */
suspend fun Api.releasesOf(titles: List<String>, language: String): List<Release> =
    get(
        asking("/api/v1/requests/releases") {
            addQueryParameter("titles", titles.joinToString(","))
            addQueryParameter("language", language)
        },
        ListSerializer(Release.serializer()),
    )

/** Has a title offered no more, or offered again. */
suspend fun Api.putTitleAside(catalogue: String, tmdbId: String, aside: Boolean) {
    val address = "/api/v1/requests/aside/$catalogue/$tmdbId"
    if (aside) send("PUT", address, JsonObject(emptyMap())) else send("DELETE", address, null)
}

/** Somebody of the provider, and all they made. */
suspend fun Api.somebody(id: String, language: String): Somebody =
    get(asking("/api/v1/requests/person/$id") { addQueryParameter("language", language) }, Somebody.serializer())

suspend fun Api.seasonsToAsk(tmdbId: String, language: String): List<SeasonChoice> =
    get(asking("/api/v1/requests/series/$tmdbId/seasons") { addQueryParameter("language", language) }, ListSerializer(SeasonChoice.serializer()))

suspend fun Api.titlePage(catalogue: String, tmdbId: String, language: String): TitlePage =
    get(asking("/api/v1/requests/title/$catalogue/$tmdbId") { addQueryParameter("language", language) }, TitlePage.serializer())

/** Everybody who came into an episode of a series, apart from its regulars. */
suspend fun Api.titleGuests(tmdbId: String, language: String): List<TitlePerson> =
    get(asking("/api/v1/requests/series/$tmdbId/guests") { addQueryParameter("language", language) }, ListSerializer(TitlePerson.serializer()))

/** This account's requests, newest first. */
suspend fun Api.myRequests(): List<TitleRequest> = get("/api/v1/requests", ListSerializer(TitleRequest.serializer()))

/** Asks for a title, and gives back the request as the server keeps it. */
suspend fun Api.askFor(asking: Asking): TitleRequest {
    val sent = serverJson.encodeToJsonElement(Asking.serializer(), asking).jsonObject
    val made = send("POST", "/api/v1/requests", sent) ?: throw Refusal(200, "unreadable: no request")
    return try {
        serverJson.decodeFromJsonElement(TitleRequest.serializer(), made)
    } catch (failure: SerializationException) {
        throw Refusal(200, "unreadable: ${failure.message}")
    }
}

/** Takes a request back, or clears one decided from the list. */
suspend fun Api.withdrawRequest(id: String) {
    send("DELETE", "/api/v1/requests/$id", null)
}
