package dev.hobel.alarms

import org.json.JSONArray
import org.json.JSONObject
import java.time.LocalDate
import java.util.UUID

internal object AlarmRecords {
    fun token(): String = UUID.randomUUID().toString()
    fun copy(value: JSONObject): JSONObject = JSONObject(value.toString())
    fun objectAt(parent: JSONObject, name: String): JSONObject = parent.optJSONObject(name) ?: JSONObject().also { parent.put(name, it) }
    fun entries(obj: JSONObject): List<Pair<String, JSONObject>> = obj.keys().asSequence().toList().map { it to obj.getJSONObject(it) }

    fun rule(json: JSONObject): AlarmWhen = when (json.getString("when")) {
        "at" -> AlarmWhen.At(json.getLong("millis"))
        "after" -> AlarmWhen.After(json.getLong("millis"))
        "once" -> AlarmWhen.Once(json.getInt("hour"), json.getInt("minute"))
        "daily" -> AlarmWhen.Daily(json.getInt("hour"), json.getInt("minute"))
        "weekly" -> AlarmWhen.Weekly(json.getInt("hour"), json.getInt("minute"), json.getInt("days"))
        else -> throw IllegalArgumentException("invalid alarm time")
    }

    fun due(due: AlarmDue, token: String = token()): JSONObject = JSONObject()
        .put("token", token).put("wall", due.wall)
        .apply {
            due.elapsed?.let { put("elapsed", it) }
            due.boot?.let { put("boot", it) }
            due.civil?.let { put("civil", it.toString()) }
        }

    fun next(record: JSONObject, now: AlarmTimePoint, consumed: String? = null): JSONObject {
        val date = consumed?.takeIf { it.isNotEmpty() }?.let(LocalDate::parse)
        return due(AlarmTime.next(rule(record), now, AlarmPlatform.zone(), date))
    }

    fun repeat(record: JSONObject) = record.getString("when") in listOf("daily", "weekly")

    fun wallFor(item: JSONObject, now: AlarmTimePoint): Long = AlarmTime.wallFor(
        AlarmDue(item.getLong("wall"), if (item.has("elapsed")) item.getLong("elapsed") else null,
            item.optString("boot"), null), now)

    fun restoreSnooze(item: JSONObject, now: AlarmTimePoint, lost: Boolean): JSONObject? {
        val original = item.getLong("wall")
        val due = wallFor(item, now)
        if (due <= now.wall && (lost || now.wall - due > AlarmTime.GRACE)) {
            if (!AlarmTime.recoverable(due, now.wall, item.optBoolean("recovered"))) return null
            return copy(item).put("wall", now.wall + 1000).put("recovered", true).apply {
                remove("elapsed"); remove("boot")
            }
        }
        if (item.has("elapsed") && item.optString("boot") != now.boot) return copy(item).apply { remove("elapsed"); remove("boot") }
        return if (kotlin.math.abs(original - due) < 1000) item else copy(item).put("wall", due)
    }

    fun earliest(record: JSONObject): Long {
        val next = record.optJSONObject("next")?.getLong("wall") ?: Long.MAX_VALUE
        val live = record.optJSONArray("live") ?: return next
        return array(live).filter { it.optString("state") == "Snoozed" }.fold(next) { due, alarm -> minOf(due, alarm.getLong("wall")) }
    }
    fun array(value: JSONArray): List<JSONObject> = (0 until value.length()).map { value.getJSONObject(it) }
}
