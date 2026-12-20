package dev.hobel

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager

internal object HobelSystemUi {
    const val ICONS_AUTO = 0
    const val ICONS_LIGHT = 1
    const val ICONS_DARK = 2

    fun sanitizeIconPolicy(code: Int): Int = when (code) {
        ICONS_LIGHT, ICONS_DARK -> code
        else -> ICONS_AUTO
    }

    fun resolveLightAppearance(policy: Int, systemNight: Boolean): Boolean = when (policy) {
        ICONS_LIGHT -> false
        ICONS_DARK -> true
        else -> !systemNight
    }

    fun computeBarAppearanceMask(
        statusPolicy: Int,
        navPolicy: Int,
        systemNight: Boolean,
        lightStatusBit: Int,
        lightNavBit: Int,
    ): Int {
        var flags = 0
        if (resolveLightAppearance(statusPolicy, systemNight)) flags = flags or lightStatusBit
        if (resolveLightAppearance(navPolicy, systemNight)) flags = flags or lightNavBit
        return flags
    }

    fun mergeLegacyBarVisibility(existing: Int, desiredAppearance: Int, appearanceMask: Int): Int =
        (existing and appearanceMask.inv()) or (desiredAppearance and appearanceMask)

    // Android's "light" bar appearance flags (APPEARANCE_LIGHT_* / SYSTEM_UI_FLAG_LIGHT_*) mean a
    // light bar background with dark icons. ICONS_LIGHT clears the flag (light icons); ICONS_DARK
    // sets the flag (dark icons); ICONS_AUTO follows Configuration.uiMode.
    @Suppress("DEPRECATION")
    fun applyBarAppearanceIfNeeded(
        activity: Activity,
        config: Configuration,
        statusPolicy: Int,
        navPolicy: Int,
        lastApplied: Int?,
        force: Boolean = false,
    ): Int? {
        val window = activity.window
        val systemNight = (config.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
        if (Build.VERSION.SDK_INT >= 30) {
            val desired = computeBarAppearanceMask(
                statusPolicy,
                navPolicy,
                systemNight,
                WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS,
                WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS,
            )
            if (!force && lastApplied == desired) return desired
            val controller = window.insetsController ?: return null
            val mask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            controller.setSystemBarsAppearance(desired, mask)
            return desired
        }
        val mask = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
        val desired = computeBarAppearanceMask(
            statusPolicy,
            navPolicy,
            systemNight,
            View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR,
            View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR,
        )
        val existing = window.decorView.systemUiVisibility
        val merged = mergeLegacyBarVisibility(existing, desired, mask)
        if (merged != existing) {
            window.decorView.systemUiVisibility = merged
        }
        return desired
    }

    fun openSettings(context: Context, activity: Activity?): Boolean {
        val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null))
        if (activity == null) intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        return try {
            (activity ?: context).startActivity(intent)
            true
        } catch (_: RuntimeException) {
            false
        }
    }

    fun keepAwake(activity: Activity, on: Boolean) {
        val flag = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
        if (on) activity.window.addFlags(flag) else activity.window.clearFlags(flag)
    }

    fun orientation(activity: Activity, orientation: Int) {
        val requested = when (orientation) {
            1 -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
            2 -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            else -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
        try {
            if (activity.requestedOrientation != requested) activity.requestedOrientation = requested
        } catch (_: IllegalStateException) {
            // Android 8 can reject an orientation request for a non-fullscreen activity.
        }
    }

    @Suppress("DEPRECATION")
    fun bars(activity: Activity, mode: Int) {
        val window = activity.window
        if (Build.VERSION.SDK_INT >= 30) {
            val controller = window.insetsController ?: return
            val mask = WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars()
            controller.systemBarsBehavior = if (mode == 2) WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                else WindowInsetsController.BEHAVIOR_SHOW_BARS_BY_SWIPE
            if (mode == 0) controller.show(mask) else controller.hide(mask)
        } else {
            val hide = View.SYSTEM_UI_FLAG_FULLSCREEN or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
            val immersive = View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
            val flags = window.decorView.systemUiVisibility and (hide or immersive).inv()
            window.decorView.systemUiVisibility = flags or when (mode) {
                1 -> hide
                2 -> hide or immersive
                else -> 0
            }
        }
    }
}
