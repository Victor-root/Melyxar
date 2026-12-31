package app.melyxar.notes

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

private const val JOB = 1

/** How often a phone asks, the shortest Android allows, and how much before
 *  the end of each round it may: as little as it allows too, the rounds
 *  otherwise falling far apart. */
private val EVERY_MS = TimeUnit.MINUTES.toMillis(15)
private val WITHIN_MS = TimeUnit.MINUTES.toMillis(5)

/**
 * Asks the server what the account was told, on a phone whose application is
 * closed: nothing can be pushed to it without a service of the phone's maker.
 * A television has its own line open instead.
 *
 * Left to the system's own scheduler, which holds to the end of each round,
 * where WorkManager lets it run up to eleven minutes late.
 */
class NotesJob : JobService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onStartJob(asked: JobParameters): Boolean {
        scope.launch {
            Announcer.check(applicationContext)
            jobFinished(asked, false)
        }
        return true
    }

    /** Out of time or of network: the next round asks. */
    override fun onStopJob(asked: JobParameters): Boolean {
        scope.cancel()
        return false
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    companion object {
        /** Has it asked from now on, the phone started again included, or no
         *  more. A round under way is left to run its course. */
        fun keepAsking(context: Context, wanted: Boolean) {
            val jobs = context.getSystemService(JobScheduler::class.java)
            if (!wanted) {
                jobs.cancel(JOB)
            } else if (jobs.getPendingJob(JOB) == null) {
                jobs.schedule(
                    JobInfo.Builder(JOB, ComponentName(context, NotesJob::class.java))
                        .setPeriodic(EVERY_MS, WITHIN_MS)
                        .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                        .setPersisted(true)
                        .build(),
                )
            }
        }
    }
}
