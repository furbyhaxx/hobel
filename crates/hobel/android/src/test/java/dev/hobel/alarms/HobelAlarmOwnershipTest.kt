package dev.hobel.alarms

import org.junit.Assert.assertEquals
import org.junit.Test

class HobelAlarmOwnershipTest {
    private fun ring(token: String, deadline: Long = 1000) = Ring(token, 0, deadline, "silent", true, 10)

    @Test fun overlappingOwnersReleaseBeforePromotionAndDoNotRestart() {
        val events = mutableListOf<String>()
        val owner = HobelAlarmOwnership { ring ->
            events.add("start:${ring.token}")
            AutoCloseable { events.add("stop:${ring.token}") }
        }
        owner.update(ring("a"))
        owner.update(ring("a", 500))
        owner.update(ring("b"))
        owner.update(null)
        owner.clear()
        assertEquals(listOf("start:a", "stop:a", "start:b", "stop:b"), events)
    }

    @Test fun failedReplacementLeavesNoOldResource() {
        val events = mutableListOf<String>()
        val owner = HobelAlarmOwnership { ring ->
            if (ring.token == "b") error("failed")
            AutoCloseable { events.add("stop:${ring.token}") }
        }
        owner.update(ring("a"))
        try { owner.update(ring("b")) } catch (_: IllegalStateException) { }
        owner.clear()
        assertEquals(listOf("stop:a"), events)
    }
}
