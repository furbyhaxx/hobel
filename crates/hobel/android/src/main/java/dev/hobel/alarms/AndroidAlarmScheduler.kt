package dev.hobel.alarms

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.ComponentName
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import org.json.JSONObject

internal class AndroidAlarmScheduler(private val context: Context) {
    private val manager = context.getSystemService(AlarmManager::class.java)
        ?: error("AlarmManager unavailable")

    fun exactAllowed(): Boolean = Build.VERSION.SDK_INT < 31 || manager.canScheduleExactAlarms()

    fun register(key: String, registration: JSONObject, clock: Boolean, timing: String) {
        if ((clock || timing == "Exact" || timing == "ExactWhileIdle") && !exactAllowed()) {
            throw SecurityException("exact alarm access denied")
        }
        val operation = operation(registration.getString("token"), PendingIntent.FLAG_UPDATE_CURRENT)!!
        val wall = registration.getLong("wall")
        if (clock) {
            val query = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).setPackage(context.packageName)
            @Suppress("DEPRECATION")
            val launcher = context.packageManager.queryIntentActivities(query,
                PackageManager.MATCH_DIRECT_BOOT_AWARE or PackageManager.MATCH_DIRECT_BOOT_UNAWARE)
                .firstOrNull()?.activityInfo ?: error("launcher activity unavailable")
            val showIntent = Intent(Intent.ACTION_VIEW)
                .setComponent(ComponentName(context.packageName, launcher.name))
                .setData(Uri.Builder().scheme("hobel-alarm").authority("show").appendPath(key).build())
            showIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
            val show = PendingIntent.getActivity(context, 0, showIntent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            manager.setAlarmClock(AlarmManager.AlarmClockInfo(wall, show), operation)
            return
        }
        val elapsed = registration.optLong("elapsed", -1)
        val sameBoot = registration.optString("boot") == AlarmPlatform.boot(context)
        val type = if (elapsed >= 0 && sameBoot) AlarmManager.ELAPSED_REALTIME_WAKEUP else AlarmManager.RTC_WAKEUP
        val due = if (type == AlarmManager.ELAPSED_REALTIME_WAKEUP) elapsed else wall
        when (timing) {
            "Flexible" -> manager.set(type, due, operation)
            "WhileIdle" -> manager.setAndAllowWhileIdle(type, due, operation)
            "Exact" -> manager.setExact(type, due, operation)
            "ExactWhileIdle" -> manager.setExactAndAllowWhileIdle(type, due, operation)
            else -> throw IllegalArgumentException("invalid timing")
        }
    }

    fun cancel(registration: JSONObject?) {
        if (registration == null) return
        val operation = operation(registration.getString("token"), PendingIntent.FLAG_NO_CREATE) ?: return
        manager.cancel(operation)
        operation.cancel()
    }

    private fun operation(token: String, flags: Int): PendingIntent? {
        val intent = Intent(context, HobelAlarmReceiver::class.java)
            .setAction("dev.hobel.alarm.FIRE")
            .setData(Uri.fromParts("hobel-alarm-fire", token, null))
        return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_IMMUTABLE or flags)
    }
}
