package dev.hobel

import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class HobelWidgetStateTests {
    private fun card(title: String) = JSONObject().put("title", title)
    private fun data() = JSONObject().put("overrides", JSONObject().put("1", card("one")).put("2", card("two")))

    @Test fun restoreIsPairedAndIdempotent() {
        val state = data()
        HobelWidgetState.restore(state, intArrayOf(1, 2), intArrayOf(10, 20), setOf(10, 20))
        HobelWidgetState.restore(state, intArrayOf(1, 2), intArrayOf(10, 20), setOf(10, 20))
        val cards = state.getJSONObject("overrides")
        assertEquals("one", cards.getJSONObject("10").getString("title"))
        assertEquals("two", cards.getJSONObject("20").getString("title"))
        assertEquals(2, cards.length())
    }

    @Test fun removedIdsCannotReturnWhenReused() {
        val state = data()
        HobelWidgetState.prune(state, setOf(2))
        HobelWidgetState.prune(state, setOf(1, 2))
        assertFalse(state.getJSONObject("overrides").has("1"))
        assertEquals("two", state.getJSONObject("overrides").getJSONObject("2").getString("title"))
    }

    @Test fun restoreDoesNotOverwriteNewLiveContent() {
        val state = data()
        HobelWidgetState.restore(state, intArrayOf(1), intArrayOf(2), setOf(2))
        assertEquals("two", state.getJSONObject("overrides").getJSONObject("2").getString("title"))
        assertFalse(state.getJSONObject("overrides").has("1"))
    }
}
