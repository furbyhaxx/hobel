package dev.hobel

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.os.Handler
import android.os.Looper
import java.util.concurrent.FutureTask

/** Runs framework-scheduled Rust jobs on a worker without creating a HobelView. */
class HobelJobService : JobService() {
    private val running = mutableMapOf<Int, FutureTask<Unit>>()
    private val mainHandler = Handler(Looper.getMainLooper())

    override fun onStartJob(params: JobParameters): Boolean {
        attach(this)
        try {
            @Suppress("DEPRECATION")
            val info = packageManager.getServiceInfo(ComponentName(this, HobelJobService::class.java), PackageManager.GET_META_DATA)
            val library = info.metaData?.getString(HobelActivity.META_LIB_NAME) ?: HobelActivity.DEFAULT_LIB_NAME
            System.loadLibrary(library)
            nativeBootstrap()
        } catch (_: LinkageError) {
            return false
        } catch (_: PackageManager.NameNotFoundException) {
            return false
        }
        val id = params.jobId
        running.remove(id)?.cancel(true)
        lateinit var job: FutureTask<Unit>
        job = FutureTask {
            val completed = nativeRun(id)
            mainHandler.post {
                if (running[id] === job) {
                    running.remove(id)
                    jobFinished(params, !completed)
                }
            }
        }
        running[id] = job
        Thread(job, "hobel-background-$id").start()
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean {
        running.remove(params.jobId)?.cancel(true)
        return true
    }

    override fun onDestroy() {
        running.values.forEach { it.cancel(true) }
        running.clear()
        super.onDestroy()
    }

    companion object {
        @Volatile private var app: Context? = null

        internal fun attach(context: Context) {
            app = context.applicationContext
            HobelRequests.attach(context)
        }

        @JvmStatic private external fun nativeBootstrap()
        @JvmStatic private external fun nativeRun(id: Int): Boolean

        @JvmStatic fun schedule(id: Int, intervalMs: Long, network: Int, charging: Boolean, persisted: Boolean): Int =
            withScheduler { scheduler, component ->
                val job = JobInfo.Builder(id, component)
                    .setPeriodic(intervalMs)
                    .setRequiredNetworkType(when (network) {
                        1 -> JobInfo.NETWORK_TYPE_ANY
                        2 -> JobInfo.NETWORK_TYPE_UNMETERED
                        else -> JobInfo.NETWORK_TYPE_NONE
                    })
                    .setRequiresCharging(charging)
                    .setPersisted(persisted)
                    .build()
                if (scheduler.schedule(job) == JobScheduler.RESULT_SUCCESS) 0 else 2
            }

        @JvmStatic fun cancel(id: Int): Int = withScheduler { scheduler, _ -> scheduler.cancel(id); 0 }

        private fun withScheduler(call: (JobScheduler, ComponentName) -> Int): Int {
            val context = app ?: return 1
            val scheduler = context.getSystemService(JobScheduler::class.java) ?: return 1
            val component = ComponentName(context, HobelJobService::class.java)
            return try {
                @Suppress("DEPRECATION")
                context.packageManager.getServiceInfo(component, 0)
                call(scheduler, component)
            } catch (_: PackageManager.NameNotFoundException) {
                1
            } catch (_: RuntimeException) {
                2
            }
        }
    }
}
