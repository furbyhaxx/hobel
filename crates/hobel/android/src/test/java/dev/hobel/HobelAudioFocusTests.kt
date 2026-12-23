package dev.hobel

import org.junit.Assert.*
import org.junit.Test

class HobelAudioFocusTests {
    private class FakeManager {
        var grant = true
        var fail = false
        var changeDuringRequest: Int? = null
        val live = mutableListOf<Int>()
        val listeners = mutableMapOf<Int, (Int) -> Unit>()
        private val emitted = mutableListOf<Pair<Int, Double>>()
        private var nextId = 0

        val focus = HobelAudioFocus<Int>(
            acquire = { onChange ->
                if (fail) throw SecurityException("audio service unavailable")
                val id = ++nextId
                listeners[id] = onChange
                changeDuringRequest?.let(onChange)
                if (grant) {
                    live.add(id)
                    id
                } else {
                    null
                }
            },
            release = { id -> live.remove(id) },
            emit = { kind, value -> emitted.add(kind to value) },
        )

        fun take(): List<Pair<Int, Double>> = emitted.toList().also { emitted.clear() }
    }

    private val granted = HobelAudioFocus.ACTION_GRANTED
    private val denied = HobelAudioFocus.ACTION_DENIED

    @Test fun deniedRequestHoldsNothingAndRetryIsGranted() {
        val manager = FakeManager()
        manager.grant = false
        manager.focus.request(1)
        assertEquals(listOf(denied to 1.0), manager.take())
        assertTrue(manager.live.isEmpty())

        // A refusal comes without a loss callback, and one arriving late must stay silent.
        manager.listeners.getValue(1)(LOSS)
        assertTrue(manager.take().isEmpty())

        manager.grant = true
        manager.focus.request(2)
        assertEquals(listOf(granted to 2.0), manager.take())
        assertEquals(listOf(2), manager.live)
    }

    @Test fun thrownServiceLookupIsADenial() {
        val manager = FakeManager()
        manager.fail = true
        manager.focus.request(4)
        assertEquals(listOf(denied to 4.0), manager.take())
        assertTrue(manager.live.isEmpty())
    }

    @Test fun newerRequestReleasesTheOlderOneAndSilencesItsCallbacks() {
        val manager = FakeManager()
        manager.focus.request(1)
        manager.focus.request(2)
        assertEquals(listOf(granted to 1.0, granted to 2.0), manager.take())
        assertEquals(listOf(2), manager.live)

        manager.listeners.getValue(1)(GAIN)
        manager.listeners.getValue(1)(LOSS)
        assertTrue(manager.take().isEmpty())

        manager.listeners.getValue(2)(LOSS_TRANSIENT)
        assertEquals(listOf(HobelAudioFocus.ACTION_FOCUS_LOST_TRANSIENT to 0.0), manager.take())
    }

    @Test fun lateAbandonOfAnOlderAttemptKeepsTheNewerGrant() {
        val manager = FakeManager()
        manager.focus.request(1)
        manager.focus.request(2)
        manager.focus.abandon(1)
        assertEquals(listOf(2), manager.live)

        manager.focus.abandon(2)
        assertTrue(manager.live.isEmpty())
    }

    @Test fun abandonReleasesTheRequestAndSilencesAStaleGain() {
        val manager = FakeManager()
        manager.focus.request(3)
        manager.focus.abandon(3)
        assertEquals(listOf(granted to 3.0), manager.take())
        assertTrue(manager.live.isEmpty())

        manager.listeners.getValue(1)(GAIN)
        assertTrue(manager.take().isEmpty())
    }

    @Test fun deniedRetryAfterAGrantLeavesNothingHeld() {
        val manager = FakeManager()
        manager.focus.request(1)
        manager.grant = false
        manager.focus.request(2)
        assertEquals(listOf(granted to 1.0, denied to 2.0), manager.take())
        assertTrue(manager.live.isEmpty())

        manager.focus.abandon(1)
        manager.listeners.getValue(1)(GAIN)
        assertTrue(manager.take().isEmpty())
    }

    @Test fun changeReportedBeforeTheReplyIsIgnored() {
        val manager = FakeManager()
        manager.changeDuringRequest = GAIN
        manager.grant = false
        manager.focus.request(7)
        assertEquals(listOf(denied to 7.0), manager.take())
    }

    @Test fun focusChangesOfTheHeldRequestMapToActions() {
        val manager = FakeManager()
        manager.focus.request(9)
        manager.take()
        val change = manager.listeners.getValue(1)
        change(LOSS_TRANSIENT_CAN_DUCK)
        change(GAIN)
        change(LOSS_TRANSIENT)
        change(GAIN)
        change(LOSS)
        assertEquals(
            listOf(
                HobelAudioFocus.ACTION_FOCUS_DUCK_ON to 0.0,
                HobelAudioFocus.ACTION_FOCUS_GAINED to 0.0,
                HobelAudioFocus.ACTION_FOCUS_LOST_TRANSIENT to 0.0,
                HobelAudioFocus.ACTION_FOCUS_GAINED to 0.0,
                HobelAudioFocus.ACTION_FOCUS_LOST to 0.0,
            ),
            manager.take(),
        )
    }

    private companion object {
        // android.media.AudioManager.AUDIOFOCUS_* values.
        const val GAIN = 1
        const val LOSS = -1
        const val LOSS_TRANSIENT = -2
        const val LOSS_TRANSIENT_CAN_DUCK = -3
    }
}
