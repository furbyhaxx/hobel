package dev.hobel.alarms

import android.app.Activity
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import dev.hobel.HobelRequests
import org.json.JSONObject

internal data class Ring(val token: String, val due: Long, val deadline: Long, val tone: String, val vibrate: Boolean, val snoozeMinutes: Int)

/** Context-only alarm operations; calls are serialized by the alarms worker. */
object HobelAlarms {
    fun request(context: Context, activity: Activity?, request: JSONObject): JSONObject = try {
        val op = request.getString("op")
        if (!capability(context, "alarms") && !capability(context, "alarm_clock")) throw AlarmFailure("Unsupported")
        val engine = AlarmEngine(context.applicationContext)
        when (op) {
            "arm", "schedule" -> {
                val clock = op == "arm"
                if (!capability(context, if (clock) "alarm_clock" else "alarms")) throw AlarmFailure("Unsupported")
                if (!clock && request.optString("timing").startsWith("Exact") && !capability(context, "exact_alarms")) throw AlarmFailure("Unsupported")
                JSONObject().put("entry", engine.arm(request, clock))
            }
            "list" -> JSONObject().put("entries", engine.list())
            "set_enabled" -> JSONObject().put("entry", engine.enabled(request.getString("id"), request.getBoolean("enabled")))
            "cancel" -> { engine.cancel(request.getString("id")); JSONObject() }
            "snooze", "dismiss" -> {
                val token = request.getString("occurrence")
                if (op == "snooze" && engine.active().none { it.token == token }) throw AlarmFailure("Stale")
                if (op == "snooze" && !engine.exactAllowed()) throw AlarmFailure("ExactAccessRequired")
                if (!engine.event(token, op)) throw AlarmFailure(if (op == "snooze") "Failed" else "Stale")
                JSONObject()
            }
            "next" -> JSONObject().put("next", engine.next(request))
            "exact_access" -> JSONObject().put("allowed", (capability(context, "exact_alarms") || capability(context, "alarm_clock")) && engine.exactAllowed())
            "full_screen_access" -> JSONObject().put("allowed", fullScreenAllowed(context))
            "open_exact_settings" -> {
                if (!capability(context, "exact_alarms") && !capability(context, "alarm_clock")) throw AlarmFailure("Unsupported")
                if (Build.VERSION.SDK_INT < 31) JSONObject()
                else settings(activity, Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM)
            }
            "open_full_screen_settings" -> {
                if (!capability(context, "full_screen_alarms")) throw AlarmFailure("Unsupported")
                if (Build.VERSION.SDK_INT < 34) JSONObject()
                else settings(activity, Settings.ACTION_MANAGE_APP_USE_FULL_SCREEN_INTENT)
            }
            "preview" -> {
                if (!capability(context, "alarm_clock")) throw AlarmFailure("Unsupported")
                val tone = request.getString("tone")
                HobelRequests.foreground(activity) { owner ->
                    if (HobelAlarmService.preview(owner, tone)) JSONObject()
                    else JSONObject().put("error", "Failed").put("message", "preview failed")
                }
            }
            "stop_preview" -> { HobelAlarmService.stopPreview(); JSONObject() }
            else -> throw AlarmFailure("Unsupported")
        }
    } catch (error: AlarmFailure) {
        JSONObject().put("error", error.code).put("message", error.message ?: error.code)
    } catch (error: SecurityException) {
        JSONObject().put("error", "ExactAccessRequired").put("message", error.message ?: "access denied")
    } catch (error: IllegalArgumentException) {
        JSONObject().put("error", "Invalid").put("message", error.message ?: "invalid alarm")
    } catch (error: ArithmeticException) {
        JSONObject().put("error", "Invalid").put("message", "alarm time overflow")
    } catch (error: Exception) {
        JSONObject().put("error", "Failed").put("message", error.message ?: "alarm operation failed")
    }

    internal fun active(context: Context): List<Ring> = try { AlarmEngine(context, clocksOnly = true).active() } catch (error: Exception) {
        android.util.Log.e("Hobel", "could not read active alarms", error)
        emptyList()
    }
    internal fun event(context: Context, token: String, event: String): Boolean = try { AlarmEngine(context, clocksOnly = true).event(token, event) } catch (error: Exception) {
        android.util.Log.e("Hobel", "alarm event failed", error)
        false
    }
    internal fun fire(context: Context, token: String) { AlarmEngine(context).fire(token) }
    internal const val CONTINUE = "dev.hobel.alarm.CONTINUE"
    internal fun continueRecovery(context: Context, reason: String, keys: ArrayList<String>?) {
        context.sendBroadcast(Intent(context, HobelAlarmBootReceiver::class.java).setAction(CONTINUE)
            .putExtra("reason", reason).putStringArrayListExtra("keys", keys))
    }
    internal fun recover(context: Context, reason: String, keys: Set<String>? = null) {
        AlarmEngine(context).reconcile(reason, keys)
    }
    fun resume(context: Context) {
        try {
            if (!capability(context, "alarms") && !capability(context, "alarm_clock")) return
            recover(context, "foreground")
            val ring = AlarmEngine(context).active().firstOrNull() ?: return
            try {
                context.startForegroundService(Intent(context, HobelAlarmService::class.java).putExtra("token", ring.token))
            } catch (error: Exception) {
                event(context, ring.token, "failed")
                throw error
            }
        } catch (error: Exception) {
            android.util.Log.e("Hobel", "alarm foreground reconciliation failed", error)
        }
    }

    private fun capability(context: Context, name: String): Boolean {
        @Suppress("DEPRECATION")
        val info = context.packageManager.getApplicationInfo(context.packageName, PackageManager.GET_META_DATA)
        return info.metaData?.getBoolean("dev.hobel.$name", false) == true
    }

    private fun fullScreenAllowed(context: Context): Boolean {
        if (!capability(context, "full_screen_alarms")) return false
        return Build.VERSION.SDK_INT < 34 || context.getSystemService(NotificationManager::class.java).canUseFullScreenIntent()
    }

    private fun settings(activity: Activity?, action: String): JSONObject = HobelRequests.foreground(activity) { owner ->
        owner.startActivity(Intent(action, Uri.parse("package:${owner.packageName}")))
        JSONObject()
    }
}
