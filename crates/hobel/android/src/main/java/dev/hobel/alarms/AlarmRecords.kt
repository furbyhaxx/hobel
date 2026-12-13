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
    fun array(value: JSONArray): List<JSONObject> = (0 until value.length()).map { value.getJSONObject(it) }
}
