package dev.hobel

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.ComponentName
import android.content.pm.ActivityInfo
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Color
import android.hardware.input.InputManager
import android.os.Build
import android.os.Bundle
import android.provider.MediaStore
import android.view.InputDevice
import android.view.View
import android.view.Window
import android.view.WindowInsetsController
import android.view.WindowManager
import android.window.BackEvent
import android.window.OnBackAnimationCallback
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher

/**
 * Default [Activity] hosting a full-screen edge-to-edge [HobelView].
 *
 * Reads the Rust shared library name from activity manifest meta-data `dev.hobel.lib_name`
 * (defaulting to `hobel_app`), requests [Window.FEATURE_NO_TITLE] so no system action bar covers
 * the edge-to-edge surface even when an app omits a `NoActionBar` theme, configures
 * `SOFT_INPUT_ADJUST_NOTHING` so soft keyboards report [dev.hobel.HobelView] IME overlap without
 * resizing the layout viewport, forwards system preferences and lifecycle events, and delegates Back
 * presses to Hobel (as `Key::Escape`). When Back is unconsumed, task-root activities move to the
 * back (preserving app state across launcher re-entry) while non-root activities finish.
 */
open class HobelActivity : Activity() {

    protected lateinit var hobelView: HobelView
        private set
    private lateinit var folds: HobelFolds
    private lateinit var inputManager: InputManager
    private val keyboardListener = object : InputManager.InputDeviceListener {
        override fun onInputDeviceAdded(deviceId: Int) = syncHardwareKeyboard()
        override fun onInputDeviceRemoved(deviceId: Int) = syncHardwareKeyboard()
        override fun onInputDeviceChanged(deviceId: Int) = syncHardwareKeyboard()
    }

    private fun syncHardwareKeyboard(config: Configuration = resources.configuration) {
        val exposed = config.keyboard != Configuration.KEYBOARD_NOKEYS &&
            config.hardKeyboardHidden == Configuration.HARDKEYBOARDHIDDEN_NO
        val present = exposed || inputManager.inputDeviceIds.any { id ->
            val device = inputManager.getInputDevice(id) ?: return@any false
            !device.isVirtual && device.keyboardType == InputDevice.KEYBOARD_TYPE_ALPHABETIC &&
                (Build.VERSION.SDK_INT < 29 || device.isExternal)
        }
        hobelView.onHardwareKeyboardChanged(present)
    }

    private var clearBackCallback: (() -> Unit)? = null
    private var pendingPickRequestId: Long? = null
    private var pendingPickTree = false

