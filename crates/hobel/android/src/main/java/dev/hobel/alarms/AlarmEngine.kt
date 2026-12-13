package dev.hobel.alarms

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.nio.charset.StandardCharsets
import java.text.DateFormat
import java.util.Date

internal class AlarmFailure(val code: String, message: String = code) : Exception(message)

internal class AlarmEngine(private val context: Context) {
    private val storage = AlarmStorage(context)
    private val scheduler = AndroidAlarmScheduler(context)
    private val device = storage.device()
    private val privateRoot = if (storage.unlocked()) storage.privateData() else null
    private val deviceRecords = device.getJSONObject("records")
    private val privateRecords = privateRoot?.getJSONObject("records")
    private val details = privateRoot?.let { AlarmRecords.objectAt(it, "details") }

    private data class Row(val key: String, val record: JSONObject, val clock: Boolean)

    private fun rows(): List<Row> = AlarmRecords.entries(deviceRecords).map { Row(it.first, it.second, true) } +
        (privateRecords?.let { AlarmRecords.entries(it).map { entry -> Row(entry.first, entry.second, false) } } ?: emptyList())
    private fun save(clock: Boolean) = if (clock) storage.writeDevice(device) else storage.writePrivate(privateRoot!!)
    private fun records(clock: Boolean) = if (clock) deviceRecords else privateRecords ?: throw AlarmFailure("Failed", "device locked")
    private fun root(clock: Boolean) = if (clock) device else privateRoot ?: throw AlarmFailure("Failed", "device locked")
    private fun detail(row: Row): JSONObject? = details?.optJSONObject(row.key + ":" + row.record.optString("revision"))
    private fun byId(id: String): Row? = rows().firstOrNull { detail(it)?.optString("id") == id }
    private fun requireRow(id: String): Row = byId(id) ?: throw AlarmFailure("Missing")
    private fun format(wall: Long): String = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(wall))

    fun next(request: JSONObject): String = format(AlarmRecords.next(request, AlarmPlatform.now(context)).getLong("wall"))
    fun list(): JSONArray = JSONArray().apply { rows().forEach { put(entry(it)) } }
    fun exactAllowed() = scheduler.exactAllowed()

    fun arm(request: JSONObject, clock: Boolean): JSONObject {
        if (!storage.unlocked()) throw AlarmFailure("Failed", "device locked")
        val id = request.getString("id")
        require(id.isNotBlank() && id.toByteArray(StandardCharsets.UTF_8).size <= 1024) { "invalid id" }
        val old = byId(id)
        require(old == null || old.clock == clock) { "id already used by another alarm kind" }
        if (old == null && rows().size >= 128) throw AlarmFailure("Invalid", "alarm limit reached")
        val timing = if (clock) "ExactWhileIdle" else request.optString("timing", "Flexible")
        require(timing in listOf("Flexible", "WhileIdle", "Exact", "ExactWhileIdle")) { "invalid timing" }
        if ((clock || timing.startsWith("Exact")) && !scheduler.exactAllowed()) throw AlarmFailure("ExactAccessRequired")
        if (clock && !HobelAlarmService.allowed(context)) throw AlarmFailure("NotificationsBlocked")
        if (!clock && !dev.hobel.HobelNotify.allowed(context, request.optBoolean("sound"))) throw AlarmFailure("NotificationsBlocked")
        val candidate = JSONObject()
        for (name in listOf("when", "hour", "minute", "days", "millis")) if (request.has(name)) candidate.put(name, request.get(name))
        candidate.put("revision", AlarmRecords.token()).put("clock", clock).put("timing", timing)
        candidate.put("enabled", true).put("state", "Armed").put("outcome", "").put("warning", "")
        candidate.put("live", JSONArray())
        if (clock) {
            val tone = request.optString("tone", "system")
            require(tone == "system" || tone == "silent" || tone.matches(Regex("[a-z][a-z0-9_]*"))) { "invalid tone" }
            val vibrate = request.optBoolean("vibrate", true)
            require(tone != "silent" || vibrate) { "select sound or vibration" }
            val snooze = request.optInt("snooze_minutes", 10)
            val ring = request.optInt("ring_minutes", 15)
            require(snooze in 1..60 && ring in 1..60) { "invalid alarm duration" }
            candidate.put("tone", tone).put("vibrate", vibrate).put("snooze_minutes", snooze).put("ring_minutes", ring)
        } else candidate.put("sound", request.optBoolean("sound"))
        candidate.put("next", AlarmRecords.next(candidate, AlarmPlatform.now(context)))
        val info = JSONObject().put("id", id).put("label", request.optString("label")).put("body", request.optString("body"))
        require(candidate.toString().toByteArray(StandardCharsets.UTF_8).size + info.toString().toByteArray(StandardCharsets.UTF_8).size <= 8192) { "alarm record too large" }
        val key = old?.key ?: AlarmRecords.token()
        val detailKey = key + ":" + candidate.getString("revision")
        details!!.put(detailKey, info)
        storage.writePrivate(privateRoot!!)
        if (!root(clock).has("boot")) root(clock).put("boot", AlarmPlatform.boot(context))
        try {
            replace(key, candidate, old?.record, clock)
        } catch (error: Exception) {
            if (error is AlarmRetirementException && clock) HobelAlarmService.changed(context)
            if (error !is AlarmRetirementException) {
                try { details.remove(detailKey); storage.writePrivate(privateRoot) } catch (cleanup: Exception) { error.addSuppressed(cleanup) }
            }
            throw error
        }
        details.keys().asSequence().toList().filter { it.startsWith("$key:") && it != detailKey }.forEach { details.remove(it) }
        storage.writePrivate(privateRoot)
        if (old != null && (old.record.optJSONArray("live")?.length() ?: 0) > 0) HobelAlarmService.changed(context)
        return entry(Row(key, candidate, clock))
    }

    private fun replace(key: String, candidate: JSONObject, old: JSONObject?, clock: Boolean) {
        val staged = AlarmRecords.objectAt(root(clock), "staged")
        check(!staged.has(key) && !AlarmRecords.objectAt(root(clock), "retiring").has(key)) { "alarm transaction needs recovery" }
        val next = candidate.optJSONObject("next")
        val previousNext = old?.optJSONObject("next")
        val same = next != null && previousNext?.optString("token") == next.optString("token")
        AlarmReplacement.run(
            stage = { staged.put(key, candidate); save(clock) },
            register = { if (!same) next?.let { scheduler.register(key, it, clock, candidate.getString("timing")) } },
            promote = {
                records(clock).put(key, candidate)
                staged.remove(key)
                if (old != null) AlarmRecords.objectAt(root(clock), "retiring").put(key, old)
                save(clock)
            },
            rollback = {
                if (old == null) records(clock).remove(key) else records(clock).put(key, old)
                AlarmRecords.objectAt(root(clock), "retiring").remove(key)
                if (!same) scheduler.cancel(next)
                staged.remove(key)
                save(clock)
            },
            retire = {
                if (old != null) {
                    cancelRegistrations(old, candidate)
                    AlarmRecords.objectAt(root(clock), "retiring").remove(key)
                    save(clock)
                }
            },
        )
    }

    private fun cancelRegistrations(record: JSONObject, keep: JSONObject? = null) {
        val retained = mutableSetOf<String>()
        keep?.optJSONObject("next")?.let { retained.add(it.getString("token")) }
        keep?.optJSONArray("live")?.let { lives -> AlarmRecords.array(lives).forEach { retained.add(it.getString("token")) } }
        record.optJSONObject("next")?.takeUnless { retained.contains(it.getString("token")) }?.let { scheduler.cancel(it) }
        record.optJSONArray("live")?.let { lives -> AlarmRecords.array(lives).filter {
            it.optString("state") == "Snoozed" && !retained.contains(it.getString("token"))
        }.forEach { scheduler.cancel(it) } }
    }

    fun cancel(id: String) {
        val row = byId(id) ?: return
        records(row.clock).remove(row.key)
        save(row.clock)
        if (row.clock) HobelAlarmService.changed(context)
        details?.let { values ->
            values.keys().asSequence().toList().filter { it.startsWith(row.key + ":") }.forEach { values.remove(it) }
            storage.writePrivate(privateRoot!!)
        }
        cancelRegistrations(row.record)
    }

    fun enabled(id: String, enabled: Boolean): JSONObject {
        val row = requireRow(id)
        if (row.record.getBoolean("enabled") == enabled) return entry(row)
        val changed = AlarmRecords.copy(row.record)
        changed.put("enabled", enabled).put("state", if (enabled) "Armed" else "Disabled")
        changed.put("live", JSONArray())
        if (enabled) {
            if ((row.clock || changed.getString("timing").startsWith("Exact")) && !scheduler.exactAllowed()) throw AlarmFailure("ExactAccessRequired")
            if (row.clock && !HobelAlarmService.allowed(context)) throw AlarmFailure("NotificationsBlocked")
            if (!row.clock && !dev.hobel.HobelNotify.allowed(context, changed.optBoolean("sound"))) throw AlarmFailure("NotificationsBlocked")
            changed.put("next", AlarmRecords.next(changed, AlarmPlatform.now(context)))
        } else changed.remove("next")
        try { replace(row.key, changed, row.record, row.clock) }
        catch (error: AlarmRetirementException) {
            if (row.clock) HobelAlarmService.changed(context)
            throw error
        }
        if (row.clock) HobelAlarmService.changed(context)
        return entry(Row(row.key, changed, row.clock))
    }

    fun active(): List<Ring> {
        val now = AlarmPlatform.now(context)
        val result = mutableListOf<Pair<String, Ring>>()
        for (row in rows().filter { it.clock }) {
            val lives = AlarmRecords.array(row.record.getJSONArray("live"))
            for (live in lives) {
                if (live.optString("state") !in listOf("Starting", "Ringing")) continue
                if (live.optString("boot") != now.boot || live.getLong("deadline") <= now.elapsed) {
                    event(live.getString("token"), "missed")
                    continue
                }
                result.add(row.key to Ring(live.getString("token"), live.getLong("wall"), live.getLong("deadline"),
                    row.record.getString("tone"), row.record.getBoolean("vibrate"), row.record.getInt("snooze_minutes")))
            }
        }
        return result.sortedWith(compareBy<Pair<String, Ring>> { it.second.due }.thenBy { it.first }.thenBy { it.second.token }).map { it.second }
    }

    fun fire(token: String) {
        val now = AlarmPlatform.now(context)
        val row = rows().firstOrNull { row ->
            row.record.optJSONObject("next")?.optString("token") == token ||
                row.record.optJSONArray("live")?.let { lives -> AlarmRecords.array(lives).any { it.optString("state") == "Snoozed" && it.optString("token") == token } } == true
        } ?: return
        val record = row.record
        if (!record.optBoolean("enabled")) return
        var fired = record.optJSONObject("next")?.takeIf { it.optString("token") == token }
        val live = record.optJSONArray("live") ?: JSONArray().also { record.put("live", it) }
        val retained = JSONArray()
        for (item in AlarmRecords.array(live)) {
            if (item.optString("state") == "Snoozed" && item.optString("token") == token) fired = item
            else retained.put(item)
        }
        val occurrence = fired ?: return
        if (occurrence.has("civil")) record.put("consumed", occurrence.getString("civil"))
        if (record.optJSONObject("next")?.optString("token") == token) record.remove("next")
        record.put("live", retained)
        if (row.clock) {
            val deadline = Math.addExact(now.elapsed, record.getInt("ring_minutes") * 60_000L)
            occurrence.put("state", "Starting").put("deadline", deadline).put("boot", now.boot)
            retained.put(occurrence)
            record.put("state", "Starting")
        } else {
            record.put("state", "Consumed").put("outcome", "Interrupted")
        }
        if (!AlarmRecords.repeat(record) && !row.clock) record.put("enabled", false)
        save(row.clock)
        if (row.clock) {
            HobelAlarmService.stopPreview()
            try {
                context.startForegroundService(android.content.Intent(context, HobelAlarmService::class.java).putExtra("token", token))
                HobelAlarmService.changed(context)
            } catch (_: Exception) {
                event(token, "failed")
            }
        }
        if (AlarmRecords.repeat(record) && record.optJSONObject("next") == null) {
            try {
                val candidate = AlarmRecords.copy(record)
                candidate.put("next", AlarmRecords.next(candidate, now, record.optString("consumed")))
                replace(row.key, candidate, record, row.clock)
            } catch (_: Exception) {
                record.put("warning", "Next occurrence could not be armed")
                save(row.clock)
            }
        }
        if (!row.clock) {
            val info = detail(row)
            val posted = info != null && dev.hobel.HobelNotify.postReminder(context, info.optString("id"), info.optString("label"), info.optString("body"), record.optBoolean("sound"))
            val current = records(false).optJSONObject(row.key) ?: return
            current.put("outcome", if (posted) "Posted" else "Blocked")
            save(false)
        }
    }

    fun event(token: String, event: String): Boolean {
        val now = AlarmPlatform.now(context)
        val row = rows().firstOrNull { row -> row.clock && row.record.optJSONArray("live")?.let { lives ->
            AlarmRecords.array(lives).any { it.optString("token") == token && it.optString("state") in listOf("Starting", "Ringing") }
        } == true } ?: return false
        val record = row.record
        val live = record.getJSONArray("live")
        val item = AlarmRecords.array(live).first { it.getString("token") == token }
        val expired = item.optString("boot") != now.boot || item.getLong("deadline") <= now.elapsed
        if (expired && event !in listOf("missed", "failed")) return event(token, "missed").let { false }
        val occurrence: Occurrence = if (item.getString("state") == "Starting") {
            Occurrence.Starting(token, item.getLong("wall"), item.getLong("deadline"))
        } else Occurrence.Ringing(token, item.getLong("wall"), item.getLong("deadline"))
        when (event) {
            "ready" -> {
                if (occurrence is Occurrence.Ringing) return true
                val transition = AlarmOccurrence.step(occurrence, OccurrenceEvent.Ready(token, now.elapsed))
                if (transition.state !is Occurrence.Ringing || transition.state == occurrence) return false
                item.put("state", "Ringing")
                record.put("state", "Ringing")
            }
            "snooze" -> return snooze(row, item, now)
            "dismiss", "missed", "failed" -> {
                val input = when (event) {
                    "dismiss" -> OccurrenceEvent.Dismiss(token)
                    "missed" -> OccurrenceEvent.Expire(token, maxOf(now.elapsed, item.getLong("deadline")))
                    else -> OccurrenceEvent.Fail(token)
                }
                if (AlarmOccurrence.step(occurrence, input).state !is Occurrence.Finished) return false
                val remaining = JSONArray()
                AlarmRecords.array(live).filter { it.getString("token") != token }.forEach { remaining.put(it) }
                record.put("live", remaining).put("outcome", when (event) { "dismiss" -> "Dismissed"; "missed" -> "Missed"; else -> "Failed" })
                record.put("state", if (record.has("next")) "Armed" else if (remaining.length() > 0) "Snoozed" else record.getString("outcome"))
                if (!AlarmRecords.repeat(record) && remaining.length() == 0 && !record.has("next")) record.put("enabled", false)
            }
            "audio_failed", "fallback", "focus_lost", "playing" -> record.put("warning", when (event) {
                "audio_failed" -> "Audio failed"; "fallback" -> "Using fallback tone"; "focus_lost" -> "Audio focus lost"; else -> ""
            })
            else -> return false
        }
        save(true)
        HobelAlarmService.changed(context)
        if (event == "missed" || event == "failed") HobelAlarmService.missed(context, token)
        return true
    }

    private fun snooze(row: Row, item: JSONObject, now: AlarmTimePoint): Boolean {
        if (!scheduler.exactAllowed()) return false
        val record = row.record
        if (AlarmRecords.objectAt(device, "staged_snooze").has(row.key) || AlarmRecords.objectAt(device, "retiring").has(row.key)) return false
        val original = AlarmRecords.copy(record)
        val due = AlarmTime.next(AlarmWhen.After(record.getInt("snooze_minutes") * 60_000L), now, AlarmPlatform.zone())
        val snoozed = AlarmRecords.due(due).put("state", "Snoozed")
        val next = record.optJSONObject("next")
        if (next != null && next.getLong("wall") <= due.wall) {
            snoozed.put("wall", next.getLong("wall"))
            snoozed.remove("elapsed")
            snoozed.remove("boot")
            if (next.has("civil")) snoozed.put("civil", next.getString("civil"))
        }
        val staged = AlarmRecords.objectAt(device, "staged_snooze")
        staged.put(row.key, snoozed)
        save(true)
        try {
            scheduler.register(row.key, snoozed, true, record.getString("timing"))
            val lives = JSONArray()
            AlarmRecords.array(record.getJSONArray("live")).filter { it.getString("token") != item.getString("token") }.forEach { lives.put(it) }
            lives.put(snoozed)
            record.put("live", lives).put("state", "Snoozed")
            if (next != null && next.getLong("wall") <= due.wall) {
                record.remove("next")
                AlarmRecords.objectAt(device, "retiring").put(row.key, JSONObject().put("next", next))
            }
            staged.remove(row.key)
            save(true)
        } catch (error: Exception) {
            records(true).put(row.key, original)
            AlarmRecords.objectAt(device, "retiring").remove(row.key)
            try { scheduler.cancel(snoozed); staged.remove(row.key); save(true) } catch (_: Exception) { }
            return false
        }
        HobelAlarmService.changed(context)
        if (next != null && next.getLong("wall") <= due.wall) {
            try {
                scheduler.cancel(next)
                AlarmRecords.objectAt(device, "retiring").remove(row.key)
                save(true)
            } catch (error: Exception) {
                android.util.Log.e("Hobel", "could not retire coalesced alarm", error)
            }
        }
        return true
    }

    fun reconcile(reason: String) {
        for (clock in listOf(true, false)) {
            if (!clock && privateRoot == null) continue
            val root = root(clock)
            val staged = AlarmRecords.objectAt(root, "staged")
            for ((key, candidate) in AlarmRecords.entries(staged)) {
                val next = candidate.optJSONObject("next")
                val committed = records(clock).optJSONObject(key)?.optJSONObject("next")
                if (next?.optString("token") != committed?.optString("token")) scheduler.cancel(next)
                staged.remove(key)
                save(clock)
            }
            val retiring = AlarmRecords.objectAt(root, "retiring")
            for ((key, previous) in AlarmRecords.entries(retiring)) {
                cancelRegistrations(previous, records(clock).optJSONObject(key))
                retiring.remove(key)
                save(clock)
            }
            if (clock) {
                val stagedSnooze = AlarmRecords.objectAt(root, "staged_snooze")
                for ((key, candidate) in AlarmRecords.entries(stagedSnooze)) {
                    scheduler.cancel(candidate)
                    stagedSnooze.remove(key)
                    save(true)
                }
            }
        }
        val now = AlarmPlatform.now(context)
        for (row in rows().sortedBy { it.record.optJSONObject("next")?.optLong("wall", Long.MAX_VALUE) ?: Long.MAX_VALUE }) {
            val record = row.record
            if (!record.optBoolean("enabled")) continue
            val root = root(row.clock)
            val bootChanged = root.optString("boot") != now.boot
            val lost = bootChanged || reason == "package" || reason == "time"
            if (row.clock && bootChanged) {
                val keep = JSONArray()
                for (item in AlarmRecords.array(record.getJSONArray("live"))) {
                    if (item.optString("state") == "Snoozed") {
                        val wall = item.getLong("wall")
                        if (wall > now.wall || now.wall - wall <= 300_000) {
                            if (wall <= now.wall) item.put("wall", now.wall + 1000).put("recovered", true)
                            item.remove("elapsed")
                            item.remove("boot")
                            keep.put(item)
                        } else record.put("outcome", "Missed")
                    } else record.put("outcome", "Missed")
                }
                record.put("live", keep)
                if (keep.length() == 0 && !record.has("next")) {
                    record.put("state", "Missed")
                    if (!AlarmRecords.repeat(record)) record.put("enabled", false)
                }
                save(true)
            }
            if (!record.optBoolean("enabled")) continue
            if ((row.clock || record.getString("timing").startsWith("Exact")) && !scheduler.exactAllowed()) {
                if (record.optString("state") != "Blocked" || record.optString("warning") != "Exact alarm access required") {
                    record.put("state", "Blocked").put("warning", "Exact alarm access required")
                    save(row.clock)
                }
                continue
            }
            if (row.clock) {
                for (item in AlarmRecords.array(record.getJSONArray("live"))) {
                    if (item.optString("state") == "Snoozed") {
                        if (reason == "time" && item.has("elapsed") && item.optString("boot") == now.boot) {
                            item.put("wall", Math.addExact(now.wall, Math.subtractExact(item.getLong("elapsed"), now.elapsed)))
                            save(true)
                        }
                        scheduler.register(row.key, item, true, record.getString("timing"))
                    }
                }
            }
            val old = record.optJSONObject("next")
            if (old == null) {
                val snoozed = row.clock && AlarmRecords.array(record.getJSONArray("live")).any { it.optString("state") == "Snoozed" }
                if (AlarmRecords.repeat(record) && !snoozed) {
                    val candidate = AlarmRecords.copy(record)
                    candidate.put("next", AlarmRecords.next(record, now, record.optString("consumed")))
                    candidate.put("state", "Armed")
                    replace(row.key, candidate, record, row.clock)
                }
                continue
            }
            if (reason == "foreground" && !bootChanged && record.optString("state") != "Blocked") {
                scheduler.register(row.key, old, row.clock, record.getString("timing"))
                continue
            }
            val candidate = AlarmRecords.copy(record)
            var due = AlarmRecords.copy(old)
            val rule = record.getString("when")
            val wall = if (old.has("elapsed") && old.optString("boot") == now.boot) {
                Math.addExact(now.wall, Math.subtractExact(old.getLong("elapsed"), now.elapsed))
            } else old.getLong("wall")
            val overdue = wall <= now.wall
            if (reason == "zone" && !bootChanged && rule in listOf("once", "daily", "weekly")) {
                due = AlarmRecords.next(record, now, record.optString("consumed"))
            } else if (lost && overdue) {
                if (row.clock && now.wall - wall <= 300_000 && !old.optBoolean("recovered")) {
                    due.put("wall", now.wall + 1000).put("token", AlarmRecords.token()).put("recovered", true)
                    due.remove("elapsed")
                } else {
                    candidate.put("outcome", "Missed")
                    if (AlarmRecords.repeat(record)) due = AlarmRecords.next(record, now, old.optString("civil"))
                    else {
                        candidate.remove("next")
                        candidate.put("enabled", false).put("state", "Missed")
                        replace(row.key, candidate, record, row.clock)
                        if (row.clock) HobelAlarmService.missed(context, old.getString("token"))
                        continue
                    }
                }
            } else if ((reason == "time" || reason == "zone") && !overdue && rule in listOf("once", "daily", "weekly")) {
                due = AlarmRecords.next(record, now, record.optString("consumed"))
            } else if (old.has("elapsed") && old.optString("boot") == now.boot) {
                due.put("wall", wall)
            }
            if (due.optString("token") == old.optString("token")) due.put("token", AlarmRecords.token())
            candidate.put("next", due).put("state", "Armed").put("warning", "")
            try {
                replace(row.key, candidate, record, row.clock)
            } catch (_: SecurityException) {
                record.put("state", "Blocked").put("warning", "Exact alarm access required")
                save(row.clock)
            }
        }
        if (device.optString("boot") != now.boot) {
            device.put("boot", now.boot)
            storage.writeDevice(device)
        }
        privateRoot?.let {
            if (it.optString("boot") != now.boot) {
                it.put("boot", now.boot)
                storage.writePrivate(it)
            }
        }
    }

    private fun entry(row: Row): JSONObject {
        val record = row.record
        val info = detail(row)
        val snoozed = record.optJSONArray("live")?.let { lives -> AlarmRecords.array(lives).filter { it.optString("state") == "Snoozed" }.minByOrNull { it.getLong("wall") } }
        val next = listOfNotNull(snoozed, record.optJSONObject("next")).minByOrNull { it.getLong("wall") }
        val live = record.optJSONArray("live")?.let { AlarmRecords.array(it).firstOrNull { r -> r.optString("state") in listOf("Starting", "Ringing") } }
        return JSONObject().put("id", info?.optString("id") ?: "").put("key", row.key)
            .put("label", info?.optString("label") ?: "").put("next", if (next == null) "" else format(next.getLong("wall")))
            .put("state", live?.optString("state") ?: record.optString("state"))
            .put("outcome", record.optString("outcome")).put("warning", record.optString("warning"))
            .put("enabled", record.optBoolean("enabled")).put("clock", row.clock)
            .put("hour", record.optInt("hour")).put("minute", record.optInt("minute")).put("days", record.optInt("days"))
            .put("tone", record.optString("tone", "system")).put("vibrate", record.optBoolean("vibrate"))
            .put("snooze_minutes", record.optInt("snooze_minutes", 10)).put("ring_minutes", record.optInt("ring_minutes", 15))
            .apply { if (live != null) put("occurrence", live.getString("token")) }
    }
}
