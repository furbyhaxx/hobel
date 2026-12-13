package dev.hobel.alarms

internal data class AlarmRegistration(val token: String, val due: AlarmDue, val clock: Boolean, val timing: String)
internal data class AlarmJournal(
    val committed: AlarmRegistration?,
    val staged: AlarmRegistration?,
    val retiring: AlarmRegistration? = null,
)

internal interface AlarmJournalStore {
    fun read(key: String): AlarmJournal?
    fun write(key: String, journal: AlarmJournal)
    fun remove(key: String)
}

internal interface AlarmPlatformScheduler {
    fun register(registration: AlarmRegistration)
    fun cancel(registration: AlarmRegistration)
}

internal class AlarmRetirementException(cause: Exception) : Exception("replacement committed but old registration could not be retired", cause)

internal object AlarmReplacement {
    fun run(stage: () -> Unit, register: () -> Unit, promote: () -> Unit, rollback: () -> Unit, retire: () -> Unit) {
        stage()
        try {
            register()
            promote()
        } catch (failure: Exception) {
            try { rollback() } catch (rollbackFailure: Exception) { failure.addSuppressed(rollbackFailure) }
            throw failure
        }
        try { retire() } catch (failure: Exception) { throw AlarmRetirementException(failure) }
    }
}

internal class AlarmTransaction(
    private val store: AlarmJournalStore,
    private val scheduler: AlarmPlatformScheduler,
) {
    fun replace(key: String, candidate: AlarmRegistration) {
        require(key.isNotEmpty() && candidate.token.isNotEmpty())
        val old = store.read(key) ?: AlarmJournal(null, null)
        check(old.staged == null && old.retiring == null) { "unrecovered alarm transaction" }
        require(old.committed?.token != candidate.token) { "replacement must have a fresh token" }
        AlarmReplacement.run(
            stage = { store.write(key, old.copy(staged = candidate)) },
            register = { scheduler.register(candidate) },
            promote = { store.write(key, AlarmJournal(candidate, null, old.committed)) },
            rollback = {
                scheduler.cancel(candidate)
                store.write(key, old)
            },
            retire = {
                old.committed?.let {
                    scheduler.cancel(it)
                    store.write(key, AlarmJournal(candidate, null))
                }
            },
        )
    }

    fun cancel(key: String) {
        val old = store.read(key) ?: return
        store.remove(key)
        old.staged?.let { scheduler.cancel(it) }
        old.retiring?.let { scheduler.cancel(it) }
        old.committed?.let { scheduler.cancel(it) }
    }

    fun recover(key: String) {
        val journal = store.read(key) ?: return
        var remaining = journal
        journal.staged?.let {
            scheduler.cancel(it)
            remaining = remaining.copy(staged = null)
            store.write(key, remaining)
        }
        remaining.retiring?.let {
            scheduler.cancel(it)
            remaining = remaining.copy(retiring = null)
            store.write(key, remaining)
        }
    }
}
