package dev.hobel

import android.media.AudioManager

/**
 * Holds at most one platform audio focus request and ties every reply and focus change to the
 * attempt that asked for it. Call on one thread.
 *
 * `acquire` returns the granted platform request, or null when the platform refused. A thrown
 * `RuntimeException` counts as a refusal. Every request gets exactly one `ACTION_GRANTED` or
 * `ACTION_DENIED` reply carrying its attempt.
 */
internal class HobelAudioFocus<Request : Any>(
    private val acquire: (onChange: (Int) -> Unit) -> Request?,
    private val release: (Request) -> Unit,
    private val emit: (kind: Int, value: Double) -> Unit,
) {
    private var held: Request? = null
    private var heldAttempt = 0L

    fun request(attempt: Long) {
        abandon()
        val granted = try {
            acquire { change -> onChange(attempt, change) }
        } catch (_: RuntimeException) {
            null
        }
        if (granted != null) {
            held = granted
            heldAttempt = attempt
        }
        emit(if (granted != null) ACTION_GRANTED else ACTION_DENIED, attempt.toDouble())
    }

    /** Releases the held request only while `attempt` owns it, so a late call keeps a newer grant. */
    fun abandon(attempt: Long) {
        if (heldAttempt == attempt) abandon()
    }

    fun abandon() {
        val request = held ?: return
        held = null
        try {
            release(request)
        } catch (_: RuntimeException) {
            // The platform already dropped the request.
        }
    }

    private fun onChange(attempt: Long, change: Int) {
        if (held == null || heldAttempt != attempt) return
        when (change) {
            AudioManager.AUDIOFOCUS_LOSS -> emit(ACTION_FOCUS_LOST, 0.0)
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> emit(ACTION_FOCUS_LOST_TRANSIENT, 0.0)
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> emit(ACTION_FOCUS_DUCK_ON, 0.0)
            AudioManager.AUDIOFOCUS_GAIN -> emit(ACTION_FOCUS_GAINED, 0.0)
        }
    }

    companion object {
        const val ACTION_FOCUS_LOST = 8
        const val ACTION_FOCUS_LOST_TRANSIENT = 9
        const val ACTION_FOCUS_DUCK_ON = 10
        const val ACTION_FOCUS_GAINED = 12
        const val ACTION_GRANTED = 14
        const val ACTION_DENIED = 15
    }
}
