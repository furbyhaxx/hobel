package dev.rune

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.provider.MediaStore
import android.view.View
import android.view.Window
import android.view.WindowInsetsController
import android.view.WindowManager
import android.window.BackEvent
import android.window.OnBackAnimationCallback
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher

/**
 * Default [Activity] hosting a full-screen edge-to-edge [RuneView].
 *
 * Reads the Rust shared library name from activity manifest meta-data `dev.rune.lib_name`
 * (defaulting to `rune_app`), requests [Window.FEATURE_NO_TITLE] so no system action bar covers
 * the edge-to-edge surface even when an app omits a `NoActionBar` theme, configures
 * `SOFT_INPUT_ADJUST_NOTHING` so soft keyboards report [dev.rune.RuneView] IME overlap without
 * resizing the layout viewport, forwards system preferences and lifecycle events, and delegates Back
 * presses to Rune (as `Key::Escape`). When Back is unconsumed, task-root activities move to the
 * back (preserving app state across launcher re-entry) while non-root activities finish.
 */
open class RuneActivity : Activity() {

    protected lateinit var runeView: RuneView
        private set

    private var clearBackCallback: (() -> Unit)? = null
    private var pendingPickRequestId: Long? = null
    private var pendingPickTree = false

    /** Override to supply the Rust cdylib name without manifest meta-data. */
    protected open fun nativeLibraryName(): String {
        @Suppress("DEPRECATION")
        val info = packageManager.getActivityInfo(componentName, PackageManager.GET_META_DATA)
        return info.metaData?.getString(META_LIB_NAME) ?: DEFAULT_LIB_NAME
    }

