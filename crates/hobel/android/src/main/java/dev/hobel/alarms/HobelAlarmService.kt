package dev.hobel.alarms

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import dev.hobel.HobelRequests
import java.util.concurrent.FutureTask
import java.util.concurrent.TimeUnit

/** Foreground owner for active, app-scheduled wake-up alarms. */
class HobelAlarmService : Service() {
    private val main = Handler(Looper.getMainLooper())
    private var wake: PowerManager.WakeLock? = null
    private var refreshPending = false
    private var dirty = false
    private val output = HobelAlarmOwnership { ring ->
        stopPreviewOnMain()
        HobelAlarmOutput(this, ring.tone, ring.vibrate) { event ->
            HobelRequests.enqueue("alarms") { HobelAlarms.event(applicationContext, ring.token, event) }
        }
    }
    private val timeout = Runnable { refresh() }

    override fun onCreate() {
        super.onCreate()
        current = this
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val token = intent?.getStringExtra("token")
        try {
            channel(this)
            val notice = notification(this, null, 0, flags and START_FLAG_REDELIVERY == 0)
            if (Build.VERSION.SDK_INT >= 34) {
                startForeground(NOTICE_ID, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_SYSTEM_EXEMPTED)
            } else startForeground(NOTICE_ID, notice)
        } catch (_: RuntimeException) {
            if (token != null) HobelRequests.enqueue("alarms") {
                HobelAlarms.event(applicationContext, token, "failed")
            }
            stopSelf(startId)
            return START_NOT_STICKY
        }
        refresh()
        return START_REDELIVER_INTENT
    }

    private fun refresh() {
        if (refreshPending) {
            dirty = true
            return
        }
        refreshPending = true
        if (!HobelRequests.enqueue("alarms") {
            val snapshot = try {
                AlarmEngine(applicationContext, clocksOnly = true).active(ready = true)
            } catch (error: Exception) {
                android.util.Log.e("Hobel", "Alarm state unavailable: ${error.javaClass.simpleName}")
                emptyList()
            }
            main.post {
                if (current !== this) return@post
                refreshPending = false
                if (dirty || snapshot.any { it.deadline <= SystemClock.elapsedRealtime() }) {
                    dirty = false
                    refresh()
                } else apply(snapshot)
            }
        }) {
            refreshPending = false
            output.clear()
            releaseWake()
            stopSelf()
        }
    }

