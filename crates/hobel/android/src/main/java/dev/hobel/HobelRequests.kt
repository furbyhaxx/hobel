package dev.hobel

import android.app.Activity
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import dev.hobel.alarms.HobelAlarmService
import dev.hobel.alarms.HobelAlarms
import java.lang.ref.WeakReference
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.FutureTask
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import org.json.JSONObject

/** Bounded, ordered dispatch shared by JNI calls and cold Android components. */
internal object HobelRequests {
    @Volatile private var app: Context? = null
    @Volatile private var resumed = WeakReference<Activity>(null)
    private val main = Handler(Looper.getMainLooper())
    private val workers = listOf("shortcuts", "widgets", "alarms").associateWith { feature ->
        // Android can deliver all 128 active definitions in one batch.
        val capacity = if (feature == "alarms") 257 else 64
        ThreadPoolExecutor(1, 1, 30L, TimeUnit.SECONDS, ArrayBlockingQueue(capacity),
            { work -> Thread(work, "hobel-$feature") }).apply { allowCoreThreadTimeOut(true) }
    }

    fun attach(context: Context) { app = context.applicationContext }

    fun resume(context: Context) {
        resumed = WeakReference(context as? Activity)
        val application = context.applicationContext
        enqueue("shortcuts") { HobelAppShortcuts.resume(application) }
        enqueue("alarms") { HobelAlarms.resume(application) }
    }

    fun pause(context: Context) {
        if (resumed.get() === context) {
            resumed.clear()
            HobelAlarmService.stopPreview()
        }
    }

    fun enqueue(feature: String, task: () -> Unit): Boolean {
        val worker = workers.getValue(feature)
        return synchronized(worker) {
            if (worker.queue.remainingCapacity() <= (if (feature == "alarms") 1 else 0)) false
            else { worker.execute(task); true }
        }
    }

    // Keep one queue slot for a single reconciliation after a burst of rejected broadcasts.
    fun recoverOverflow(context: Context) {
        val worker = workers.getValue("alarms")
        synchronized(worker) {
            if (worker.queue.remainingCapacity() > 0) worker.execute {
                HobelAlarms.continueRecovery(context, "overflow", null)
            }
        }
    }

    fun foreground(activity: Activity?, block: (Activity) -> JSONObject): JSONObject {
        fun busy() = JSONObject().put("error", "Busy")
        if (activity == null) return busy()
        val task = FutureTask {
            if (resumed.get() !== activity || activity.isFinishing || activity.isDestroyed) busy()
            else block(activity)
        }
        if (Looper.myLooper() == Looper.getMainLooper()) task.run() else if (!main.post(task)) return busy()
        return try {
            task.get(5, TimeUnit.SECONDS)
        } catch (_: TimeoutException) {
            task.cancel(false)
            busy()
        } catch (e: java.util.concurrent.ExecutionException) {
            throw e.cause ?: e
        }
    }

    private class Publish(val ticket: Long, val task: () -> Unit) : Runnable {
        override fun run() = task()
    }

    @JvmStatic private fun submit(ticket: Long, feature: String, payload: String, replace: Boolean): Boolean {
        val context = app
        if (context == null) {
            nativeReply(ticket, 1, null)
            return true
        }
        val task = {
            val response = try {
                val input = JSONObject(payload)
                val owner = resumed.get()
                when (feature) {
                    "shortcuts" -> HobelAppShortcuts.request(context, owner, input)
                    "widgets" -> HobelHomeWidgets.request(context, owner, input)
                    "alarms" -> HobelAlarms.request(context, owner, input)
                    else -> JSONObject().put("error", "Unsupported")
                }.toString()
            } catch (error: Exception) {
                Log.e("Hobel", "$feature request failed: ${error.javaClass.simpleName}")
                null
            }
            nativeReply(ticket, if (response == null) 3 else 0, response)
        }
        val worker = workers.getValue(feature)
        // Leave room for cold receivers, ring deadlines and lock-screen commands.
        if (!replace) return synchronized(worker) {
            worker.queue.size < 48 && enqueue(feature, task)
        }
        val removed = synchronized(worker) {
            val previous = worker.queue.firstOrNull { it is Publish } as? Publish
            val removed = previous?.takeIf { worker.remove(it) }
            try {
                worker.execute(Publish(ticket, task))
            } catch (_: RejectedExecutionException) {
                removed?.let { nativeReply(it.ticket, 2, null) }
                return false
            }
            removed
        }
        removed?.let { nativeReply(it.ticket, 2, null) }
        return true
    }

    fun alarmChanged() {
        // Direct Boot and service-only processes must never load the Rust application.
        if (resumed.get() != null) nativeAlarmChanged()
    }

    @JvmStatic private external fun nativeAlarmChanged()
    @JvmStatic private external fun nativeReply(ticket: Long, status: Int, data: String?)
}
