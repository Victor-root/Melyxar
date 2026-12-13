package app.melyxar.tv

import android.content.Context
import android.net.Uri
import androidx.core.net.toUri
import app.melyxar.server.Api
import app.melyxar.server.Card
import app.melyxar.server.fitting
import java.io.File
import java.io.IOException

/** How wide the pictures handed to the system are, in pixels: a card of its
 *  row, with room to spare. */
private const val PICTURE_ACROSS = 640

/**
 * The pictures of what the system's rows show, kept here and handed over by
 * [WatchNextPictures]: the system's home screen has no session to read the
 * server's. Every row is placed from one of these, so that what one row
 * keeps is not swept away by another.
 */
class SystemPictures(private val context: Context) {
    private val folder = File(context.filesDir, WatchNext.PICTURES)

    /** Whether a picture could not be fetched, the rows then placed again the
     *  next time even when nothing else changed. */
    var missed = false
        private set

    /** Says that [row] is about to ask again for every picture it shows. A row
     *  that is not placed again keeps the pictures it last asked for. */
    fun begin(row: String) {
        inUse[row] = HashSet()
    }

    /** The card's picture for [row], kept under a name that changes with it,
     *  fetched only when it is not kept already. */
    suspend fun of(api: Api, card: Card, row: String): Uri? {
        val chosen = card.wide.ifEmpty { card.poster }.fitting(PICTURE_ACROSS) ?: return null
        val file = File(folder, "${card.id}-${Integer.toHexString(chosen.url.hashCode())}.jpg")
        if (!file.exists()) {
            try {
                folder.mkdirs()
                file.writeBytes(api.file(chosen.url))
            } catch (_: IOException) {
                file.delete()
                missed = true
                return null
            }
        }
        inUse.getOrPut(row) { HashSet() } += file.name
        return "content://${context.packageName}${WatchNext.AUTHORITY_SUFFIX}/${file.name}".toUri()
    }

    /** Throws away every picture no row asked for. */
    fun sweep() {
        val wanted = inUse.values.flatten().toSet()
        folder.listFiles()?.filter { it.name !in wanted }?.forEach(File::delete)
    }

    /** Throws away every picture. */
    fun clear() {
        inUse.clear()
        folder.listFiles()?.forEach(File::delete)
    }

    private companion object {
        /** The pictures each row asked for the last time it was placed, while
         *  the application runs. */
        val inUse = java.util.concurrent.ConcurrentHashMap<String, MutableSet<String>>()
    }
}
