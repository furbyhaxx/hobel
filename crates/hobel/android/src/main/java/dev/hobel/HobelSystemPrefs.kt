package dev.hobel

import android.content.Context
import android.content.res.Configuration
import android.database.ContentObserver
import android.os.Build
import android.os.Handler
import android.provider.Settings
import android.util.TypedValue

internal class HobelSystemPrefs(
    private val context: Context,
    handler: Handler,
    onChanged: () -> Unit,
) {
    private val resolver = context.contentResolver
    private val observer = object : ContentObserver(handler) {
        override fun onChange(selfChange: Boolean) = onChanged()
    }

    fun start() {
        try {
            resolver.registerContentObserver(
                Settings.Global.getUriFor(Settings.Global.ANIMATOR_DURATION_SCALE), false, observer,
            )
            resolver.registerContentObserver(
                Settings.Secure.getUriFor(HIGH_TEXT_CONTRAST), false, observer,
            )
        } catch (_: SecurityException) {
            // Configuration and resume still sample the settings on devices that deny observers.
        }
    }

    fun stop() = resolver.unregisterContentObserver(observer)

    fun sync(
        configuration: Configuration,
        initial: Boolean,
        forward: (Boolean, Float, Boolean, Boolean, Long, Long, IntArray?, Boolean, Boolean) -> Unit,
    ) {
        val reducedMotion = try {
            Settings.Global.getFloat(resolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
        } catch (_: SecurityException) {
            false
        }
        val increasedContrast = try {
            Settings.Secure.getInt(resolver, HIGH_TEXT_CONTRAST, 0) == 1
        } catch (_: RuntimeException) {
            false
        }
        val dark = (configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) ==
            Configuration.UI_MODE_NIGHT_YES
        val roundScreen = configuration.isScreenRound
        val lightAccent = if (Build.VERSION.SDK_INT >= 31) color(android.R.color.system_accent1_600) else null
        val darkAccent = if (Build.VERSION.SDK_INT >= 31) color(android.R.color.system_accent1_200) else null
        val fallback = if (lightAccent == null || darkAccent == null) themeAccent() else null
        forward(
            dark, configuration.fontScale, reducedMotion, increasedContrast,
            argb(lightAccent ?: fallback), argb(darkAccent ?: fallback),
            if (Build.VERSION.SDK_INT >= 31 && lightAccent != null && darkAccent != null) {
                dynamicPalette(lightAccent, darkAccent)
            } else null,
            roundScreen, initial,
        )
    }

    @android.annotation.TargetApi(31)
    private fun dynamicPalette(light: Int, dark: Int): IntArray? {
        // Two schemes, each in DynamicPalette role order. Never mix missing tones with defaults.
        return intArrayOf(
            light,
            color(android.R.color.system_accent2_600) ?: return null,
            color(android.R.color.system_accent3_600) ?: return null,
            color(android.R.color.system_neutral1_10) ?: return null,
            color(android.R.color.system_neutral1_900) ?: return null,
            color(android.R.color.system_neutral2_700) ?: return null,
            dark,
            color(android.R.color.system_accent2_200) ?: return null,
            color(android.R.color.system_accent3_200) ?: return null,
            color(android.R.color.system_neutral1_900) ?: return null,
            color(android.R.color.system_neutral1_100) ?: return null,
            color(android.R.color.system_neutral2_200) ?: return null,
        )
    }

    private fun themeAccent(): Int? {
        val value = TypedValue()
        if (!context.theme.resolveAttribute(android.R.attr.colorAccent, value, true)) return null
        return if (value.resourceId != 0) color(value.resourceId)
        else if (value.type in TypedValue.TYPE_FIRST_COLOR_INT..TypedValue.TYPE_LAST_COLOR_INT) value.data
        else null
    }

    private fun color(id: Int): Int? = try {
        context.getColorStateList(id).defaultColor
    } catch (_: android.content.res.Resources.NotFoundException) {
        null
    }

    private fun argb(color: Int?): Long = color?.toUInt()?.toLong() ?: -1L

    private companion object {
        const val HIGH_TEXT_CONTRAST = "high_text_contrast_enabled"
    }
}
