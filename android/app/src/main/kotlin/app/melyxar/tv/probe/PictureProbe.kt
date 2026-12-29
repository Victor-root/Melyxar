package app.melyxar.tv.probe

import android.os.SystemClock
import coil3.EventListener
import coil3.decode.DataSource
import coil3.request.ErrorResult
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import java.util.concurrent.ConcurrentHashMap

/** Counts for the journal the pictures the screens ask for, and how long
 *  each took. */
object PictureProbe : EventListener() {
    private val started = ConcurrentHashMap<ImageRequest, Long>()

    override fun onStart(request: ImageRequest) {
        if (Probe.isListening) started[request] = SystemClock.uptimeMillis()
    }

    override fun onSuccess(request: ImageRequest, result: SuccessResult) {
        started.remove(request)?.let { Probe.pictureShown(result.dataSource == DataSource.MEMORY_CACHE, SystemClock.uptimeMillis() - it) }
    }

    override fun onError(request: ImageRequest, result: ErrorResult) {
        started.remove(request)?.let { Probe.say { "a picture failed after ${SystemClock.uptimeMillis() - it}ms" } }
    }

    /** A picture no longer wanted, the screen asking for it gone: forgotten
     *  too, or every one asked for and left was held for good. */
    override fun onCancel(request: ImageRequest) {
        started.remove(request)
    }
}
