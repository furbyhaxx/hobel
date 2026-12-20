package dev.hobel

import org.junit.Assert.*
import org.junit.Test

class HobelSystemUiTests {
    private val lightStatusBit = 1 shl 13
    private val lightNavBit = 1 shl 4
    private val lightBarsMask = lightStatusBit or lightNavBit

    @Test fun autoTracksSystemNightMode() {
        assertTrue(HobelSystemUi.resolveLightAppearance(HobelSystemUi.ICONS_AUTO, systemNight = false))
        assertFalse(HobelSystemUi.resolveLightAppearance(HobelSystemUi.ICONS_AUTO, systemNight = true))
    }

    @Test fun explicitChoicesOverrideSystemNightMode() {
        // Android light-appearance flag means dark icons; light icons clear the flag.
        assertFalse(HobelSystemUi.resolveLightAppearance(HobelSystemUi.ICONS_LIGHT, systemNight = false))
        assertFalse(HobelSystemUi.resolveLightAppearance(HobelSystemUi.ICONS_LIGHT, systemNight = true))
        assertTrue(HobelSystemUi.resolveLightAppearance(HobelSystemUi.ICONS_DARK, systemNight = false))
        assertTrue(HobelSystemUi.resolveLightAppearance(HobelSystemUi.ICONS_DARK, systemNight = true))
    }

    @Test fun barsResolveIndependentlyAcrossLightTopDarkBottom() {
        val mask = HobelSystemUi.computeBarAppearanceMask(
            statusPolicy = HobelSystemUi.ICONS_DARK,
            navPolicy = HobelSystemUi.ICONS_LIGHT,
            systemNight = true,
            lightStatusBit = lightStatusBit,
            lightNavBit = lightNavBit,
        )
        assertEquals(lightStatusBit, mask)

        val reversed = HobelSystemUi.computeBarAppearanceMask(
            statusPolicy = HobelSystemUi.ICONS_LIGHT,
            navPolicy = HobelSystemUi.ICONS_DARK,
            systemNight = false,
            lightStatusBit = lightStatusBit,
            lightNavBit = lightNavBit,
        )
        assertEquals(lightNavBit, reversed)
    }

    @Test fun legacyVisibilityMergePreservesUnrelatedFlags() {
        val layoutAndImmersive = (1 shl 8) or (1 shl 10) or (1 shl 12) or (1 shl 2) or (1 shl 1)
        val withStatusOnly = HobelSystemUi.mergeLegacyBarVisibility(
            existing = layoutAndImmersive or lightNavBit,
            desiredAppearance = lightStatusBit,
            appearanceMask = lightBarsMask,
        )
        assertEquals(layoutAndImmersive or lightStatusBit, withStatusOnly)

        val cleared = HobelSystemUi.mergeLegacyBarVisibility(
            existing = withStatusOnly,
            desiredAppearance = 0,
            appearanceMask = lightBarsMask,
        )
        assertEquals(layoutAndImmersive, cleared)
    }
}
