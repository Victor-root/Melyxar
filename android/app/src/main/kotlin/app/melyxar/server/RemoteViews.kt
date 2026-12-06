package app.melyxar.server

import kotlinx.serialization.Serializable

/** Another device of the account that can be steered, and what plays on it,
 *  as the server tells it. */
@Serializable
data class SteerableDevice(
    val device: String,
    /** The line its browser signed in with, or the television's own. */
    val name: String,
    /** The browser its page found, when it could tell better than the line. */
    val browser: String? = null,
    val playing: SteeredPlaying? = null,
    /** The queue of its music, as it said. */
    val queue: DeviceQueue? = null,
)

/** What plays on a device a remote steers. */
@Serializable
data class SteeredPlaying(
    val workId: String,
    val title: String,
    val kind: String,
    val series: String? = null,
    val season: Int? = null,
    val episode: Int? = null,
    val artist: String? = null,
    /** Where it had got to when the server sent this. */
    val positionSeconds: Double,
    val durationSeconds: Double? = null,
    val paused: Boolean = false,
)

/** The queue of the music of a device, in the order it plays. */
@Serializable
data class DeviceQueue(val songs: List<Song>, val at: Int)
