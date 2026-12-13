package app.melyxar.tv

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.net.Uri
import android.os.Build
import androidx.core.content.ContextCompat
import androidx.core.content.edit
import androidx.core.graphics.createBitmap
import androidx.tvprovider.media.tv.PreviewChannel
import androidx.tvprovider.media.tv.PreviewChannelHelper
import androidx.tvprovider.media.tv.PreviewProgram
import androidx.tvprovider.media.tv.TvContractCompat
import androidx.tvprovider.media.tv.TvContractCompat.PreviewPrograms
import app.melyxar.R
import app.melyxar.connect.ConnectActivity
import app.melyxar.server.Album
import app.melyxar.server.Api
import app.melyxar.server.Browse
import app.melyxar.server.Card
import app.melyxar.server.EpisodeMore
import app.melyxar.server.Home
import app.melyxar.server.Library
import app.melyxar.server.Refusal
import app.melyxar.server.Slice
import app.melyxar.server.albums
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.withContext

/** How many favourites and works put aside a row offers at most. */
private const val LISTED_AT_MOST = 20

/** The width of the logo of a row, in pixels: the system draws it small and
 *  under a round mask, and wants it opaque. */
private const val LOGO_PIXELS = 160

/** One tile of a row: a work, an episode, an album or a library of the
 *  account, drawn in the shape its picture has. */
private data class Tile(
    val card: Card,
    val more: EpisodeMore?,
    val opens: String,
    val type: Int,
    val aspect: Int = PreviewPrograms.ASPECT_RATIO_MOVIE_POSTER,
)

/** One row of the home screen, under the key it keeps for good. */
private data class Row(val key: String, val name: String, val tiles: List<Tile>)

/**
 * The rows of the television's home screen the account would find in Emby or
 * Jellyfin: what was added lately, its libraries, what comes next, what it
 * marked and what it put aside. Each is a channel of the system, that every
 * launcher can show, the first one without being asked and the others once
 * the viewer agrees to them.
 *
 * The first channel an application makes is the one the system shows by
 * itself, and one deleted is never shown again by itself: they are kept for
 * good, emptied when nobody is signed in, never made again.
 */
// The program's getters and setters are public, inherited from base classes
// the library keeps to itself, which lint takes for the library's own use.
@SuppressLint("RestrictedApi")
class HomeChannels(private val context: Context) {
    private val removed = WatchNextRemoved(context, "home_channels")
    private val asked = context.getSharedPreferences("home_channels_asked", Context.MODE_PRIVATE)

