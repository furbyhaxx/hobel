package dev.hobel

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

/** Notification bridge used by HobelActivity and by hosts embedding a HobelView. */
object HobelNotify {
    private const val UNAVAILABLE = 0
    private const val DENIED = 1
    private const val ALLOWED = 2
    private const val CLICK = "dev.hobel.action.NOTIFICATION"
    private const val PAYLOAD = "dev.hobel.notification.info"
    private const val ID = "dev.hobel.notification.id"
    private const val ACTION = "dev.hobel.notification.action"
    private const val ICON_METADATA = "dev.hobel.notification_icon"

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

    @Volatile private var host: Host? = null
    private var activity = WeakReference<Activity>(null)
    private val main = Handler(Looper.getMainLooper())

    /** Called on the main thread before the Rust app starts. HobelView does this automatically. */
    fun attach(context: Context) {
        if (host == null) host = Host(context.applicationContext)
        if (context is Activity) activity = WeakReference(context)
    }

    /** Called on the main thread when the host Activity is destroyed. */
    fun detach(owner: Activity) {
        if (activity.get() === owner) activity.clear()
    }

    /** Delivers and consumes only Hobel's notification intents, not ACTION_VIEW deep links. */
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

    @JvmStatic private fun available(): Boolean = host?.manager != null

    @JvmStatic private fun permission(): Int {
        val host = host ?: return UNAVAILABLE
        return permission(host)
    }

    private fun permission(host: Host): Int {
        val manager = host.manager ?: return UNAVAILABLE
        if (Build.VERSION.SDK_INT >= 33 &&
            host.context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) return DENIED
        return if (manager.areNotificationsEnabled()) ALLOWED else DENIED
    }

    @JvmStatic private fun requestPermission(ticket: Long): Boolean = main.post {
        val status = permission()
        val owner = activity.get()
        when {
            status != DENIED || Build.VERSION.SDK_INT < 33 -> nativePermissionResult(ticket, status)
            owner == null || owner.isFinishing || owner.isDestroyed -> nativePermissionResult(ticket, UNAVAILABLE)
            owner.applicationInfo.targetSdkVersion < 33 -> nativePermissionResult(ticket, status)
            else -> HobelPermissions.request(Manifest.permission.POST_NOTIFICATIONS) {
                nativePermissionResult(ticket, permission())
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
        return postTo(host, tag, id, title, body, sound, channelId, channelName, info, bodyKey, buttons)
    }

    private fun channel(sound: Boolean) = if (sound) "hobel.notifications.sound" else "hobel.notifications.silent"

    internal fun allowed(context: Context, sound: Boolean): Boolean {
        val host = Host(context.applicationContext)
        return permission(host) == ALLOWED &&
            host.manager?.getNotificationChannel(channel(sound))?.importance != NotificationManager.IMPORTANCE_NONE
    }

    internal fun postReminder(context: Context, id: String, title: String, body: String, sound: Boolean): Boolean {
        val tag = "hobel.reminder.$id"
        val hash = tag.toByteArray().fold(0x811c9dc5.toInt()) { h, b -> (h xor (b.toInt() and 255)) * 0x01000193 }
        return postTo(Host(context.applicationContext), tag, hash, title, body, sound, channel(sound), null,
            arrayOf("alarm_id", id), "0:$tag", emptyArray())
    }

    private fun postTo(
        host: Host, tag: String, id: Int, title: String, body: String, sound: Boolean,
        channelId: String, channelName: String?, info: Array<String>, bodyKey: String, buttons: Array<String>,
    ): Boolean {
        val context = host.context
        val manager = host.manager ?: return false
        val launcher = host.launcher ?: return false
        if (permission(host) != ALLOWED) return false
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
                .setData(Uri.fromParts("hobel-notification", key, null))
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

    @JvmStatic private fun unifiedPush(distributor: String?, vapid: String?): Boolean {
        val context = host?.context ?: return false
        HobelUnifiedPush.request(context, distributor, vapid)
        return true
    }

    /** Loads the app library for delivery without an Activity. */
    fun attachPush(context: Context) {
        if (host != null) return
        @Suppress("DEPRECATION")
        val app = context.packageManager.getApplicationInfo(context.packageName, PackageManager.GET_META_DATA)
        System.loadLibrary(app.metaData?.getString(HobelActivity.META_LIB_NAME) ?: HobelActivity.DEFAULT_LIB_NAME)
        attach(context.applicationContext)
    }

    enum class PushState(val code: Int) {
        UNREGISTERED(0), REGISTERING(1), UNIFIED_PUSH(2), FCM(3), FAILED(4)
    }

    /** Forward a registration change after attachPush or HobelView creation. */
    fun pushStatus(state: PushState, value: String = "") = nativePushStatus(state.code, value)

    /** Forward raw application data, not a local notification. */
    fun pushMessage(id: String?, payload: ByteArray) = nativePushMessage(id, payload)

    @JvmStatic private external fun nativePushStatus(code: Int, value: String)
    @JvmStatic private external fun nativePushMessage(id: String?, payload: ByteArray)
    @JvmStatic private external fun nativeClick(id: String, action: String?, info: Array<String>)
    @JvmStatic private external fun nativePermissionResult(ticket: Long, status: Int)
}
