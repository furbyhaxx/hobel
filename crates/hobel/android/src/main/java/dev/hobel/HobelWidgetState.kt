package dev.hobel

import org.json.JSONObject

internal object HobelWidgetState {
    fun visibleRows(count: Int, expanded: Boolean, fontScale: Float): Int = minOf(count, when {
        !expanded -> 0
        fontScale >= 2f -> 1
        fontScale >= 1.4f -> 2
        else -> 3
    })

    fun prune(data: JSONObject, ids: Set<Int>) {
        val overrides = data.getJSONObject("overrides")
        val valid = ids.map { it.toString() }.toSet()
        overrides.keys().asSequence().toList().filter { it !in valid }.forEach { overrides.remove(it) }
    }

    fun restore(data: JSONObject, oldIds: IntArray, newIds: IntArray, live: Set<Int>) {
        val overrides = data.getJSONObject("overrides")
        val mapping = oldIds.zip(newIds).filter { (old, new) -> old != new && new in live }
        val signature = mapping.joinToString(",") { "${it.first}:${it.second}" }
        if (signature != data.optString("lastRestore")) {
            // Snapshot before writing: a destination may itself be a source.
            val cards = mapping.map { (old, new) -> new.toString() to overrides.optJSONObject(old.toString()) }
            mapping.forEach { overrides.remove(it.first.toString()) }
            cards.forEach { (new, card) -> if (card != null && !overrides.has(new)) overrides.put(new, card) }
            data.put("lastRestore", signature)
        }
        prune(data, live)
    }
}