    /** Puts what the server says in the rows, and takes out what is no longer
     *  there. What the viewer took out of a row stays out of it. Nothing on a
     *  television without such rows, and nothing again for what it was last
     *  given whole. */
    suspend fun refresh(api: Api, home: Home, libraries: List<Library>, pictures: SystemPictures) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return
        }
        val rows = rows(api, home, libraries)
        withContext(Dispatchers.IO) {
            if (rows == lastPlaced) {
                return@withContext
            }
            unlessRefused {
                place(api, rows, pictures)
                lastPlaced = if (pictures.missed) null else rows
                made.tryEmit(Unit)
            }
        }
    }

    /** Empties every row of ours: nobody is signed in to be shown them. The
     *  channels stay, as the system asks. */
    suspend fun clear() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return
        }
        withContext(Dispatchers.IO) {
            unlessRefused {
                val helper = PreviewChannelHelper(context)
                ours(helper).forEach { programsOf(it.id).forEach { program -> helper.deletePreviewProgram(program.id) } }
            }
            removed.keepOnly(emptySet())
            lastPlaced = null
        }
    }

    /** The channels not shown yet that the viewer was never asked about, to be
     *  asked about one at a time while the application is on the screen. */
    fun toAskAbout(): List<Long> {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return emptyList()
        }
        return try {
            ours(PreviewChannelHelper(context))
                .filter { !it.isBrowsable && !asked.getBoolean(it.id.toString(), false) }
                .map { it.id }
        } catch (_: SecurityException) {
            emptyList()
        }
    }

    /** Takes note that the viewer was asked about [channel]. */
    fun wasAskedAbout(channel: Long) = asked.edit { putBoolean(channel.toString(), true) }

    /** What the account has to show, row by row, in the order they are made:
     *  the first is the one the system shows by itself. */
    private suspend fun rows(api: Api, home: Home, libraries: List<Library>): List<Row> {
        fun tileOf(card: Card, more: EpisodeMore? = null) = Tile(
            card,
            more,
            card.id,
            when {
                card.kind == "episode" && more?.seriesTitle != null -> PreviewPrograms.TYPE_TV_EPISODE
                card.kind == "series" -> PreviewPrograms.TYPE_TV_SERIES
                card.kind == "folder" -> PreviewPrograms.TYPE_CHANNEL
                else -> PreviewPrograms.TYPE_MOVIE
            },
            if (card.wide.isNotEmpty()) PreviewPrograms.ASPECT_RATIO_16_9 else PreviewPrograms.ASPECT_RATIO_MOVIE_POSTER,
        )
        val favourites = api.works(Browse(favourites = true), null, LISTED_AT_MOST).cards
        val later = api.works(Browse(watchLater = true), null, LISTED_AT_MOST).cards
        // A server older than the row has none to give.
        val arrived = try {
            api.newEpisodes()
        } catch (refused: Refusal) {
            if (refused.status != 404) throw refused
            emptyList()
        }
        val media = libraries.filter { !it.hidden }.mapNotNull { library ->
            val shelf = home.shelves.firstOrNull { it.library == library.id }
            (shelf?.fan?.firstOrNull() ?: shelf?.cards?.firstOrNull())?.let {
                Tile(it.copy(title = library.name), null, "${TvActivity.LIBRARY_OPENING}${library.id}", PreviewPrograms.TYPE_CHANNEL)
            }
        }
        val newestOfEach = libraries.filter { !it.hidden }.map { library ->
            val tiles = when (library.kind) {
                "music" -> api.albums(library.id, "added", false, Slice(0, LISTED_AT_MOST)).items.map(::tileOfAlbum)
                else -> home.shelves.firstOrNull { it.library == library.id }?.cards.orEmpty().map { tileOf(it) }
            }
            Row("$SHELF${library.id}", context.getString(R.string.channel_recent_in, library.name), tiles)
        }
        fun row(key: String, name: Int, tiles: List<Tile>) = Row(key, context.getString(name), tiles)
        return listOf(
            row(RECENT, R.string.channel_recent, home.recentlyAdded.filter { it.kind in WORTH_LISTING }.map { tileOf(it) }),
            row(MEDIA, R.string.channel_media, media),
            row(NEW_EPISODES, R.string.channel_new_episodes, arrived.map { tileOf(it.card, it.more) }),
            row(NEXT_UP, R.string.channel_next_up, home.upNext.map { tileOf(it.card, it.more) }),
            row(FAVOURITES, R.string.channel_favourites, favourites.filter { it.kind in WORTH_LISTING }.map { tileOf(it) }),
            row(LATER, R.string.channel_later, later.filter { it.kind in WORTH_LISTING }.map { tileOf(it) }),
        ) + newestOfEach
    }

    /** An album as a tile: its cover, square, opening its page. */
    private fun tileOfAlbum(album: Album) = Tile(
        Card(id = album.id, title = album.title, kind = "album", poster = album.cover),
        null,
        "${TvActivity.ALBUM_OPENING}${album.id}",
        PreviewPrograms.TYPE_ALBUM,
        PreviewPrograms.ASPECT_RATIO_1_1,
    )

    private suspend fun place(api: Api, rows: List<Row>, pictures: SystemPictures) {
        pictures.begin(ROW)
        val helper = PreviewChannelHelper(context)
        val channels = ours(helper).associateBy { it.internalProviderId }
        val shown = HashSet<String>()
        rows.forEach { row ->
            val existing = channels[row.key]
            if (existing != null && existing.displayName != row.name) {
                helper.updatePreviewChannel(existing.id, PreviewChannel.Builder(existing).setDisplayName(row.name).build())
            }
            val channel = existing?.id
                ?: if (row.key == RECENT || row.tiles.isNotEmpty()) publish(helper, row) else return@forEach
            val placed = programsOf(channel).associateBy { it.internalProviderId }
            row.tiles.forEachIndexed { at, tile ->
                val key = "$channel:${tile.opens}"
                val before = placed[tile.opens]
                if (before != null && !before.isBrowsable) {
                    // Taken out by the viewer: out of the provider too, and
                    // not put back while it is still among these.
                    removed.remember(key, TAKEN_OUT)
                    helper.deletePreviewProgram(before.id)
                    shown += key
                    return@forEachIndexed
                }
                if (before == null && removed.keeps(key, TAKEN_OUT)) {
                    shown += key
                    return@forEachIndexed
                }
                val picture = pictures.of(api, tile.card, ROW) ?: return@forEachIndexed
                removed.forget(key)
                shown += key
                val program = programOf(channel, tile, picture, row.tiles.size - at)
                if (before == null) helper.publishPreviewProgram(program) else helper.updatePreviewProgram(before.id, program)
            }
            val wanted = row.tiles.map { it.opens }.toSet()
            placed.values.filter { it.internalProviderId !in wanted }.forEach { helper.deletePreviewProgram(it.id) }
        }
        // A channel with no row any more, a library taken out of sight, is
        // emptied and kept.
        val current = rows.map { it.key }.toSet()
        channels.values.filter { it.internalProviderId !in current }.forEach { channel ->
            programsOf(channel.id).forEach { helper.deletePreviewProgram(it.id) }
        }
        removed.keepOnly(shown)
    }

    /** Makes the channel of [row]: the system's default one for the first. */
    private fun publish(helper: PreviewChannelHelper, row: Row): Long {
        val channel = PreviewChannel.Builder()
            .setDisplayName(row.name)
            .setInternalProviderId(row.key)
            .setAppLinkIntent(Intent(context, ConnectActivity::class.java))
            .setLogo(logo())
            .build()
        return if (row.key == RECENT) helper.publishDefaultChannel(channel) else helper.publishChannel(channel)
    }

    /** Melyxar's own mark, drawn on a ground of its own: the system wants a
     *  logo with no transparency. */
    private fun logo(): Bitmap {
        val bitmap = createBitmap(LOGO_PIXELS, LOGO_PIXELS)
        val canvas = Canvas(bitmap)
        canvas.drawColor(GROUND)
        ContextCompat.getDrawable(context, R.mipmap.ic_launcher_full_c81e1e)?.apply {
            setBounds(0, 0, LOGO_PIXELS, LOGO_PIXELS)
            draw(canvas)
        }
        return bitmap
    }

    private fun programOf(channel: Long, tile: Tile, picture: Uri, weight: Int): PreviewProgram {
        val card = tile.card
        val opening = Intent(context, ConnectActivity::class.java).putExtra(TvActivity.OPENING, tile.opens)
        return PreviewProgram.Builder()
            .setChannelId(channel)
            .setInternalProviderId(tile.opens)
            .setType(tile.type)
            .setWeight(weight)
            .setSearchable(true)
            .apply {
                lengthOfAPlay(card)?.takeIf { tile.type != PreviewPrograms.TYPE_CHANNEL }?.let { setDurationMillis((it * 1000).toInt()) }
                val series = tile.more?.seriesTitle
                if (tile.type == PreviewPrograms.TYPE_TV_EPISODE && series != null) {
                    setTitle(series)
                    setEpisodeTitle(card.title)
                    tile.more.seasonNumber?.let { setSeasonNumber(it) }
                    tile.more.episodeNumber?.let { setEpisodeNumber(it) }
                } else {
                    setTitle(card.title)
                }
            }
            .setPosterArtUri(picture)
            .setPosterArtAspectRatio(tile.aspect)
            .setIntent(opening)
            .build()
    }

    /** The channels this application made, whatever else the system holds. */
    private fun ours(helper: PreviewChannelHelper): List<PreviewChannel> =
        helper.allChannels.filter { it.internalProviderId?.let { key -> key in KEYS || key.startsWith(SHELF) } == true }

    private fun programsOf(channel: Long): List<PreviewProgram> =
        context.contentResolver
            .query(TvContractCompat.buildPreviewProgramsUriForChannel(channel), PreviewProgram.PROJECTION, null, null, null)
            ?.use { cursor -> buildList { while (cursor.moveToNext()) add(PreviewProgram.fromCursor(cursor)) } }
            .orEmpty()

    companion object {
        private const val ROW = "channels"
        private const val RECENT = "recent"
        private const val MEDIA = "media"
        private const val NEW_EPISODES = "new_episodes"
        private const val NEXT_UP = "next_up"
        private const val FAVOURITES = "favourites"
        private const val LATER = "later"
        /** What precedes a library's identifier in the key of its row of the
         *  newest. */
        private const val SHELF = "shelf:"
        private val KEYS = setOf(RECENT, MEDIA, NEW_EPISODES, NEXT_UP, FAVOURITES, LATER)

        /** What a work is when it is worth listing: a film or a series, which
         *  is opened on its page. */
        private val WORTH_LISTING = setOf("movie", "series")

        /** What is kept of a tile the viewer took out. */
        const val TAKEN_OUT = "taken out"

        /** The colour behind the logo, the application's own dark. */
        private const val GROUND = 0xFF0C0D10.toInt()

        /** Said each time the rows were placed, which is when a channel the
         *  viewer was never asked about may have been made. */
        val made = MutableSharedFlow<Unit>(extraBufferCapacity = 1)

        /** The rows last placed whole while the application runs. */
        @Volatile
        private var lastPlaced: List<Row>? = null
    }
}