    @Suppress("DEPRECATION")
    private fun configureEdgeToEdge() {
        window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING)
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false)
        } else {
            window.decorView.systemUiVisibility = (
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                )
        }
        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
    }

    // Dark bar icons over light content, as iOS's default status bar style: Rune draws behind
    // transparent bars and follows the system's dark setting, whatever the window theme says.
    @Suppress("DEPRECATION")
    private fun applyBarAppearance(config: Configuration) {
        val light = (config.uiMode and Configuration.UI_MODE_NIGHT_MASK) != Configuration.UI_MODE_NIGHT_YES
        if (Build.VERSION.SDK_INT >= 30) {
            val mask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            window.insetsController?.setSystemBarsAppearance(if (light) mask else 0, mask)
        } else {
            val mask = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
            val flags = window.decorView.systemUiVisibility
            window.decorView.systemUiVisibility = if (light) flags or mask else flags and mask.inv()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        requestWindowFeature(Window.FEATURE_NO_TITLE)
        configureEdgeToEdge()
        RunePermissions.attach(this)
        RuneCapture.attach(this)
        RuneLocation.attach(this)
        runeView = RuneView(this, nativeLibraryName())
        runeView.onDocumentPick = { requestId, intent ->
            launchDocumentPicker(requestId, intent)
        }
        forwardOpenUrl(intent)
        if (savedInstanceState == null) RuneShare.receive(runeView, intent)
        setContentView(runeView)
        applyBarAppearance(resources.configuration)
        actionBar?.hide()
        RuneNotify.deliver(intent)

        when {
            Build.VERSION.SDK_INT >= 34 -> installPredictiveBack()
            Build.VERSION.SDK_INT == 33 -> {
                val callback = OnBackInvokedCallback {
                    if (!runeView.handleBack()) onUnhandledBack()
                }
                onBackInvokedDispatcher.registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_DEFAULT, callback,
                )
                clearBackCallback = { onBackInvokedDispatcher.unregisterOnBackInvokedCallback(callback) }
            }
        }
    }

    @android.annotation.TargetApi(34)
    private fun installPredictiveBack() {
        val callback = object : OnBackAnimationCallback {
            override fun onBackStarted(backEvent: BackEvent) {
                runeView.handleBackGesture(
                    RuneView.BackPhase.START,
                    backEvent.progress,
                    backEvent.swipeEdge,
                )
            }

            override fun onBackProgressed(backEvent: BackEvent) {
                runeView.handleBackGesture(
                    RuneView.BackPhase.PROGRESS,
                    backEvent.progress,
                    backEvent.swipeEdge,
                )
            }

            override fun onBackCancelled() {
                runeView.handleBackGesture(RuneView.BackPhase.CANCEL)
            }

            override fun onBackInvoked() {
                if (!runeView.handleBackGesture(RuneView.BackPhase.COMMIT)) onUnhandledBack()
            }
        }
        var registered = false
        runeView.onBackSync = {
            val enabled = runeView.canHandleBack()
            if (enabled != registered) {
                registered = enabled
                if (enabled) {
                    onBackInvokedDispatcher.registerOnBackInvokedCallback(
                        OnBackInvokedDispatcher.PRIORITY_DEFAULT, callback,
                    )
                } else {
                    onBackInvokedDispatcher.unregisterOnBackInvokedCallback(callback)
                }
            }
        }
        clearBackCallback = {
            runeView.onBackSync = null
            if (registered) onBackInvokedDispatcher.unregisterOnBackInvokedCallback(callback)
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        forwardOpenUrl(intent)
        RuneShare.receive(runeView, intent)
        RuneNotify.deliver(intent)
    }

    private fun forwardOpenUrl(intent: Intent?) {
        if (intent?.action == Intent.ACTION_VIEW) {
            intent.dataString?.let(runeView::handleOpenUrl)
        }
    }

    override fun onStart() {
        super.onStart()
        runeView.onStart()
    }

    override fun onResume() {
        super.onResume()
        runeView.onResume()
    }

    override fun onPause() {
        runeView.onPause()
        super.onPause()
    }

    override fun onStop() {
        runeView.onStop()
        super.onStop()
    }

    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (::runeView.isInitialized) runeView.onTrimMemory(level)
    }

    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onLowMemory() {
        super.onLowMemory()
        if (::runeView.isInitialized) runeView.onTrimMemory(android.content.ComponentCallbacks2.TRIM_MEMORY_COMPLETE)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        applyBarAppearance(newConfig)
        runeView.onLocalesChanged(newConfig.locales)
        runeView.onHostConfigurationChanged(newConfig)
    }

    /** Starts a document or photo picker on behalf of [runeView]. */
    protected open fun launchDocumentPicker(requestId: Long, intent: Intent) {
        pendingPickRequestId = requestId
        pendingPickTree = intent.action == Intent.ACTION_OPEN_DOCUMENT_TREE
        try {
            startPickerWithFallback(intent)
        } catch (e: ActivityNotFoundException) {
            pendingPickRequestId = null
            runeView.deliverDocumentPickError(
                requestId,
                e.message ?: "no Android document picker activity is available",
            )
        } catch (e: SecurityException) {
            pendingPickRequestId = null
            runeView.deliverDocumentPickError(
                requestId,
                e.message ?: "permission denied launching Android document picker",
            )
        }
    }

    @Suppress("DEPRECATION")
    private fun startPickerWithFallback(intent: Intent) {
        try {
            startActivityForResult(intent, REQUEST_CODE_DOCUMENT_PICK)
        } catch (e: ActivityNotFoundException) {
            if (intent.action != MediaStore.ACTION_PICK_IMAGES) throw e
            val fallback = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = intent.type
                if (intent.hasExtra(MediaStore.EXTRA_PICK_IMAGES_MAX)) putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
            }
            startActivityForResult(fallback, REQUEST_CODE_DOCUMENT_PICK)
        }
    }

    @Suppress("DEPRECATION")
    @Deprecated("Deprecated in Android 11; used to keep dev.rune free of AndroidX dependencies.")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (RuneCapture.deliver(this, requestCode, resultCode)) return
        if (requestCode == REQUEST_CODE_DOCUMENT_PICK) {
            val requestId = pendingPickRequestId
            pendingPickRequestId = null
            if (requestId != null) {
                if (pendingPickTree) runeView.onFolderPickActivityResult(requestId, resultCode, data)
                else runeView.onDocumentPickActivityResult(requestId, resultCode, data)
                return
            }
        }
        super.onActivityResult(requestCode, resultCode, data)
    }

    /**
     * Legacy fallback when a Back press reached Rune but was not consumed. Predictive Back at
     * the root with no Rune target goes directly to Android instead.
     *
     * Matches Android 12+'s root-activity Back behaviour: moves a task-root activity to the back
     * so the activity, [runeView], and Rust app state survive returning from the launcher, and
     * finishes non-root activities (or falls back to [finish] if the task cannot be moved).
     */
    protected open fun onUnhandledBack() {
        if (isTaskRoot && moveTaskToBack(true)) {
            return
        }
        finish()
    }

    @Suppress("DEPRECATION")
    @Deprecated("Deprecated in Android 13; kept for API < 33 fallback.")
    override fun onBackPressed() {
        if (!runeView.handleBack()) {
            onUnhandledBack()
        }
    }

    @Suppress("DEPRECATION")
    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        RunePermissions.deliver(this, requestCode, permissions, grantResults)
    }

    override fun onDestroy() {
        clearBackCallback?.invoke()
        clearBackCallback = null
        RuneNotify.detach(this)
        RuneCapture.detach(this)
        RuneLocation.detach(this)
        RunePermissions.detach(this)
        runeView.onDestroy()
        super.onDestroy()
    }

    companion object {
        const val META_LIB_NAME: String = "dev.rune.lib_name"
        const val DEFAULT_LIB_NAME: String = "rune_app"
        private const val REQUEST_CODE_DOCUMENT_PICK: Int = 0x5255
    }
}