    /** Override to supply the Rust cdylib name without manifest meta-data. */
    protected open fun nativeLibraryName(): String {
        @Suppress("DEPRECATION")
        val component = if (componentName.className == INSPECT_ACTIVITY) {
            ComponentName(packageName, "dev.hobel.HobelActivity")
        } else {
            componentName
        }
        val info = packageManager.getActivityInfo(component, PackageManager.GET_META_DATA)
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

    // Dark bar icons over light content, as iOS's default status bar style: Hobel draws behind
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

    internal fun supportsWideColor(): Boolean =
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && resources.configuration.isScreenWideColorGamut

    internal fun applyWideColor(enabled: Boolean) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        if (enabled) {
            window.colorMode = ActivityInfo.COLOR_MODE_WIDE_COLOR_GAMUT
        } else if (window.colorMode == ActivityInfo.COLOR_MODE_WIDE_COLOR_GAMUT) {
            window.colorMode = ActivityInfo.COLOR_MODE_DEFAULT
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        requestWindowFeature(Window.FEATURE_NO_TITLE)
        configureEdgeToEdge()
        HobelPermissions.attach(this)
        HobelCapture.attach(this)
        HobelLocation.attach(this)
        hobelView = HobelView(this, nativeLibraryName())
        inputManager = getSystemService(InputManager::class.java)!!
        inputManager.registerInputDeviceListener(keyboardListener, null)
        syncHardwareKeyboard()
        folds = HobelFolds(this, hobelView)
        val debuggable = (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0
        if (debuggable && intent?.component?.className == INSPECT_ACTIVITY) {
            // The debug manifest protects this alias with android.permission.DUMP.
            val port = intent.getIntExtra("hobel.inspect.port", 0)
            val token = intent.getStringExtra("hobel.inspect.token")
            if (token != null) hobelView.startInspector(debuggable, port, token)
        }
        hobelView.onDocumentPick = { requestId, intent ->
            launchDocumentPicker(requestId, intent)
        }
        if (savedInstanceState == null) {
            forwardOpenUrl(intent)
            HobelShare.receive(hobelView, intent)
        }
        setContentView(hobelView)
        applyBarAppearance(resources.configuration)
        actionBar?.hide()
        HobelNotify.deliver(intent)

        when {
            Build.VERSION.SDK_INT >= 34 -> installPredictiveBack()
            Build.VERSION.SDK_INT == 33 -> {
                val callback = OnBackInvokedCallback {
                    if (!hobelView.handleBack()) onUnhandledBack()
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
                hobelView.handleBackGesture(
                    HobelView.BackPhase.START,
                    backEvent.progress,
                    backEvent.swipeEdge,
                )
            }

            override fun onBackProgressed(backEvent: BackEvent) {
                hobelView.handleBackGesture(
                    HobelView.BackPhase.PROGRESS,
                    backEvent.progress,
                    backEvent.swipeEdge,
                )
            }

            override fun onBackCancelled() {
                hobelView.handleBackGesture(HobelView.BackPhase.CANCEL)
            }

            override fun onBackInvoked() {
                if (!hobelView.handleBackGesture(HobelView.BackPhase.COMMIT)) onUnhandledBack()
            }
        }
        var registered = false
        hobelView.onBackSync = {
            val enabled = hobelView.canHandleBack()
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
            hobelView.onBackSync = null
            if (registered) onBackInvokedDispatcher.unregisterOnBackInvokedCallback(callback)
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        forwardOpenUrl(intent)
        HobelShare.receive(hobelView, intent)
        HobelNotify.deliver(intent)
    }

    private fun forwardOpenUrl(intent: Intent?) {
        if (intent?.action == Intent.ACTION_VIEW) {
            intent.dataString?.let(hobelView::handleOpenUrl)
        } else if (intent?.action == HobelHomeWidgets.WIDGET_TAP) {
            try {
                intent.getStringExtra(HobelHomeWidgets.ROUTE)?.let(hobelView::handleOpenUrl)
            } catch (_: android.os.BadParcelableException) { return }
        }
    }

    override fun onStart() {
        super.onStart()
        hobelView.onStart()
        folds.start()
    }

    override fun onResume() {
        super.onResume()
        hobelView.onResume()
    }

    override fun onPause() {
        hobelView.onPause()
        super.onPause()
    }

    override fun onStop() {
        folds.stop()
        hobelView.onStop()
        super.onStop()
    }

    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (::hobelView.isInitialized) hobelView.onTrimMemory(level)
    }

    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onLowMemory() {
        super.onLowMemory()
        if (::hobelView.isInitialized) hobelView.onTrimMemory(android.content.ComponentCallbacks2.TRIM_MEMORY_COMPLETE)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        applyBarAppearance(newConfig)
        hobelView.onLocalesChanged(newConfig.locales)
        hobelView.onHostConfigurationChanged(newConfig)
        syncHardwareKeyboard(newConfig)
        folds.onConfigurationChanged()
    }

    /** Starts a document or photo picker on behalf of [hobelView]. */
    protected open fun launchDocumentPicker(requestId: Long, intent: Intent) {
        pendingPickRequestId = requestId
        pendingPickTree = intent.action == Intent.ACTION_OPEN_DOCUMENT_TREE
        try {
            startPickerWithFallback(intent)
        } catch (e: ActivityNotFoundException) {
            pendingPickRequestId = null
            hobelView.deliverDocumentPickError(
                requestId,
                e.message ?: "no Android document picker activity is available",
            )
        } catch (e: SecurityException) {
            pendingPickRequestId = null
            hobelView.deliverDocumentPickError(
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
    @Deprecated("Deprecated in Android 11; used to keep dev.hobel free of AndroidX dependencies.")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (HobelCapture.deliver(this, requestCode, resultCode)) return
        if (requestCode == REQUEST_CODE_DOCUMENT_PICK) {
            val requestId = pendingPickRequestId
            pendingPickRequestId = null
            if (requestId != null) {
                if (pendingPickTree) hobelView.onFolderPickActivityResult(requestId, resultCode, data)
                else hobelView.onDocumentPickActivityResult(requestId, resultCode, data)
                return
            }
        }
        super.onActivityResult(requestCode, resultCode, data)
    }

    /**
     * Legacy fallback when a Back press reached Hobel but was not consumed. Predictive Back at
     * the root with no Hobel target goes directly to Android instead.
     *
     * Matches Android 12+'s root-activity Back behaviour: moves a task-root activity to the back
     * so the activity, [hobelView], and Rust app state survive returning from the launcher, and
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
        if (!hobelView.handleBack()) {
            onUnhandledBack()
        }
    }

    @Suppress("DEPRECATION")
    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        HobelPermissions.deliver(this, requestCode, permissions, grantResults)
    }

    override fun onDestroy() {
        clearBackCallback?.invoke()
        clearBackCallback = null
        HobelNotify.detach(this)
        HobelCapture.detach(this)
        HobelLocation.detach(this)
        HobelPermissions.detach(this)
        folds.stop()
        inputManager.unregisterInputDeviceListener(keyboardListener)
        hobelView.onDestroy()
        super.onDestroy()
    }

    companion object {
        private const val INSPECT_ACTIVITY = "dev.hobel.HobelInspect"

        const val META_LIB_NAME: String = "dev.hobel.lib_name"
        const val DEFAULT_LIB_NAME: String = "hobel_app"
        private const val REQUEST_CODE_DOCUMENT_PICK: Int = 0x5255
    }
}
