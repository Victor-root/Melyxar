package app.melyxar.tv

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.database.Cursor
import android.net.Uri
import android.os.Build
import androidx.tvprovider.media.tv.PreviewChannelHelper
import androidx.tvprovider.media.tv.TvContractCompat
import androidx.tvprovider.media.tv.TvContractCompat.WatchNextPrograms
import androidx.tvprovider.media.tv.WatchNextProgram
import app.melyxar.connect.ConnectActivity
import app.melyxar.server.Api
import app.melyxar.server.Browse
import app.melyxar.server.Card
import app.melyxar.server.EpisodeMore
import app.melyxar.server.Home
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** How many works put aside for later the row offers at most. */
private const val LATER_AT_MOST = 10

/** What the account has to carry on with, to watch next and to watch later,
 *  each as the system's row names it. */
private data class Entry(val card: Card, val more: EpisodeMore?, val type: Int) {
    /** How far in, only said of what is carried on. */
    val position: Long
        get() = if (type == WatchNextPrograms.WATCH_NEXT_TYPE_CONTINUE) (card.resumeFromSeconds ?: 0) * 1000 else 0

    val stood: String
        get() = WatchNextRemoved.stood(type, position)
}

/**
 * The works the account has started, the episodes that come next and what it
 * put aside for later, in the system's own row, each opening its page. Every
 * launcher of the television reads that row, so this is the one place they
 * all hear of the account. Its pictures come from [SystemPictures].
 */
// The program's getters and setters are public, inherited from base classes
// the library keeps to itself, which lint takes for the library's own use.
@SuppressLint("RestrictedApi")
class WatchNext(private val context: Context) {
    private val removed = WatchNextRemoved(context)

