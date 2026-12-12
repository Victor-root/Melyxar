package app.melyxar.tv

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.annotation.SuppressLint
import androidx.core.content.edit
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
class WatchNextRemoved(context: Context) {
    private val kept = context.getSharedPreferences("watch_next_removed", Context.MODE_PRIVATE)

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
 * Told by the system that the viewer took a title out of its row: it is taken
 * out of the provider too, and put back only once it is watched further.
 */
@SuppressLint("RestrictedApi")
class WatchNextTakenOut : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != TvContractCompat.ACTION_WATCH_NEXT_PROGRAM_BROWSABLE_DISABLED) {
            return
        }
        val id = intent.getLongExtra(TvContractCompat.EXTRA_WATCH_NEXT_PROGRAM_ID, -1)
        if (id < 0) {
            return
        }
        val pending = goAsync()
        CoroutineScope(Dispatchers.IO).launch {
            try {
                takeOut(context.applicationContext, id)
            } finally {
                pending.finish()
            }
        }
    }

    private fun takeOut(context: Context, id: Long) {
        val uri = TvContractCompat.buildWatchNextProgramUri(id)
        val program = context.contentResolver.query(uri, WatchNextProgram.PROJECTION, null, null, null)
            ?.use { if (it.moveToFirst()) WatchNextProgram.fromCursor(it) else null }
        program?.internalProviderId?.let {
            WatchNextRemoved(context).remember(it, WatchNextRemoved.stood(program.watchNextType, program.lastPlaybackPositionMillis.toLong()))
        }
        context.contentResolver.delete(uri, null, null)
    }
}
