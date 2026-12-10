package dev.hobel

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.Icon
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager

/**
 * AndroidX-free background media session, audio-focus manager, and `Notification.MediaStyle`
 * foreground service (`FOREGROUND_SERVICE_MEDIA_PLAYBACK`, API 26+).
 *
 * Driven by `crates/hobel-media/src/session/android.rs` over JNI. All public companion methods
 * catch runtime/security exceptions so no uncaught exception ever crosses back through JNI.
 */
class HobelMediaService : Service() {

    private var mediaSession: MediaSession? = null
    private var noisyReceiverRegistered = false
    private var inForeground = false
    private var wakeLock: PowerManager.WakeLock? = null

    private val noisyReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                emitAction(ACTION_BECOMING_NOISY, 0.0)
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        activeService = this
        ensureChannel()
        val session = MediaSession(this, "HobelMediaSession")
        session.setCallback(object : MediaSession.Callback() {
            override fun onPlay() { emitAction(ACTION_PLAY, 0.0) }
            override fun onPause() { emitAction(ACTION_PAUSE, 0.0) }
            override fun onStop() { emitAction(ACTION_STOP, 0.0) }
            override fun onSkipToNext() { emitAction(ACTION_NEXT, 0.0) }
            override fun onSkipToPrevious() { emitAction(ACTION_PREVIOUS, 0.0) }
            override fun onSeekTo(pos: Long) { emitAction(ACTION_SEEK_TO, pos.toDouble() / 1000.0) }
            override fun onRewind() { emitAction(ACTION_SEEK_BY, -skipBackwardSecs) }
            override fun onFastForward() { emitAction(ACTION_SEEK_BY, skipForwardSecs) }
        })
        session.isActive = true
        mediaSession = session
        applyCurrentState()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            INTENT_PLAY_PAUSE -> emitAction(ACTION_TOGGLE_PLAY_PAUSE, 0.0)
            INTENT_SKIP_BACK -> emitAction(ACTION_SEEK_BY, -skipBackwardSecs)
            INTENT_SKIP_FORWARD -> emitAction(ACTION_SEEK_BY, skipForwardSecs)
            INTENT_STOP -> emitAction(ACTION_STOP, 0.0)
            INTENT_SYNC -> applyCurrentState()
            else -> applyCurrentState()
        }
        return START_NOT_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        releaseWakeLock()
        unregisterNoisyReceiver()
        abandonFocusInternal()
        mediaSession?.let {
            it.isActive = false
            it.release()
        }
        mediaSession = null
        inForeground = false
        if (activeService === this) {
            activeService = null
        }
        super.onDestroy()
    }

    internal fun applyCurrentState() {
        val session = mediaSession ?: return
        val snapMeta = currentMetadata
        val snapStatus = currentStatus
        val snapPosMs = currentPositionMs
        val snapRate = currentRate

        val metaBuilder = MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, snapMeta.title)
        snapMeta.artist?.let { metaBuilder.putString(MediaMetadata.METADATA_KEY_ARTIST, it) }
        snapMeta.album?.let { metaBuilder.putString(MediaMetadata.METADATA_KEY_ALBUM, it) }
        if (snapMeta.durationMs >= 0L) {
            metaBuilder.putLong(MediaMetadata.METADATA_KEY_DURATION, snapMeta.durationMs)
        }
        snapMeta.artwork?.let { metaBuilder.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, it) }
        session.setMetadata(metaBuilder.build())

        val pbState = when (snapStatus) {
            STATUS_PLAYING -> PlaybackState.STATE_PLAYING
            STATUS_PAUSED -> PlaybackState.STATE_PAUSED
            else -> PlaybackState.STATE_STOPPED
        }
        val actions = PlaybackState.ACTION_PLAY or
            PlaybackState.ACTION_PAUSE or
            PlaybackState.ACTION_PLAY_PAUSE or
            PlaybackState.ACTION_STOP or
            PlaybackState.ACTION_SKIP_TO_NEXT or
            PlaybackState.ACTION_SKIP_TO_PREVIOUS or
            PlaybackState.ACTION_SEEK_TO or
            PlaybackState.ACTION_REWIND or
            PlaybackState.ACTION_FAST_FORWARD
        session.setPlaybackState(
            PlaybackState.Builder()
                .setActions(actions)
                .setState(pbState, snapPosMs, if (snapStatus == STATUS_PLAYING) snapRate else 0f)
                .build()
        )

        when (snapStatus) {
            STATUS_PLAYING -> {
                acquireWakeLock()
                registerNoisyReceiver()
                val notification = buildNotification(session, snapMeta, true)
                startForegroundCompat(notification)
            }
            STATUS_PAUSED -> {
                releaseWakeLock()
                unregisterNoisyReceiver()
                val notification = buildNotification(session, snapMeta, false)
                if (inForeground) {
                    stopForeground(STOP_FOREGROUND_DETACH)
                    inForeground = false
                }
                val manager = getSystemService(NotificationManager::class.java)
                manager?.notify(NOTIFICATION_ID, notification)
            }
            else -> {
                releaseWakeLock()
                unregisterNoisyReceiver()
                if (inForeground) {
                    stopForeground(STOP_FOREGROUND_REMOVE)
                    inForeground = false
                } else {
                    getSystemService(NotificationManager::class.java)?.cancel(NOTIFICATION_ID)
                }
                stopSelf()
            }
        }
    }

    private fun startForegroundCompat(notification: Notification) {
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(
                    NOTIFICATION_ID,
                    notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
                )
            } else {
                startForeground(NOTIFICATION_ID, notification)
            }
            inForeground = true
        } catch (_: RuntimeException) {
            // Fall back to regular notification if the manifest opted out of FGS.
            getSystemService(NotificationManager::class.java)?.notify(NOTIFICATION_ID, notification)
            inForeground = false
        }
    }

    private fun buildNotification(
        session: MediaSession,
        meta: MetaSnapshot,
        playing: Boolean,
    ): Notification {
        val backSec = skipBackwardSecs.toInt().coerceAtLeast(1)
        val fwdSec = skipForwardSecs.toInt().coerceAtLeast(1)

        val skipBackAction = Notification.Action.Builder(
            Icon.createWithResource(this, android.R.drawable.ic_media_rew),
            "-${backSec}s",
            serviceIntent(INTENT_SKIP_BACK, 1),
        ).build()

        val playPauseAction = Notification.Action.Builder(
            Icon.createWithResource(
                this,
                if (playing) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play,
            ),
            if (playing) "Pause" else "Play",
            serviceIntent(INTENT_PLAY_PAUSE, 2),
        ).build()

        val skipFwdAction = Notification.Action.Builder(
            Icon.createWithResource(this, android.R.drawable.ic_media_ff),
            "+${fwdSec}s",
            serviceIntent(INTENT_SKIP_FORWARD, 3),
        ).build()

        val style = Notification.MediaStyle()
            .setMediaSession(session.sessionToken)
            .setShowActionsInCompactView(0, 1, 2)

        val builder = Notification.Builder(this, CHANNEL_ID)
            .setSmallIcon(resolveSmallIcon())
            .setContentTitle(meta.title.ifEmpty { applicationInfo.loadLabel(packageManager) })
            .setContentText(meta.artist ?: meta.album ?: "")
            .setOngoing(playing)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setStyle(style)
            .addAction(skipBackAction)
            .addAction(playPauseAction)
            .addAction(skipFwdAction)

        meta.artwork?.let { builder.setLargeIcon(it) }
        packageManager.getLaunchIntentForPackage(packageName)?.let { launch ->
            launch.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            val contentIntent = PendingIntent.getActivity(
                this,
                0,
                launch,
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            builder.setContentIntent(contentIntent)
        }
        return builder.build()
    }

    private fun serviceIntent(action: String, requestCode: Int): PendingIntent {
        val intent = Intent(this, HobelMediaService::class.java).setAction(action)
        return PendingIntent.getService(
            this,
            requestCode,
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
    }

    private fun resolveSmallIcon(): Int {
        return try {
            @Suppress("DEPRECATION")
            val info = packageManager.getApplicationInfo(packageName, PackageManager.GET_META_DATA)
            val metaIcon = info.metaData?.getInt(ICON_METADATA) ?: 0
            when {
                metaIcon != 0 -> metaIcon
                info.icon != 0 -> info.icon
                else -> android.R.drawable.ic_media_play
            }
        } catch (_: RuntimeException) {
            android.R.drawable.ic_media_play
        }
    }

    private fun ensureChannel() {
        val manager = getSystemService(NotificationManager::class.java) ?: return
        if (manager.getNotificationChannel(CHANNEL_ID) != null) return
        val channel = NotificationChannel(
            CHANNEL_ID,
            "Media Playback",
            NotificationManager.IMPORTANCE_LOW,
        )
        channel.setShowBadge(false)
        channel.lockscreenVisibility = Notification.VISIBILITY_PUBLIC
        manager.createNotificationChannel(channel)
    }

    private fun acquireWakeLock() {
        try {
            val lock = wakeLock ?: getSystemService(PowerManager::class.java)
                ?.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "$packageName:media_playback")
                ?.apply { setReferenceCounted(false) }
                ?.also { wakeLock = it }
            if (lock != null && !lock.isHeld) {
                // Bounded timeout (6 hours) as safety net; renewed on every playback update.
                lock.acquire(6L * 60L * 60L * 1000L)
            }
        } catch (_: SecurityException) {
            // App manifest opted out of WAKE_LOCK.
        } catch (_: RuntimeException) {
            // Ignore wake lock failures on restricted hosts.
        }
    }

    private fun releaseWakeLock() {
        try {
            wakeLock?.let { if (it.isHeld) it.release() }
        } catch (_: RuntimeException) {
            // Already released.
        }
    }

    private fun registerNoisyReceiver() {
        if (noisyReceiverRegistered) return
        try {
            val filter = IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY)
            if (Build.VERSION.SDK_INT >= 33) {
                registerReceiver(noisyReceiver, filter, RECEIVER_NOT_EXPORTED)
            } else {
                @Suppress("DEPRECATION")
                registerReceiver(noisyReceiver, filter)
            }
            noisyReceiverRegistered = true
        } catch (_: RuntimeException) {
            noisyReceiverRegistered = false
        }
    }

    private fun unregisterNoisyReceiver() {
        if (!noisyReceiverRegistered) return
        try {
            unregisterReceiver(noisyReceiver)
        } catch (_: RuntimeException) {
            // Receiver was already unregistered.
        }
        noisyReceiverRegistered = false
    }

    internal data class MetaSnapshot(
        val title: String = "",
        val artist: String? = null,
        val album: String? = null,
        val durationMs: Long = -1L,
        val artwork: Bitmap? = null,
    )

    companion object {
        private const val CHANNEL_ID = "dev.hobel.media"
        private const val NOTIFICATION_ID = 0x5255_4E45
        private const val ICON_METADATA = "dev.hobel.notification_icon"

        private const val INTENT_SYNC = "dev.hobel.media.SYNC"
        private const val INTENT_PLAY_PAUSE = "dev.hobel.media.PLAY_PAUSE"
        private const val INTENT_SKIP_BACK = "dev.hobel.media.SKIP_BACK"
        private const val INTENT_SKIP_FORWARD = "dev.hobel.media.SKIP_FORWARD"
        private const val INTENT_STOP = "dev.hobel.media.STOP"

        private const val STATUS_STOPPED = 0
        private const val STATUS_PAUSED = 1
        private const val STATUS_PLAYING = 2

        private const val ACTION_PLAY = 0
        private const val ACTION_PAUSE = 1
        private const val ACTION_TOGGLE_PLAY_PAUSE = 2
        private const val ACTION_STOP = 3
        private const val ACTION_NEXT = 4
        private const val ACTION_PREVIOUS = 5
        private const val ACTION_SEEK_TO = 6
        private const val ACTION_SEEK_BY = 7
        private const val ACTION_FOCUS_LOST = 8
        private const val ACTION_FOCUS_LOST_TRANSIENT = 9
        private const val ACTION_FOCUS_DUCK_ON = 10
        private const val ACTION_FOCUS_DUCK_OFF = 11
        private const val ACTION_FOCUS_GAINED = 12
        private const val ACTION_BECOMING_NOISY = 13

        private val main = Handler(Looper.getMainLooper())

        @Volatile private var appContext: Context? = null
        @Volatile private var activeService: HobelMediaService? = null
        @Volatile private var currentMetadata = MetaSnapshot()
        @Volatile private var currentStatus = STATUS_STOPPED
        @Volatile private var currentPositionMs = 0L
        @Volatile private var currentRate = 1.0f
        @Volatile private var skipBackwardSecs = 15.0
        @Volatile private var skipForwardSecs = 30.0
        @Volatile private var focusRequest: AudioFocusRequest? = null

        private val focusListener = AudioManager.OnAudioFocusChangeListener { change ->
            when (change) {
                AudioManager.AUDIOFOCUS_LOSS -> emitAction(ACTION_FOCUS_LOST, 0.0)
                AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> emitAction(ACTION_FOCUS_LOST_TRANSIENT, 0.0)
                AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> emitAction(ACTION_FOCUS_DUCK_ON, 0.0)
                AudioManager.AUDIOFOCUS_GAIN -> emitAction(ACTION_FOCUS_GAINED, 0.0)
            }
        }

        /** Called on the main thread before Rust uses `MediaControls`. `HobelView` calls this automatically. */
        fun attach(context: Context) {
            appContext = context.applicationContext
        }

        @JvmStatic
        fun setMetadata(
            title: String?,
            artist: String?,
            album: String?,
            durationMs: Long,
            artworkBytes: ByteArray?,
        ) {
            val bitmap = try {
                if (artworkBytes != null && artworkBytes.isNotEmpty()) {
                    BitmapFactory.decodeByteArray(artworkBytes, 0, artworkBytes.size)
                } else {
                    null
                }
            } catch (_: RuntimeException) {
                null
            }
            currentMetadata = MetaSnapshot(
                title = title ?: "",
                artist = artist,
                album = album,
                durationMs = durationMs,
                artwork = bitmap,
            )
            postSync(startIfMissing = false)
        }

        @JvmStatic
        fun setPlayback(status: Int, positionMs: Long, rate: Float) {
            currentStatus = status
            currentPositionMs = positionMs.coerceAtLeast(0L)
            currentRate = if (rate.isFinite() && rate > 0f) rate else 1.0f
            postSync(startIfMissing = status == STATUS_PLAYING)
        }

        @JvmStatic
        fun setSkipIntervals(backwardSecs: Double, forwardSecs: Double) {
            if (backwardSecs.isFinite() && backwardSecs > 0.0) {
                skipBackwardSecs = backwardSecs
            }
            if (forwardSecs.isFinite() && forwardSecs > 0.0) {
                skipForwardSecs = forwardSecs
            }
            postSync(startIfMissing = false)
        }

        @JvmStatic
        fun requestAudioFocus() {
            main.post {
                val ctx = appContext ?: return@post
                val manager = ctx.getSystemService(AudioManager::class.java) ?: return@post
                try {
                    val attrs = AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                        .build()
                    val req = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                        .setAudioAttributes(attrs)
                        .setAcceptsDelayedFocusGain(false)
                        .setWillPauseWhenDucked(false)
                        .setOnAudioFocusChangeListener(focusListener, main)
                        .build()
                    focusRequest = req
                    manager.requestAudioFocus(req)
                } catch (_: RuntimeException) {
                    // Ignore focus request failures on restricted hosts.
                }
            }
        }

        @JvmStatic
        fun abandonAudioFocus() {
            main.post { abandonFocusInternal() }
        }

        @JvmStatic
        fun stopSession() {
            currentStatus = STATUS_STOPPED
            main.post {
                abandonFocusInternal()
                val svc = activeService
                if (svc != null) {
                    svc.applyCurrentState()
                } else {
                    val ctx = appContext ?: return@post
                    try {
                        ctx.stopService(Intent(ctx, HobelMediaService::class.java))
                    } catch (_: RuntimeException) {
                        // Service was not running.
                    }
                }
            }
        }

        private fun abandonFocusInternal() {
            val ctx = appContext ?: return
            val req = focusRequest ?: return
            focusRequest = null
            try {
                val manager = ctx.getSystemService(AudioManager::class.java) ?: return
                manager.abandonAudioFocusRequest(req)
            } catch (_: RuntimeException) {
                // Ignore cleanup failure.
            }
        }

        private fun postSync(startIfMissing: Boolean) {
            main.post {
                val svc = activeService
                if (svc != null) {
                    svc.applyCurrentState()
                    return@post
                }
                if (!startIfMissing) return@post
                val ctx = appContext ?: return@post
                val intent = Intent(ctx, HobelMediaService::class.java).setAction(INTENT_SYNC)
                try {
                    ctx.startForegroundService(intent)
                } catch (_: RuntimeException) {
                    try {
                        ctx.startService(intent)
                    } catch (_: RuntimeException) {
                        // Service not declared in manifest or background start restricted.
                    }
                }
            }
        }

        private fun emitAction(kind: Int, value: Double) {
            try {
                nativeMediaAction(kind, value)
            } catch (_: UnsatisfiedLinkError) {
                // Native library not yet registered.
            }
        }

        @JvmStatic
        private external fun nativeMediaAction(kind: Int, value: Double)
    }
}