    /** Puts what the server says in the system's row, in its order, and takes
     *  out what is no longer there. What the viewer took out of the row is
     *  left out until it is watched further. Nothing on a television without
     *  the row, and nothing again for what it was last given whole: placing
     *  it reads and writes the system's store of programs, in another
     *  process, for every entry. */
    suspend fun refresh(api: Api, home: Home, pictures: SystemPictures) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return
        }
        val wanted = entries(api, home)
        withContext(Dispatchers.IO) {
            if (wanted == lastPlaced) {
                return@withContext
            }
            unlessRefused {
                place(api, wanted, pictures)
                lastPlaced = if (pictures.missed) null else wanted
            }
        }
    }

    /** Takes everything this application put in the row out of it: nobody is
     *  signed in to be shown it any more. */
    suspend fun clear() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return
        }
        withContext(Dispatchers.IO) {
            unlessRefused {
                ours().forEach { context.contentResolver.delete(TvContractCompat.buildWatchNextProgramUri(it.id), null, null) }
            }
            removed.keepOnly(emptySet())
            lastPlaced = null
        }
    }

    /** What the row should hold. A series gives one episode at most: the one
     *  being carried on, else the one that comes next. */
    private suspend fun entries(api: Api, home: Home): List<Entry> {
        val carrying = home.carryOn.map { Entry(it.card, it.more, WatchNextPrograms.WATCH_NEXT_TYPE_CONTINUE) }
        val inProgress = carrying.mapNotNull { it.more?.seriesTitle }.toSet()
        val next = home.upNext
            .filter { it.more.seriesTitle !in inProgress }
            .map { Entry(it.card, it.more, WatchNextPrograms.WATCH_NEXT_TYPE_NEXT) }
        val taken = (carrying + next).map { it.card.id }.toSet()
        val later = api.works(Browse(watchLater = true), null, LATER_AT_MOST).cards
            .filter { it.id !in taken && it.seen == "not_started" && it.kind in WORTH_LISTING }
            .map { Entry(it, null, WatchNextPrograms.WATCH_NEXT_TYPE_WATCHLIST) }
        return carrying + next + later
    }

    private suspend fun place(api: Api, entries: List<Entry>, pictures: SystemPictures) {
        val helper = PreviewChannelHelper(context)
        pictures.begin(ROW)
        val placed = ours().associateBy { it.internalProviderId }
        val now = System.currentTimeMillis()
        entries.forEachIndexed { at, entry ->
            val id = entry.card.id
            val before = placed[id]
            if (before != null && !before.isBrowsable) {
                // Taken out by the viewer: out of the provider too, and not
                // put back as it stands.
                removed.remember(id, WatchNextRemoved.stood(before.watchNextType, before.lastPlaybackPositionMillis.toLong()))
                context.contentResolver.delete(TvContractCompat.buildWatchNextProgramUri(before.id), null, null)
                return@forEachIndexed
            }
            if (before == null && removed.keeps(id, entry.stood)) {
                return@forEachIndexed
            }
            val picture = pictures.of(api, entry.card, ROW) ?: return@forEachIndexed
            removed.forget(id)
            // Moved up the row only when watched further, so opening
            // Melyxar does not put all of it before what was watched since.
            val stands = before != null &&
                WatchNextRemoved.stood(before.watchNextType, before.lastPlaybackPositionMillis.toLong()) == entry.stood
            val engaged = before?.takeIf { stands }?.lastEngagementTimeUtcMillis ?: (now - at)
            val program = programOf(entry, picture, engaged)
            if (before == null) helper.publishWatchNextProgram(program) else helper.updateWatchNextProgram(program, before.id)
        }
        val shown = entries.map { it.card.id }.toSet()
        placed.values.filter { it.internalProviderId !in shown }.forEach {
            context.contentResolver.delete(TvContractCompat.buildWatchNextProgramUri(it.id), null, null)
        }
        removed.keepOnly(shown)
    }

    /** What this application has in the row now. */
    private fun ours(): List<WatchNextProgram> =
        context.contentResolver.query(WatchNextPrograms.CONTENT_URI, WatchNextProgram.PROJECTION, null, null, null)
            ?.use { it.programs() }
            .orEmpty()

    private fun Cursor.programs(): List<WatchNextProgram> = buildList {
        while (moveToNext()) {
            add(WatchNextProgram.fromCursor(this@programs))
        }
    }

    private fun programOf(entry: Entry, picture: Uri, engaged: Long): WatchNextProgram {
        val card = entry.card
        val lying = card.wide.isNotEmpty()
        // What is carried on or comes next is played at once, where it left
        // off, rather than shown on its page; what is put aside is shown.
        val plays = entry.type != WatchNextPrograms.WATCH_NEXT_TYPE_WATCHLIST && card.source != null
        val opening = Intent(context, ConnectActivity::class.java)
            .putExtra(TvActivity.OPENING, if (plays) "${TvActivity.PLAY_OPENING}${card.id}|${card.source}" else card.id)
        return WatchNextProgram.Builder()
            .setInternalProviderId(card.id)
            .setContentId(card.id)
            .setWatchNextType(entry.type)
            .setLastEngagementTimeUtcMillis(engaged)
            // Said of every entry so that a launcher other than the system's
            // reads it: what an application did not mark is read by nobody
            // but itself.
            .setSearchable(true)
            .setAvailability(TvContractCompat.PreviewPrograms.AVAILABILITY_AVAILABLE)
            .apply {
                if (entry.type == WatchNextPrograms.WATCH_NEXT_TYPE_CONTINUE) {
                    setLastPlaybackPositionMillis(entry.position.toInt())
                }
                lengthOfAPlay(card)?.let { setDurationMillis((it * 1000).toInt()) }
                val series = entry.more?.seriesTitle
                when {
                    card.kind == "episode" && series != null -> {
                        setType(TvContractCompat.PreviewPrograms.TYPE_TV_EPISODE)
                        setTitle(series)
                        setEpisodeTitle(card.title)
                        entry.more.seasonNumber?.let { setSeasonNumber(it) }
                        entry.more.episodeNumber?.let { setEpisodeNumber(it) }
                    }
                    card.kind == "series" -> {
                        setType(TvContractCompat.PreviewPrograms.TYPE_TV_SERIES)
                        setTitle(card.title)
                    }
                    else -> {
                        setType(TvContractCompat.PreviewPrograms.TYPE_MOVIE)
                        setTitle(card.title)
                    }
                }
            }
            .setPosterArtUri(picture)
            .setPosterArtAspectRatio(
                if (lying) TvContractCompat.PreviewPrograms.ASPECT_RATIO_16_9 else TvContractCompat.PreviewPrograms.ASPECT_RATIO_MOVIE_POSTER,
            )
            .setIntent(opening)
            .build()
    }

    companion object {
        /** The rows last placed whole while the application runs. */
        @Volatile
        private var lastPlaced: List<Entry>? = null

        /** What a work put aside for later is when it is worth listing: a
         *  film or a series, which is opened on its page. */
        private val WORTH_LISTING = setOf("movie", "series")

        private const val ROW = "watch_next"

        /** Where the pictures handed to the system are kept. */
        const val PICTURES = "watch-next"

        /** What follows the application's name in the address of those
         *  pictures, as the manifest declares it. */
        const val AUTHORITY_SUFFIX = ".watchnext"
    }
}
