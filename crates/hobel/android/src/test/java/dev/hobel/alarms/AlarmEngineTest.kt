package dev.hobel.alarms

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class AlarmEngineTest {
    private inline fun <reified T : Throwable> expectFailure(block: () -> Unit) {
        try {
            block()
        } catch (error: Throwable) {
            if (error is T) return
            throw error
        }
        fail("expected ${T::class.java.simpleName}")
    }

    private val zurich = ZoneId.of("Europe/Zurich")
    private fun point(instant: String, elapsed: Long = 1000, boot: String = "boot") =
        AlarmTimePoint(Instant.parse(instant).toEpochMilli(), elapsed, boot)

    @Test fun civilTimeUsesGapShiftAndFirstOverlapOnly() {
        val rule = AlarmWhen.Daily(2, 30)
        val spring = AlarmTime.next(rule, point("2027-03-27T23:00:00Z"), zurich)
        assertEquals(Instant.parse("2027-03-28T01:30:00Z").toEpochMilli(), spring.wall)
        val autumn = AlarmTime.next(rule, point("2027-10-30T22:00:00Z"), zurich)
        assertEquals(Instant.parse("2027-10-31T00:30:00Z").toEpochMilli(), autumn.wall)
        val next = AlarmTime.next(rule, point("2027-10-31T00:45:00Z"), zurich, LocalDate.parse("2027-10-31"))
        assertEquals(Instant.parse("2027-11-01T01:30:00Z").toEpochMilli(), next.wall)
    }

    @Test fun weeklyUsesMondayLowBitAndFollowsZone() {
        val now = point("2027-03-26T12:00:00Z")
        val rule = AlarmWhen.Weekly(8, 0, 1)
        assertEquals(Instant.parse("2027-03-29T06:00:00Z").toEpochMilli(), AlarmTime.next(rule, now, zurich).wall)
        assertEquals(Instant.parse("2027-03-29T08:00:00Z").toEpochMilli(), AlarmTime.next(rule, now, ZoneId.of("UTC")).wall)
    }

    @Test fun elapsedDeadlineSurvivesWallChangeButNotBoot() {
        val start = point("2027-01-01T00:00:00Z")
        val due = AlarmTime.next(AlarmWhen.After(60000), start, zurich)
        val changed = point("2027-01-01T03:00:00Z", 11000)
        assertEquals(changed.wall + 50000, AlarmTime.wallFor(due, changed))
        assertEquals(due.wall, AlarmTime.wallFor(due, changed.copy(boot = "new")))
    }

    @Test fun earlyRtcDeliveryAfterClockJumpKeepsTheElapsedDeadline() {
        val start = point("2027-01-01T00:00:00Z")
        val item = AlarmRecords.due(AlarmTime.next(AlarmWhen.After(60_000), start, zurich))
        val jump = start.copy(wall = start.wall + 3600_000, elapsed = start.elapsed + 20_000)
        assertTrue(item.getLong("wall") < jump.wall)
        assertEquals(jump.wall + 40_000, AlarmRecords.wallFor(item, jump))
        assertEquals(item.getLong("wall"), AlarmRecords.wallFor(item, jump.copy(boot = "new")))
    }

    @Test fun recoveryAllowsOneWakeWithinFiveMinutesOnly() {
        val wall = point("2027-01-01T00:00:00Z").wall
        assertTrue(AlarmTime.recoverable(wall, wall + 240_000, false))
        assertTrue(AlarmTime.recoverable(wall, wall + 300_000, false))
        assertFalse(AlarmTime.recoverable(wall, wall + 360_000, false))
        assertFalse(AlarmTime.recoverable(wall, wall + 240_000, true))
        assertFalse(AlarmTime.recoverable(wall, wall - 1, false))
    }

    @Test fun snoozeFollowsElapsedTimeAndRecoversOnlyOnceAfterReboot() {
        val start = point("2027-01-01T00:00:00Z")
        val item = AlarmRecords.due(AlarmTime.next(AlarmWhen.After(60_000), start, zurich))
            .put("state", "Snoozed")
        val repeat = JSONObject().put("next", JSONObject().put("wall", start.wall + 86_400_000))
            .put("live", org.json.JSONArray().put(item))
        assertEquals(start.wall + 60_000, AlarmRecords.earliest(repeat))
        val changed = start.copy(wall = start.wall + 3600_000, elapsed = start.elapsed + 10_000)
        assertEquals(changed.wall + 50_000, AlarmRecords.restoreSnooze(item, changed, true)!!.getLong("wall"))
        val boot = start.copy(wall = start.wall + 300_000, boot = "next")
        val restored = AlarmRecords.restoreSnooze(item, boot, true)!!
        assertEquals(boot.wall + 1000, restored.getLong("wall"))
        assertFalse(restored.has("elapsed"))
        assertEquals(item.getString("token"), restored.getString("token"))
        assertNull(AlarmRecords.restoreSnooze(restored, boot.copy(wall = boot.wall + 2000), true))
        assertNull(AlarmRecords.restoreSnooze(item, boot.copy(wall = boot.wall + 120_000), true))
    }

    @Test fun invalidAndOverflowingRulesAreRejected() {
        val now = point("2027-01-01T00:00:00Z")
        for (rule in listOf(AlarmWhen.Daily(24, 0), AlarmWhen.Weekly(1, 0, 0), AlarmWhen.After(0), AlarmWhen.At(now.wall))) {
            expectFailure<IllegalArgumentException> { AlarmTime.next(rule, now, zurich) }
        }
        expectFailure<ArithmeticException> { AlarmTime.next(AlarmWhen.After(Long.MAX_VALUE), now, zurich) }
    }

    @Test fun duplicateAndStaleEventsCannotStopSuccessor() {
        val armed = Occurrence.Armed("a", 100)
        val starting = AlarmOccurrence.step(armed, OccurrenceEvent.Fire("a", 500, 1000)).state
        assertEquals(starting, AlarmOccurrence.step(starting, OccurrenceEvent.Fire("a", 501, 1000)).state)
        val ringing = AlarmOccurrence.step(starting, OccurrenceEvent.Ready("a", 600)).state
        val snoozed = AlarmOccurrence.step(ringing, OccurrenceEvent.SnoozeCommitted("a", "b", 200)).state
        val next = AlarmOccurrence.step(snoozed, OccurrenceEvent.Fire("b", 700, 1000)).state
        assertEquals(next, AlarmOccurrence.step(next, OccurrenceEvent.Dismiss("a")).state)
        assertEquals(Occurrence.Finished("b", Outcome.DISMISSED), AlarmOccurrence.step(next, OccurrenceEvent.Dismiss("b")).state)
    }

    @Test fun originalDeadlineBoundsLateReadyAndRedelivery() {
        val starting = AlarmOccurrence.step(Occurrence.Armed("a", 42), OccurrenceEvent.Fire("a", 100, 50)).state
        assertEquals(starting, AlarmOccurrence.step(starting, OccurrenceEvent.Expire("a", 149)).state)
        assertEquals(Occurrence.Finished("a", Outcome.MISSED), AlarmOccurrence.step(starting, OccurrenceEvent.Ready("a", 150)).state)
    }

    @Test fun overlappingRingsKeepIndependentDeadlines() {
        val a = AlarmOccurrence.step(Occurrence.Armed("a", 10), OccurrenceEvent.Fire("a", 100, 50)).state
        val b = AlarmOccurrence.step(Occurrence.Armed("b", 11), OccurrenceEvent.Fire("b", 110, 50)).state
        val dismissed = AlarmOccurrence.step(a, OccurrenceEvent.Dismiss("a")).state
        assertEquals(Occurrence.Finished("a", Outcome.DISMISSED), dismissed)
        assertEquals(b, AlarmOccurrence.step(b, OccurrenceEvent.Expire("b", 159)).state)
        assertEquals(Occurrence.Finished("b", Outcome.MISSED), AlarmOccurrence.step(b, OccurrenceEvent.Expire("b", 160)).state)
    }

    private class Store {
        val root = JSONObject().put("records", JSONObject())
        var failPromotion = false
        val registered = mutableSetOf<String>()
        var failRegistration = false
        var failCancel: String? = null
        fun token(section: String) = root.optJSONObject(section)?.optJSONObject("id")?.getJSONObject("next")?.getString("token")
        val transaction = AlarmTransaction(root, {
            if (failPromotion && token("records") == "new" && token("staged") == null) throw IllegalStateException("disk")
        }, { _, due, _ ->
            registered.add(due.getString("token"))
            if (failRegistration) throw IllegalStateException("platform")
        }, { due ->
            if (due.getString("token") == failCancel) throw IllegalStateException("cancel")
            registered.remove(due.getString("token"))
        })
    }
    private fun registration(token: String) = JSONObject().put("timing", "Exact")
        .put("next", AlarmRecords.due(AlarmDue(123, null, null, null), token))

    @Test fun failedReplacementRetainsOldRegistration() {
        for (promotion in listOf(false, true)) {
            val store = Store()
            val transaction = store.transaction
            transaction.replace("id", registration("old"))
            store.failRegistration = !promotion
            store.failPromotion = promotion
            expectFailure<IllegalStateException> { transaction.replace("id", registration("new")) }
            assertEquals("old", store.token("records"))
            assertEquals(setOf("old"), store.registered)
        }
    }

    @Test fun recoveryDiscardsStagedCandidateAndKeepsCommitted() {
        val store = Store()
        store.transaction.replace("id", registration("old"))
        store.root.getJSONObject("staged").put("id", registration("new"))
        store.registered.add("new")
        store.transaction.recover()
        assertEquals("old", store.token("records"))
        assertNull(store.token("staged"))
        assertEquals(setOf("old"), store.registered)
    }

    @Test fun retirementFailureDoesNotRollBackCommittedReplacement() {
        val store = Store()
        val transaction = store.transaction
        transaction.replace("id", registration("old"))
        store.failCancel = "old"
        expectFailure<AlarmRetirementException> { transaction.replace("id", registration("new")) }
        assertEquals("old", store.token("retiring"))
        store.failCancel = null
        transaction.recover()
        assertEquals("new", store.token("records"))
        assertNull(store.token("retiring"))
        assertEquals(setOf("new"), store.registered)
    }

    @Test fun interruptedRollbackKeepsJournalForLaterRecovery() {
        val store = Store()
        val transaction = store.transaction
        transaction.replace("id", registration("old"))
        store.failRegistration = true
        store.failCancel = "new"
        expectFailure<IllegalStateException> { transaction.replace("id", registration("new")) }
        assertEquals("new", store.token("staged"))
        store.failRegistration = false
        store.failCancel = null
        transaction.recover()
        assertEquals("old", store.token("records"))
        assertNull(store.token("staged"))
        assertEquals(setOf("old"), store.registered)
    }

    @Test fun cancellationSurvivesProcessDeathBeforePlatformCleanup() {
        val store = Store()
        store.transaction.replace("id", registration("old"))
        store.failCancel = "old"
        expectFailure<IllegalStateException> { store.transaction.cancel("id") }
        assertNull(store.token("records"))
        assertEquals("old", store.token("retiring"))
        store.failCancel = null
        store.transaction.recover()
        assertTrue(store.registered.isEmpty())
    }

    @Test fun failedDurableStageDoesNotRegisterCandidate() {
        val actions = mutableListOf<String>()
        expectFailure<IllegalStateException> {
            AlarmReplacement.run(
                stage = { actions.add("stage"); throw IllegalStateException("disk") },
                register = { actions.add("register") },
                promote = { actions.add("promote") },
                rollback = { actions.add("rollback") },
                retire = { actions.add("retire") },
            )
        }
        assertEquals(listOf("stage"), actions)
    }
}
