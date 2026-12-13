package dev.hobel

import org.json.JSONObject

internal object HobelWidgetState {
    fun prune(data: JSONObject, ids: Set<Int>) {
        val overrides = data.getJSONObject("overrides")
        val valid = ids.map { it.toString() }.toSet()
        overrides.keys().asSequence().toList().filter { it !in valid }.forEach { overrides.remove(it) }
    }

    fun restore(data: JSONObject, oldIds: IntArray, newIds: IntArray, live: Set<Int>) {
        val overrides = data.getJSONObject("overrides")
        oldIds.zip(newIds).forEach { (old, new) ->
            if (new in live && old != new && overrides.has(old.toString())) {
                if (!overrides.has(new.toString())) overrides.put(new.toString(), overrides.getJSONObject(old.toString()))
                overrides.remove(old.toString())
            }
        }
        prune(data, live)
    }
}
