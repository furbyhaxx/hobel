package dev.hobel.alarms

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.PowerManager
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.widget.Toast
import dev.hobel.HobelRequests

private fun BroadcastReceiver.dispatch(context: Context, work: () -> Unit) {
    val pending = goAsync()
    val lock = try {
        context.getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "hobel:alarm-receiver").apply { acquire(10_000) }
    } catch (error: Exception) {
        Log.e("Hobel", "alarm wake lock unavailable", error)
        null
    }
    if (!HobelRequests.enqueue("alarms") {
        try { work() } catch (error: Exception) { Log.e("Hobel", "alarm receiver failed", error) }
        finally { if (lock?.isHeld == true) lock.release(); pending.finish() }
    }) {
        if (lock?.isHeld == true) lock.release()
        pending.finish()
        Log.e("Hobel", "alarm worker is full")
    }
}

/** Receives only opaque, immutable scheduler tokens. */
class HobelAlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != "dev.hobel.alarm.FIRE" || intent.data?.scheme != "hobel-alarm-fire") return
        val token = intent.data?.schemeSpecificPart ?: return
        dispatch(context) { HobelAlarms.fire(context.applicationContext, token) }
    }
}

/** Restores registrations without starting playback from a boot broadcast. */
class HobelAlarmBootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val reason = when (intent.action) {
            Intent.ACTION_LOCKED_BOOT_COMPLETED, Intent.ACTION_BOOT_COMPLETED -> "boot"
            Intent.ACTION_MY_PACKAGE_REPLACED -> "package"
            Intent.ACTION_TIME_CHANGED -> "time"
            Intent.ACTION_TIMEZONE_CHANGED -> "zone"
            "android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED" -> "grant"
            else -> return
        }
        dispatch(context) { HobelAlarms.recover(context.applicationContext, reason) }
    }
}

/** Applies snooze and dismissal only to the occurrence in the control URI. */
class HobelAlarmControlReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val event = intent.action?.takeIf { it == "snooze" || it == "dismiss" } ?: return
        if (intent.data?.scheme != "hobel-alarm-control") return
        val token = intent.data?.schemeSpecificPart ?: return
        dispatch(context) {
            val app = context.applicationContext
            if (!HobelAlarms.event(app, token, event) && event == "snooze") {
                Handler(Looper.getMainLooper()).post {
                    val id = app.resources.getIdentifier("hobel_alarm_snooze_failed", "string", app.packageName)
                    Toast.makeText(app, if (id == 0) "Could not snooze alarm" else app.getString(id), Toast.LENGTH_LONG).show()
                }
            }
        }
    }
}
