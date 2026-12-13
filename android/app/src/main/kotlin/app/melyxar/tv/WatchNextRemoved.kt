package app.melyxar.tv

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.annotation.SuppressLint
import androidx.core.content.edit
import androidx.tvprovider.media.tv.PreviewProgram
import androidx.tvprovider.media.tv.TvContractCompat
import androidx.tvprovider.media.tv.TvContractCompat.WatchNextPrograms
import androidx.tvprovider.media.tv.WatchNextProgram
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/**
 * What the viewer took out of the system's row, and where it stood then.
 *
 * A title taken out stays out, however often the row is placed again, until
 * it stands somewhere else: watched further, or no longer the same kind of
 * entry. That is what the system asks of an application, which must neither
 * put back what was removed nor lose what is watched afterwards.
 */
class WatchNextRemoved(context: Context, row: String = "watch_next") {
    private val kept = context.getSharedPreferences("${row}_removed", Context.MODE_PRIVATE)

    /** Takes note that the entry of [id], standing at [stood], was removed. */
    fun remember(id: String, stood: String) = kept.edit { putString(id, stood) }

    /** Whether [id] was removed standing where it stands now. */
    fun keeps(id: String, stood: String) = kept.getString(id, null) == stood

    fun forget(id: String) = kept.edit { remove(id) }

    /** Forgets everything removed that is no longer among [ids]: a title that
     *  left the row of itself starts afresh when it comes back. */
    fun keepOnly(ids: Set<String>) = kept.edit { kept.all.keys.filter { it !in ids }.forEach(::remove) }

    companion object {
        /** Where an entry stands: its kind in the row, and how far in for what
         *  is carried on, the only kind that says. */
        fun stood(type: Int, positionMillis: Long) =
            if (type == WatchNextPrograms.WATCH_NEXT_TYPE_CONTINUE) "$type:$positionMillis" else "$type"
    }
}

/**
 * Told by the system that the viewer took a title out of one of its rows: it
 * is taken out of the provider too, and put back only once it is watched
 * further, for the row of what is carried on, or while it is still among
 * the others, for those.
 */
@SuppressLint("RestrictedApi")
class WatchNextTakenOut : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val pending = goAsync()
        CoroutineScope(Dispatchers.IO).launch {
            try {
                val app = context.applicationContext
                when (intent.action) {
                    TvContractCompat.ACTION_WATCH_NEXT_PROGRAM_BROWSABLE_DISABLED ->
                        takeOutOfWatchNext(app, intent.getLongExtra(TvContractCompat.EXTRA_WATCH_NEXT_PROGRAM_ID, -1))
                    TvContractCompat.ACTION_PREVIEW_PROGRAM_BROWSABLE_DISABLED ->
                        takeOutOfAChannel(app, intent.getLongExtra(TvContractCompat.EXTRA_PREVIEW_PROGRAM_ID, -1))
                }
            } finally {
                pending.finish()
            }
        }
    }

    private fun takeOutOfWatchNext(context: Context, id: Long) {
        if (id < 0) {
            return
        }
        val uri = TvContractCompat.buildWatchNextProgramUri(id)
        val program = context.contentResolver.query(uri, WatchNextProgram.PROJECTION, null, null, null)
            ?.use { if (it.moveToFirst()) WatchNextProgram.fromCursor(it) else null }
        program?.internalProviderId?.let {
            WatchNextRemoved(context).remember(it, WatchNextRemoved.stood(program.watchNextType, program.lastPlaybackPositionMillis.toLong()))
        }
        context.contentResolver.delete(uri, null, null)
    }

    private fun takeOutOfAChannel(context: Context, id: Long) {
        if (id < 0) {
            return
        }
        val uri = TvContractCompat.buildPreviewProgramUri(id)
        val program = context.contentResolver.query(uri, PreviewProgram.PROJECTION, null, null, null)
            ?.use { if (it.moveToFirst()) PreviewProgram.fromCursor(it) else null }
        program?.internalProviderId?.let {
            WatchNextRemoved(context, "home_channels").remember("${program.channelId}:$it", HomeChannels.TAKEN_OUT)
        }
        context.contentResolver.delete(uri, null, null)
    }
}
