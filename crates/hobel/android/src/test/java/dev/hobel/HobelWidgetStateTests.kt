package dev.hobel

import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class HobelWidgetStateTests {
    private fun card(title: String) = JSONObject().put("title", title)
    private fun data() = JSONObject().put("overrides", JSONObject().put("1", card("one")).put("2", card("two")))

    @Test fun visibleTapSlotsSurviveFontChangesWhileHiddenRowsAreRetired() {
        assertEquals(3, HobelWidgetState.visibleRows(3, true, 1f))
        assertEquals(2, HobelWidgetState.visibleRows(3, true, 1.6f))
        assertEquals(1, HobelWidgetState.visibleRows(3, true, 2f))
        assertEquals(0, HobelWidgetState.visibleRows(0, true, 1f))
        assertEquals(0, HobelWidgetState.visibleRows(3, false, 1f))
    }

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

    @Test fun overlappingRestoreMovesEachOriginalExactlyOnce() {
        val state = data()
        repeat(2) { HobelWidgetState.restore(state, intArrayOf(1, 2), intArrayOf(2, 1), setOf(1, 2)) }
        val cards = state.getJSONObject("overrides")
        assertEquals("two", cards.getJSONObject("1").getString("title"))
        assertEquals("one", cards.getJSONObject("2").getString("title"))
    }

    @Test fun restoreDoesNotOverwriteNewLiveContent() {
        val state = data()
        HobelWidgetState.restore(state, intArrayOf(1), intArrayOf(2), setOf(2))
        assertEquals("two", state.getJSONObject("overrides").getJSONObject("2").getString("title"))
        assertFalse(state.getJSONObject("overrides").has("1"))
    }
}
