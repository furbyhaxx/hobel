package dev.hobel.alarms

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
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

    private class Store : AlarmJournalStore {
        val records = mutableMapOf<String, AlarmJournal>()
        var failPromotion = false
        override fun read(key: String) = records[key]
        override fun write(key: String, journal: AlarmJournal) {
            if (failPromotion && journal.committed?.token == "new" && journal.staged == null) throw IllegalStateException("disk")
            records[key] = journal
        }
        override fun remove(key: String) { records.remove(key) }
    }
    private class Scheduler : AlarmPlatformScheduler {
        val registered = mutableSetOf<String>()
        var failRegistration = false
        var failCancel: String? = null
        override fun register(registration: AlarmRegistration) {
            registered.add(registration.token)
            if (failRegistration) throw IllegalStateException("platform")
        }
        override fun cancel(registration: AlarmRegistration) {
            if (registration.token == failCancel) throw IllegalStateException("cancel")
            registered.remove(registration.token)
        }
    }
    private fun registration(token: String) = AlarmRegistration(token, AlarmDue(123, null, null, null), true, "Exact")

    @Test fun failedReplacementRetainsOldRegistration() {
        for (promotion in listOf(false, true)) {
            val store = Store()
            val scheduler = Scheduler()
            val transaction = AlarmTransaction(store, scheduler)
            transaction.replace("id", registration("old"))
            scheduler.failRegistration = !promotion
            store.failPromotion = promotion
            expectFailure<IllegalStateException> { transaction.replace("id", registration("new")) }
            assertEquals("old", store.read("id")!!.committed!!.token)
            assertEquals(setOf("old"), scheduler.registered)
        }
    }

    @Test fun recoveryDiscardsStagedCandidateAndKeepsCommitted() {
        val store = Store()
        val scheduler = Scheduler()
        val old = registration("old")
        val candidate = registration("new")
        store.write("id", AlarmJournal(old, candidate))
        scheduler.register(old)
        scheduler.register(candidate)
        AlarmTransaction(store, scheduler).recover("id")
        assertEquals(AlarmJournal(old, null), store.read("id"))
        assertEquals(setOf("old"), scheduler.registered)
    }

    @Test fun retirementFailureDoesNotRollBackCommittedReplacement() {
        val store = Store()
        val scheduler = Scheduler()
        val transaction = AlarmTransaction(store, scheduler)
        transaction.replace("id", registration("old"))
        scheduler.failCancel = "old"
        expectFailure<AlarmRetirementException> { transaction.replace("id", registration("new")) }
        assertEquals(AlarmJournal(registration("new"), null, registration("old")), store.read("id"))
        scheduler.failCancel = null
        transaction.recover("id")
        assertEquals(AlarmJournal(registration("new"), null), store.read("id"))
        assertEquals(setOf("new"), scheduler.registered)
    }

    @Test fun interruptedRollbackKeepsJournalForLaterRecovery() {
        val store = Store()
        val scheduler = Scheduler()
        val transaction = AlarmTransaction(store, scheduler)
        transaction.replace("id", registration("old"))
        scheduler.failRegistration = true
        scheduler.failCancel = "new"
        expectFailure<IllegalStateException> { transaction.replace("id", registration("new")) }
        assertEquals(AlarmJournal(registration("old"), registration("new")), store.read("id"))
        scheduler.failRegistration = false
        scheduler.failCancel = null
        transaction.recover("id")
        assertEquals(AlarmJournal(registration("old"), null), store.read("id"))
        assertEquals(setOf("old"), scheduler.registered)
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
