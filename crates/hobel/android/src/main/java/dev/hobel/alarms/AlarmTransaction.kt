package dev.hobel.alarms

import org.json.JSONObject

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
    root: JSONObject,
    private val save: () -> Unit,
    private val register: (String, JSONObject, String) -> Unit,
    private val cancel: (JSONObject) -> Unit,
) {
    private val records = root.getJSONObject("records")
    private val staged = AlarmRecords.objectAt(root, "staged")
    private val retiring = AlarmRecords.objectAt(root, "retiring")

    fun replace(key: String, candidate: JSONObject) {
        check(!staged.has(key) && !retiring.has(key)) { "alarm transaction needs recovery" }
        val old = records.optJSONObject(key)
        val next = candidate.optJSONObject("next")
        val fresh = next?.takeUnless { it.getString("token") == old?.optJSONObject("next")?.getString("token") }
        AlarmReplacement.run(
            stage = { staged.put(key, candidate); save() },
            register = { if (fresh != null) register(key, fresh, candidate.getString("timing")) },
            promote = {
                records.put(key, candidate)
                staged.remove(key)
                if (old != null) retiring.put(key, old)
                save()
            },
            rollback = {
                if (old == null) records.remove(key) else records.put(key, old)
                retiring.remove(key)
                staged.put(key, candidate)
                fresh?.let(cancel)
                staged.remove(key)
                save()
            },
            retire = { if (old != null) retire(key, old) },
        )
    }

    fun cancel(key: String) {
        val old = records.optJSONObject(key) ?: return
        check(!staged.has(key) && !retiring.has(key)) { "alarm transaction needs recovery" }
        retiring.put(key, old)
        records.remove(key)
        save()
        retire(key, old)
    }

    private fun retire(key: String, old: JSONObject) {
        val keep = records.optJSONObject(key)
        val retained = mutableSetOf<String>()
        keep?.optJSONObject("next")?.let { retained.add(it.getString("token")) }
        keep?.optJSONArray("live")?.let { lives -> AlarmRecords.array(lives).forEach { retained.add(it.getString("token")) } }
        old.optJSONObject("next")?.takeUnless { it.getString("token") in retained }?.let(cancel)
        old.optJSONArray("live")?.let { lives -> AlarmRecords.array(lives).filter {
            it.optString("state") == "Snoozed" && it.getString("token") !in retained
        }.forEach(cancel) }
        retiring.remove(key)
        save()
    }

    fun recover() {
        for ((key, candidate) in AlarmRecords.entries(staged)) {
            val committed = records.optJSONObject(key)?.optJSONObject("next")
            candidate.optJSONObject("next")?.takeUnless { it.getString("token") == committed?.getString("token") }?.let(cancel)
            staged.remove(key)
            save()
        }
        for ((key, old) in AlarmRecords.entries(retiring)) retire(key, old)
    }
}
