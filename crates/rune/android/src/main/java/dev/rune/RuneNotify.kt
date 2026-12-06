package dev.rune

import android.Manifest
import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.drawable.Icon
import android.media.AudioAttributes
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import java.lang.ref.WeakReference

/** Notification bridge used by RuneActivity and by hosts embedding a RuneView. */
object RuneNotify {
    private const val REQUEST_CODE = 0x524e
    private const val UNAVAILABLE = 0
    private const val DENIED = 1
    private const val ALLOWED = 2
    private const val CLICK = "dev.rune.action.NOTIFICATION"
    private const val PAYLOAD = "dev.rune.notification.info"
    private const val ID = "dev.rune.notification.id"
    private const val ACTION = "dev.rune.notification.action"
    private const val ICON_METADATA = "dev.rune.notification_icon"

    private class Host(val context: Context) {
        val manager: NotificationManager? = context.getSystemService(NotificationManager::class.java)
        val launcher by lazy { context.packageManager.getLaunchIntentForPackage(context.packageName)?.component }
        val label by lazy { context.applicationInfo.loadLabel(context.packageManager) }
        val icon by lazy {
            @Suppress("DEPRECATION")
            val app = context.packageManager.getApplicationInfo(context.packageName, PackageManager.GET_META_DATA)
            val notificationIcon = app.metaData?.getInt(ICON_METADATA) ?: 0
            when {
                notificationIcon != 0 -> notificationIcon
                app.icon != 0 -> app.icon
                else -> android.R.drawable.ic_dialog_info
            }
        }
    }

    private sealed interface PermissionRequest {
        data object Idle : PermissionRequest
        data class Waiting(val owner: Activity, val ticket: Long) : PermissionRequest
    }

    @Volatile private var host: Host? = null
    private var activity = WeakReference<Activity>(null)
    private var request: PermissionRequest = PermissionRequest.Idle
    private val main = Handler(Looper.getMainLooper())

    /** Called on the main thread before the Rust app starts. RuneView does this automatically. */
    fun attach(context: Context) {
        if (host == null) host = Host(context.applicationContext)
        if (context is Activity) activity = WeakReference(context)
    }

    /** Called on the main thread when the host Activity is destroyed. */
    fun detach(owner: Activity) {
        if (activity.get() === owner) activity.clear()
        finishRequest(owner, UNAVAILABLE)
    }

    /** Delivers and consumes only Rune's notification intents, not ACTION_VIEW deep links. */
    fun deliver(intent: Intent?) {
        if (intent?.action != CLICK) return
        val id: String
        val action: String?
        val info: Array<String>
        try {
            id = intent.getStringExtra(ID) ?: return
            action = intent.getStringExtra(ACTION)
            info = intent.getStringArrayExtra(PAYLOAD) ?: return
        } catch (_: android.os.BadParcelableException) {
            return
        }
        intent.removeExtra(ID)
        intent.removeExtra(ACTION)
        intent.removeExtra(PAYLOAD)
        nativeClick(id, action, info)
    }

    /** Forwards Activity.onRequestPermissionsResult; only Rune's request code is handled. */
    fun permissionResult(owner: Activity, requestCode: Int) {
        if (requestCode == REQUEST_CODE) finishRequest(owner, permission())
    }

    private fun finishRequest(owner: Activity, status: Int) {
        val waiting = request as? PermissionRequest.Waiting ?: return
        if (waiting.owner !== owner) return
        request = PermissionRequest.Idle
        nativePermissionResult(waiting.ticket, status)
    }

    @JvmStatic private fun available(): Boolean = host?.manager != null

    @JvmStatic private fun permission(): Int {
        val host = host ?: return UNAVAILABLE
        val manager = host.manager ?: return UNAVAILABLE
        if (Build.VERSION.SDK_INT >= 33 &&
            host.context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) return DENIED
        return if (manager.areNotificationsEnabled()) ALLOWED else DENIED
    }

    @Suppress("DEPRECATION")
    @JvmStatic private fun requestPermission(ticket: Long): Boolean = main.post {
        val status = permission()
        val owner = activity.get()
        when {
            status != DENIED || Build.VERSION.SDK_INT < 33 -> nativePermissionResult(ticket, status)
            owner == null || owner.isFinishing || owner.isDestroyed -> nativePermissionResult(ticket, UNAVAILABLE)
            owner.applicationInfo.targetSdkVersion < 33 -> nativePermissionResult(ticket, status)
            else -> {
                request = PermissionRequest.Waiting(owner, ticket)
                try {
                    owner.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQUEST_CODE)
                } catch (_: IllegalStateException) {
                    finishRequest(owner, UNAVAILABLE)
                } catch (_: SecurityException) {
                    finishRequest(owner, DENIED)
                }
            }
        }
    }

    @JvmStatic private fun post(
        tag: String,
        id: Int,
        title: String,
        body: String,
        sound: Boolean,
        channelId: String,
        channelName: String?,
        info: Array<String>,
        bodyKey: String,
        buttons: Array<String>,
    ): Boolean {
        val host = host ?: return false
        val context = host.context
        val manager = host.manager ?: return false
        val launcher = host.launcher ?: return false
        if (permission() != ALLOWED) return false
        val label = channelName ?: host.label
        val name = if (sound) "$label (sound)" else label
        val channel = manager.getNotificationChannel(channelId)
        if (channel == null || channel.name != name) {
            val importance = if (sound) NotificationManager.IMPORTANCE_DEFAULT else NotificationManager.IMPORTANCE_LOW
            val settings = NotificationChannel(channelId, name, importance)
            if (sound) {
                val audio = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_NOTIFICATION).build()
                settings.setSound(Settings.System.DEFAULT_NOTIFICATION_URI, audio)
            } else {
                settings.setSound(null, null)
            }
            manager.createNotificationChannel(settings)
        }
        if (channel?.importance == NotificationManager.IMPORTANCE_NONE) return false

        fun tap(key: String, action: String?): PendingIntent {
            val intent = Intent(CLICK).setComponent(launcher)
                .setData(Uri.fromParts("rune-notification", key, null))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
                .putExtra(ID, tag)
                .putExtra(PAYLOAD, info)
            if (action != null) intent.putExtra(ACTION, action)
            return PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        }

        val notification = Notification.Builder(context, channelId)
            .setSmallIcon(host.icon)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(Notification.BigTextStyle().bigText(body))
            .setContentIntent(tap(bodyKey, null))
            .setAutoCancel(true)
        for (i in buttons.indices step 3) {
            notification.addAction(Notification.Action.Builder(null as Icon?, buttons[i + 2], tap(buttons[i], buttons[i + 1])).build())
        }
        manager.notify(tag, id, notification.build())
        return true
    }

    @JvmStatic private fun remove(tag: String, id: Int) {
        host?.manager?.cancel(tag, id)
    }

    @JvmStatic private external fun nativeClick(id: String, action: String?, info: Array<String>)
    @JvmStatic private external fun nativePermissionResult(ticket: Long, status: Int)
}
