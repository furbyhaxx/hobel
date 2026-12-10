package dev.hobel

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.ActivityInfo
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager

internal object HobelSystemUi {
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
