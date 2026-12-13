package dev.hobel.alarms

import android.content.Context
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
}
