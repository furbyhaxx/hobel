package dev.hobel.alarms

import android.content.Context
import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.os.Build
import android.os.SystemClock
import android.provider.Settings
import java.time.ZoneId
import java.util.UUID

internal object AlarmPlatform {
    private val unknownBoot = UUID.randomUUID().toString()
    fun boot(context: Context): String {
        val count = Settings.Global.getInt(context.contentResolver, Settings.Global.BOOT_COUNT, -1)
        return if (count < 0) unknownBoot else count.toString()
    }
    fun now(context: Context) = AlarmTimePoint(System.currentTimeMillis(), SystemClock.elapsedRealtime(), boot(context))
    fun zone(): ZoneId = ZoneId.systemDefault()

    // A foreground-service stop from Active apps kills the process without onDestroy.
    fun lastUserStop(context: Context): Long {
        if (Build.VERSION.SDK_INT < 30) return -1
        return context.getSystemService(ActivityManager::class.java)
            .getHistoricalProcessExitReasons(context.packageName, 0, 8)
            .firstOrNull { it.reason == ApplicationExitInfo.REASON_USER_REQUESTED }?.timestamp ?: -1
    }
}