    private fun apply(rings: List<Ring>) {
        main.removeCallbacks(timeout)
        val owner = rings.firstOrNull()
        try {
            output.update(owner)
        } catch (_: RuntimeException) {
            if (owner != null) HobelRequests.enqueue("alarms") {
                HobelAlarms.event(applicationContext, owner.token, "failed")
            }
        }
        releaseWake()
        if (owner == null) {
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
        } else {
            val duration = (rings.maxOf { it.deadline } - SystemClock.elapsedRealtime()).coerceAtLeast(1)
            try {
                wake = getSystemService(PowerManager::class.java)
                    .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "$packageName:alarm").also { it.acquire(duration) }
                getSystemService(NotificationManager::class.java).notify(NOTICE_ID, notification(this, owner, rings.size - 1, true))
            } catch (_: RuntimeException) {
                HobelRequests.enqueue("alarms") { HobelAlarms.event(applicationContext, owner.token, "failed") }
                output.clear()
                releaseWake()
                stopSelf()
                return
            }
            val delay = (rings.minOf { it.deadline } - SystemClock.elapsedRealtime()).coerceAtLeast(1)
            main.postDelayed(timeout, delay)
        }
        HobelAlarmActivity.changed()
        HobelRequests.alarmChanged()
    }

    private fun releaseWake() {
        wake?.let { if (it.isHeld) it.release() }
        wake = null
    }

    override fun onDestroy() {
        if (current === this) current = null
        main.removeCallbacks(timeout)
        output.clear()
        releaseWake()
        HobelAlarmActivity.changed()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    companion object {
        private const val CHANNEL = "hobel_alarm_ringing"
        private const val MISSED_CHANNEL = "hobel_alarm_missed"
        private const val NOTICE_ID = 0x484f4101
        private const val MISSED_ID = 0x484f4102
        private val main = Handler(Looper.getMainLooper())
        @Volatile private var current: HobelAlarmService? = null
        private var preview: HobelAlarmOutput? = null
        private var previewGeneration = 0L

        /** Refreshes an existing service without starting a new foreground service. */
        @JvmStatic fun changed(context: Context) {
            main.post {
                current?.refresh()
                HobelAlarmActivity.changed()
            }
        }

        /** Whether Android permits visible alarm notifications on the alarm channel. */
        @JvmStatic fun allowed(context: Context): Boolean = try {
            channel(context)
            val manager = context.getSystemService(NotificationManager::class.java)
            manager.areNotificationsEnabled() && manager.getNotificationChannel(CHANNEL).importance != NotificationManager.IMPORTANCE_NONE
        } catch (_: RuntimeException) { false }

        /** Starts a temporary local tone preview, unless an alarm is currently ringing. */
        @JvmStatic fun preview(context: Context, tone: String): Boolean = onMain {
            if (current != null) false else {
                stopPreviewOnMain()
                val generation = previewGeneration
                if (tone != "silent") preview = HobelAlarmOutput(context.applicationContext, tone, false) { event ->
                    if (event == "focus_lost" || event == "audio_failed") main.post {
                        if (previewGeneration == generation) stopPreviewOnMain()
                    }
                }
                main.postDelayed({ if (previewGeneration == generation) stopPreviewOnMain() }, 10_000)
                true
            }
        }

        /** Stops any tone preview. */
        @JvmStatic fun stopPreview() { onMain { stopPreviewOnMain(); true } }

        private fun stopPreviewOnMain() { previewGeneration++; preview?.close(); preview = null }

        private fun onMain(block: () -> Boolean): Boolean {
            if (Looper.myLooper() == Looper.getMainLooper()) return block()
            val task = FutureTask(block)
            main.post(task)
            return try { task.get(2, TimeUnit.SECONDS) } catch (_: Exception) { task.cancel(false); false }
        }

        /** Posts a generic missed-alarm notice for a terminal occurrence. */
        @JvmStatic fun missed(context: Context, token: String) {
            try {
                val manager = context.getSystemService(NotificationManager::class.java)
                manager.createNotificationChannel(NotificationChannel(MISSED_CHANNEL,
                    HobelAlarmResources.text(context, "hobel_alarm_missed_channel"), NotificationManager.IMPORTANCE_DEFAULT))
                val icon = HobelAlarmResources.id(context, "drawable", "hobel_alarm_icon")
                val notice = Notification.Builder(context, MISSED_CHANNEL).setSmallIcon(icon)
                    .setContentTitle(HobelAlarmResources.text(context, "hobel_alarm_missed"))
                    .setAutoCancel(true).setCategory(Notification.CATEGORY_ALARM).build()
                manager.notify(token, MISSED_ID, notice)
            } catch (_: RuntimeException) { }
        }

        private fun channel(context: Context) {
            val channel = NotificationChannel(CHANNEL, HobelAlarmResources.text(context, "hobel_alarm_channel"), NotificationManager.IMPORTANCE_HIGH)
            channel.setSound(null, null)
            channel.enableVibration(false)
            channel.lockscreenVisibility = Notification.VISIBILITY_PUBLIC
            context.getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        }

        private fun control(context: Context, token: String, action: String): PendingIntent {
            val intent = Intent(context, HobelAlarmControlReceiver::class.java).setAction(action)
                .setData(Uri.fromParts("hobel-alarm-control", token, null))
            return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        }

        private fun notification(context: Context, ring: Ring?, others: Int, present: Boolean): Notification {
            val open = PendingIntent.getActivity(context, 0, Intent(context, HobelAlarmActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
            val icon = HobelAlarmResources.id(context, "drawable", "hobel_alarm_icon")
            val builder = Notification.Builder(context, CHANNEL).setSmallIcon(icon)
                .setContentTitle(HobelAlarmResources.text(context, "hobel_alarm_title"))
                .setCategory(Notification.CATEGORY_ALARM).setVisibility(Notification.VISIBILITY_PUBLIC)
                .setOngoing(true).setOnlyAlertOnce(true).setContentIntent(open)
            if (Build.VERSION.SDK_INT >= 31) builder.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
            @Suppress("DEPRECATION")
            val metadata = context.packageManager.getApplicationInfo(context.packageName, PackageManager.GET_META_DATA).metaData
            val optedIn = metadata?.getBoolean("dev.hobel.full_screen_alarms", false) == true
            val canFullScreen = optedIn && (Build.VERSION.SDK_INT < 34 || context.getSystemService(NotificationManager::class.java).canUseFullScreenIntent())
            if (present && canFullScreen) builder.setFullScreenIntent(open, true)
            if (ring != null) {
                builder.setContentText(if (others > 0) HobelAlarmResources.text(context, "hobel_alarm_others", others) else HobelAlarmResources.text(context, "hobel_alarm_ringing"))
                builder.addAction(Notification.Action.Builder(null, HobelAlarmResources.text(context, "hobel_alarm_snooze", ring.snoozeMinutes), control(context, ring.token, "snooze")).build())
                builder.addAction(Notification.Action.Builder(null, HobelAlarmResources.text(context, "hobel_alarm_dismiss"), control(context, ring.token, "dismiss")).build())
            }
            return builder.build()
        }
    }
}
