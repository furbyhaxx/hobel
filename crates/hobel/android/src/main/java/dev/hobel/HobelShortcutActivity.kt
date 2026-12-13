package dev.hobel

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle

/** Isolates the task-clearing flags Android applies to manifest shortcuts. */
class HobelShortcutActivity : Activity() {
    @Suppress("DEPRECATION")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        try {
            val action = intent?.action ?: return
            if (!action.matches(Regex("hobel\\.static\\.[a-z][a-z0-9_]{0,47}"))) return
            val info = packageManager.getActivityInfo(componentName, PackageManager.GET_META_DATA)
            val route = info.metaData?.getString(action) ?: return
            val target = packageManager.getLaunchIntentForPackage(packageName)?.component ?: return
            val view = Intent(Intent.ACTION_VIEW, Uri.parse(route)).setComponent(target)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
            startActivity(view)
        } catch (_: Exception) {
            // A missing or invalid packaged declaration cannot be forwarded.
        } finally {
            finish()
        }
    }
}
