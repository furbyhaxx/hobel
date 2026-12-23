package dev.hobel.alarms

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaPlayer
import android.media.RingtoneManager
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager

internal class HobelAlarmOutput(
    private val context: Context,
    private val tone: String,
    vibrate: Boolean,
    private val report: (String) -> Unit,
) : AutoCloseable {
    // Local media providers and raw resource descriptors can block even with prepareAsync.
    private val thread = HandlerThread("hobel-alarm-output").apply { start() }
    private val handler = Handler(thread.looper)
    private val audio = context.getSystemService(AudioManager::class.java)
    private val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM)
        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build()
    private val vibrator = if (Build.VERSION.SDK_INT >= 31) {
        context.getSystemService(VibratorManager::class.java).defaultVibrator
    } else {
        @Suppress("DEPRECATION")
        context.getSystemService(Context.VIBRATOR_SERVICE) as Vibrator
    }
    private var player: MediaPlayer? = null
    @Volatile private var closed = false
    private var focused = false
    private var prepared = false
    private var fallback = false
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
        .setAudioAttributes(attributes)
        .setOnAudioFocusChangeListener({ change ->
            if (!closed) when (change) {
                AudioManager.AUDIOFOCUS_GAIN -> {
                    focused = true
                    if (prepared) startPlayer()
                }
                AudioManager.AUDIOFOCUS_LOSS_TRANSIENT, AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> {
                    focused = false
                    if (prepared) try { player?.pause() } catch (_: IllegalStateException) { }
                    report("focus_lost")
                }
                AudioManager.AUDIOFOCUS_LOSS -> {
                    focused = false
                    if (prepared) try { player?.pause() } catch (_: IllegalStateException) { }
                    abandonFocus()
                    report("focus_lost")
                }
            }
        }, handler).build()

    init {
        if (vibrate && vibrator.hasVibrator()) {
            try {
                @Suppress("DEPRECATION")
                vibrator.vibrate(VibrationEffect.createWaveform(longArrayOf(0, 700, 500), 0), attributes)
            } catch (_: RuntimeException) { }
        }
        if (tone != "silent") handler.post {
            if (closed) return@post
            try {
                focused = audio.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
                if (focused) prepare(false) else report("focus_lost")
            } catch (_: RuntimeException) { report("audio_failed") }
        }
    }

    private fun prepare(useFallback: Boolean) {
        if (closed) return
        val next = MediaPlayer()
        player = next
        prepared = false
        try {
            next.setAudioAttributes(attributes)
            next.isLooping = true
            val uri = if (!useFallback && tone == "system") {
                if (context.getSystemService(android.os.UserManager::class.java).isUserUnlocked)
                    RingtoneManager.getActualDefaultRingtoneUri(context, RingtoneManager.TYPE_ALARM)
                else null
            } else null
            if (uri != null) {
                next.setDataSource(context, uri)
            } else {
                val name = if (useFallback || tone == "system") "hobel_alarm_bell" else tone
                val id = HobelAlarmResources.id(context, "raw", name)
                context.resources.openRawResourceFd(id).use { fd ->
                    checkNotNull(fd)
                    next.setDataSource(fd.fileDescriptor, fd.startOffset, fd.length)
                }
                if (tone == "system" && !useFallback) report("fallback")
            }
            next.setOnPreparedListener {
                if (!closed && player === it) {
                    prepared = true
                    if (focused) startPlayer()
                }
            }
            next.setOnErrorListener { failed, _, _ ->
                if (!closed && player === failed) retry()
                true
            }
            next.prepareAsync()
        } catch (_: Exception) { retry() }
    }

    private fun retry() {
        player?.release()
        player = null
        prepared = false
        if (!fallback && tone != "hobel_alarm_bell") {
            fallback = true
            report("fallback")
            prepare(true)
        } else report("audio_failed")
    }

    private fun startPlayer() {
        if (closed) return
        try {
            val current = player ?: return
            current.start()
            report("playing")
        } catch (_: RuntimeException) { retry() }
    }

    private fun abandonFocus() { audio.abandonAudioFocusRequest(focus) }

    override fun close() {
        if (closed) return
        closed = true
        try { vibrator.cancel() } catch (_: RuntimeException) { }
        handler.post {
            try { player?.release() } catch (_: RuntimeException) { }
            player = null
            if (tone != "silent") try { abandonFocus() } catch (_: RuntimeException) { }
            thread.quitSafely()
        }
    }
}
