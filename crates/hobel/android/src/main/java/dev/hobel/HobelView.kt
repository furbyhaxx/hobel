package dev.hobel

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.res.Configuration
import android.graphics.PixelFormat
import android.graphics.Rect
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.Handler
import android.os.LocaleList
import android.os.Looper
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.text.InputType
import android.util.SparseArray
import android.view.Choreographer
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.ViewConfiguration
import android.view.ViewStructure
import android.view.WindowInsets
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeProvider
import android.view.autofill.AutofillValue
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import java.io.File
import java.io.IOException

/**
 * Native Android [SurfaceView] hosting one Hobel [LayerHost], driven on demand by [Choreographer].
 *
 * Loads [libName] via [System.loadLibrary] (which triggers `JNI_OnLoad` from `hobel::android_main!`),
 * forwards surface lifecycle, touch pointers (including batched historical samples), the system
 * long-press timeout, display density, system-bar/cutout insets, separate IME keyboard inset,
 * dark mode, and back navigation to Rust, and tears down the GPU swapchain synchronously inside
 * [surfaceDestroyed].
 */
open class HobelView(
    context: Context,
    libName: String,
) : SurfaceView(context), SurfaceHolder.Callback, Choreographer.FrameCallback {

    private val mainHandler = Handler(Looper.getMainLooper())
    private var messageDialogs: HobelDialogs? = HobelDialogs()
    private var biometrics: HobelBiometrics? = HobelBiometrics()
    private val connectivity = HobelConnectivity(context, mainHandler)
    private val spellChecker = HobelSpellChecker(context)
    private var screenOrientation: Int? = null
    private var systemBars: Int? = null
    private var statusBarAppearance: Int = HobelSystemUi.ICONS_AUTO
    private var navigationBarAppearance: Int = HobelSystemUi.ICONS_AUTO
    private var appliedBarAppearance: Int? = null
    private var barAppearanceFromNative = false
    private val applyDisplay = Runnable { applyDisplayRequests() }
    private var frameScheduled = false
    private var surfaceTranslucent = false
    private var imeEnabled = false
    private var imeConnection: HobelInputConnection? = null
    private var imeInputType: Int = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
    private var imeOptions: Int = EditorInfo.IME_FLAG_NO_EXTRACT_UI or EditorInfo.IME_FLAG_NO_FULLSCREEN
    private val wakeRunnable = Runnable { nativeWake() }
    private val inspectWakeRunnable = Runnable { nativeInspectWake() }
    private val timerWakeRunnable = Runnable { nativeWake() }
    private var a11yWakeRunnable: Runnable? = null
    private val clipboard: HobelClipboard
    private val selectionOverlay: HobelSelectionOverlay
    private val accessibilityManager: AccessibilityManager? =
        context.getSystemService(Context.ACCESSIBILITY_SERVICE) as? AccessibilityManager
    private val tmpRect = Rect()
    private val tmpLocation = IntArray(2)
    private var touchIdsAndTools = IntArray(32)
    private var touchAxes = FloatArray(16 * TOUCH_AXES)
    private var touchTimes = LongArray(16)
    private val systemPrefs = HobelSystemPrefs(context, mainHandler) { syncSystemPreferences() }
    private var pointerConfiguration = ViewConfiguration.get(context)
    internal var onBackSync: (() -> Unit)? = null

    private val a11yProvider = object : AccessibilityNodeProvider() {
        override fun createAccessibilityNodeInfo(virtualViewId: Int): AccessibilityNodeInfo? {
            val info = nativeA11yCreateNodeInfo(virtualViewId) ?: return null
            if (virtualViewId == HOST_VIEW_ID) {
                makeRootPassive(info)
            } else {
                applyNodeFlags(info)
            }
            return info
        }

        override fun findFocus(focus: Int): AccessibilityNodeInfo? {
            val info = nativeA11yFindFocus(focus) ?: return null
            applyNodeFlags(info)
            return info
        }

        override fun performAction(
            virtualViewId: Int,
            action: Int,
            arguments: Bundle?,
        ): Boolean {
            if (virtualViewId == HOST_VIEW_ID &&
                (action == AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS ||
                    action == AccessibilityNodeInfo.ACTION_CLEAR_ACCESSIBILITY_FOCUS)
            ) {
                return false
            }
            return nativeA11yPerformAction(virtualViewId, action, arguments)
        }
    }

    /**
     * Optional launcher for Android document and photo pickers.
     *
     * [HobelActivity] wires this automatically. An embedding host with its own [Activity] sets
     * this callback, starts `intent` for a result, and forwards the outcome back via
     * [onDocumentPickActivityResult], [deliverDocumentPick], [deliverDocumentPickCancelled],
     * or [deliverDocumentPickError].
     */
    var onDocumentPick: ((requestId: Long, intent: Intent) -> Unit)? = null

    private val authSession = HobelAuthSession(::nativeAuthSessionResult)
    private var destroyed = false
    private val autofillBridge = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) HobelAutofill(this) else null

    init {
        System.loadLibrary(libName)
        connectivity.start()
        HobelNotify.attach(context)
        HobelCredentials.attach(context)
        HobelMediaService.attach(context)
        clipboard = HobelClipboard.getOrCreate(context)
        selectionOverlay = HobelSelectionOverlay(
            hostView = this,
            onHandleGrab = { kind, xPx, yPx -> nativeSelectionHandleGrab(kind, xPx, yPx) },
            onHandleMove = { xPx, yPx -> nativeSelectionHandleMove(xPx, yPx) },
            onHandleRelease = { nativeSelectionHandleRelease() },
            onCaretTap = { nativeSelectionCaretTap() },
            onToolbarAction = { action -> nativeSelectionToolbarAction(action) },
        )
        holder.addCallback(this)
        isFocusable = true
        isFocusableInTouchMode = true
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) importantForAutofill = IMPORTANT_FOR_AUTOFILL_YES
        if (Build.VERSION.SDK_INT >= 30) {
            HobelImeAnimation.install(this, ::dispatchInsets)
        } else {
            setOnApplyWindowInsetsListener { _, insets -> dispatchInsets(insets) }
        }
        syncSystemPreferences(initial = true)
        val app = context.applicationContext
        nativeAttachMediaContext(app)
        HobelJobService.attach(app)
        nativeInit(
            app.filesDir.absolutePath,
            app.cacheDir.absolutePath,
            app.noBackupFilesDir?.absolutePath,
            app.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS)?.absolutePath,
            resources.configuration.locales.toLanguageTags(),
        )
        syncLongPressTimeout()
        syncTouchSettings()
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        connectivity.start()
        appliedBarAppearance = null
        postDisplayRequests()
        systemPrefs.start()
        syncSystemPreferences()
        requestApplyInsets()
    }

    override fun onDetachedFromWindow() {
        imeConnection = null
        systemPrefs.stop()
        connectivity.stop()
        mainHandler.removeCallbacks(applyDisplay)
        biometrics?.cancel()
        selectionOverlay.dismissAll()
        messageDialogs?.dismissAll()
        super.onDetachedFromWindow()
    }

    override fun onWindowFocusChanged(hasWindowFocus: Boolean) {
        super.onWindowFocusChanged(hasWindowFocus)
        if (hasWindowFocus) {
            appliedBarAppearance = null
            postDisplayRequests()
        }
        nativeFocusChanged(hasWindowFocus)
    }

    override fun onProvideAutofillVirtualStructure(structure: ViewStructure, flags: Int) {
        super.onProvideAutofillVirtualStructure(structure, flags)
        if (!destroyed && autofillBridge?.enabled == true) nativeProvideAutofillStructure(structure)
    }

    override fun autofill(values: SparseArray<AutofillValue>) {
        if (!destroyed) autofillBridge?.apply(values) { ids, text ->
            if (!destroyed) nativeApplyAutofill(ids, text)
        }
    }

    private fun addAutofillField(
        structure: ViewStructure, index: Int, count: Int, id: Int,
        left: Int, top: Int, right: Int, bottom: Int, inputType: Int,
        focused: Boolean, visible: Boolean, hints: Array<String>, value: String,
    ) {
        autofillBridge?.addField(structure, index, count, id, left, top, right, bottom, inputType, focused, visible, hints, value)
    }

    private fun autofillEntered(id: Int, left: Int, top: Int, right: Int, bottom: Int) {
        autofillBridge?.entered(id, left, top, right, bottom)
    }

    private fun autofillExited(id: Int) { autofillBridge?.exited(id) }
    private fun autofillValueChanged(id: Int, value: String) { autofillBridge?.valueChanged(id, value) }
    private fun autofillCommit() { autofillBridge?.commit() }

    override fun getAccessibilityNodeProvider(): AccessibilityNodeProvider = a11yProvider

    override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(info)
        makeRootPassive(info)
    }

    override fun dispatchHoverEvent(event: MotionEvent): Boolean {
        if (accessibilityManager?.isTouchExplorationEnabled == true &&
            nativeA11yHover(event.actionMasked, event.x, event.y)
        ) {
            return true
        }
        return super.dispatchHoverEvent(event)
    }

    override fun onHoverEvent(event: MotionEvent): Boolean =
        forwardPointerHover(event) || super.onHoverEvent(event)

    private fun forwardPointerHover(event: MotionEvent): Boolean {
        if (accessibilityManager?.isTouchExplorationEnabled == true ||
            !event.isFromSource(InputDevice.SOURCE_CLASS_POINTER)
        ) return false
        forwardPointer(event)
        return true
    }

    private fun makeRootPassive(info: AccessibilityNodeInfo) {
        info.isFocusable = false
        info.isFocused = false
        info.isClickable = false
        info.isLongClickable = false
        info.removeAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_FOCUS)
        info.removeAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_CLICK)
        info.removeAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_ACCESSIBILITY_FOCUS)
        info.removeAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_CLEAR_ACCESSIBILITY_FOCUS)
        if (Build.VERSION.SDK_INT >= 28) {
            info.isScreenReaderFocusable = false
            val title = info.contentDescription
            if (!title.isNullOrEmpty() && info.paneTitle.isNullOrEmpty()) {
                info.paneTitle = title
            }
        }
        info.contentDescription = null
    }

    private fun applyNodeFlags(info: AccessibilityNodeInfo) {
        if (Build.VERSION.SDK_INT < 28) return
        val cls = info.className?.toString() ?: return
        if (cls != "android.widget.TextView" &&
            cls != "android.view.View" &&
            cls != "android.widget.ImageView"
        ) {
            return
        }
        tmpRect.setEmpty()
        info.getBoundsInScreen(tmpRect)
        val hasBounds =
            tmpRect.left != 0 || tmpRect.top != 0 || tmpRect.right != 0 || tmpRect.bottom != 0
        getLocationOnScreen(tmpLocation)
        val clickable =
            info.actionList.contains(AccessibilityNodeInfo.AccessibilityAction.ACTION_CLICK)
        val flags = nativeA11yNodeFlags(
            cls,
            tmpRect.left - tmpLocation[0],
            tmpRect.top - tmpLocation[1],
            tmpRect.right - tmpLocation[0],
            tmpRect.bottom - tmpLocation[1],
            hasBounds,
            info.contentDescription?.toString(),
            info.text?.toString(),
            info.childCount,
            info.isFocusable,
            clickable,
        )
        if ((flags and FLAG_SCREEN_READER_FOCUSABLE) != 0) {
            info.isScreenReaderFocusable = true
        }
        if ((flags and FLAG_HEADING) != 0) {
            info.isHeading = true
        }
    }

    override fun onCheckIsTextEditor(): Boolean = imeEnabled

    override fun onCreateInputConnection(outAttrs: EditorInfo): InputConnection? {
        imeConnection = null
        outAttrs.contentMimeTypes = null
        if (!imeEnabled) {
            return null
        }
        outAttrs.inputType = imeInputType
        outAttrs.imeOptions = imeOptions
        val sel = nativeGetSelection()
        if (sel != null && sel.size >= 2) {
            outAttrs.initialSelStart = sel[0]
            outAttrs.initialSelEnd = sel[1]
        }
        if (Build.VERSION.SDK_INT >= 30) {
            val text = nativeGetWindowText()
            if (text != null) {
                outAttrs.setInitialSurroundingText(text)
            }
        }
        val types = nativeGetContentMimeTypes()
        outAttrs.contentMimeTypes = types
        val connection = HobelInputConnection(this, types)
        imeConnection = connection
        outAttrs.initialCapsMode = connection.getCursorCapsMode(imeInputType)
        return connection
    }

    /**
     * Called by Rust (UI thread) after frames or lifecycle changes when text input enables,
     * disables, switches editor kind, resets composition (including paragraph changes), or
     * re-shows after a tap on a focused field.
     */
    fun setImeState(enabled: Boolean, restart: Boolean, inputType: Int, imeOptions: Int) {
        val wasEnabled = imeEnabled
        if (!enabled || restart) imeConnection = null
        imeEnabled = enabled
        if (enabled) {
            imeInputType = inputType
            this.imeOptions = imeOptions
        }
        val imm = context.getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager
            ?: return
        if (enabled) {
            if (!hasFocus()) {
                requestFocus()
            }
            if (!wasEnabled || restart) {
                imm.restartInput(this)
            }
            if (!imm.showSoftInput(this, 0)) {
                post {
                    if (imeEnabled && windowToken != null) {
                        if (!hasFocus()) {
                            requestFocus()
                        }
                        imm.restartInput(this)
                        imm.showSoftInput(this, 0)
                    }
                }
            }
        } else if (wasEnabled) {
            windowToken?.let { token ->
                imm.hideSoftInputFromWindow(token, 0)
            }
            if (restart) {
                imm.restartInput(this)
            }
        }
    }

    /**
     * Called by Rust (UI thread) after frames when the active paragraph window's UTF-16 selection
     * or composing span changes without requiring `restartInput`.
     */
    fun updateImeSelection(selStart: Int, selEnd: Int, composingStart: Int, composingEnd: Int) {
        if (!imeEnabled) return
        val imm = context.getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager
            ?: return
        imm.updateSelection(this, selStart, selEnd, composingStart, composingEnd)
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        if (dispatchKeyDown(event)) {
            return true
        }
        return super.onKeyDown(keyCode, event)
    }

    override fun onKeyUp(keyCode: Int, event: KeyEvent): Boolean {
        if (dispatchKeyUp(event)) {
            return true
        }
        return super.onKeyUp(keyCode, event)
    }

    // Before Android 13, Back reaches views as a key: close an open text toolbar before the
    // keyboard or the app sees it, as TextView does. Later versions use the overlay's callback.
    override fun onKeyPreIme(keyCode: Int, event: KeyEvent): Boolean {
        if (keyCode == KeyEvent.KEYCODE_BACK && selectionOverlay.toolbarShown) {
            val state = keyDispatcherState
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                state?.startTracking(event, this)
                return true
            }
            if (event.action == KeyEvent.ACTION_UP) {
                state?.handleUpEvent(event)
                if (event.isTracking && !event.isCanceled) {
                    selectionOverlay.dismissToolbar()
                    return true
                }
            }
        }
        return super.onKeyPreIme(keyCode, event)
    }

    @Suppress("DEPRECATION")
    override fun onKeyMultiple(keyCode: Int, repeatCount: Int, event: KeyEvent): Boolean {
        if (keyCode == KeyEvent.KEYCODE_UNKNOWN) {
            val chars = event.characters
            if (!chars.isNullOrEmpty()) {
                nativeCommitText(chars)
                return true
            }
        }
        return super.onKeyMultiple(keyCode, repeatCount, event)
    }

    internal fun acceptsImeContent(connection: HobelInputConnection): Boolean =
        imeConnection === connection && isAttachedToWindow && hasFocus()

    internal fun closeImeConnection(connection: HobelInputConnection) {
        if (imeConnection === connection) imeConnection = null
    }

    internal fun onImeContent(
        connection: HobelInputConnection, bytes: ByteArray, mime: String, label: String?, link: String?,
    ) {
        if (acceptsImeContent(connection)) nativeCommitContent(bytes, mime, label, link)
    }

    internal fun onImeCommitText(text: String) {
        nativeCommitText(text)
    }

    internal fun onImeSetComposingText(text: String, newCursorPosition: Int) {
        nativeSetComposingText(text, newCursorPosition)
    }

    internal fun onImeSetComposingRegion(start: Int, end: Int) {
        nativeSetComposingRegion(start, end)
    }

    internal fun onImeFinishComposingText() {
        nativeFinishComposingText()
    }

    internal fun onImeSetSelection(start: Int, end: Int) {
        nativeSetSelection(start, end)
    }

    internal fun onImeDeleteSurroundingText(beforeLength: Int, afterLength: Int) {
        nativeDeleteSurroundingText(beforeLength, afterLength)
    }

    internal fun onImeDeleteSurroundingTextInCodePoints(beforeLength: Int, afterLength: Int) {
        nativeDeleteSurroundingTextInCodePoints(beforeLength, afterLength)
    }

    internal fun onImeGetTextBeforeCursor(n: Int): String? {
        return nativeGetTextBeforeCursor(n)
    }

    internal fun onImeGetTextAfterCursor(n: Int): String? {
        return nativeGetTextAfterCursor(n)
    }

    internal fun onImeGetSelectedText(): String? {
        return nativeGetSelectedText()
    }

    internal fun onImeGetWindowText(): String? {
        return nativeGetWindowText()
    }

    internal fun onImeGetSelection(): IntArray? {
        return nativeGetSelection()
    }

    internal fun onImeEditorAction(editorAction: Int): Boolean {
        return nativeEditorAction(editorAction)
    }

    @Suppress("DEPRECATION")
    internal fun onImeKeyEvent(event: KeyEvent): Boolean {
        return when (event.action) {
            KeyEvent.ACTION_DOWN -> dispatchKeyDown(event)
            KeyEvent.ACTION_UP -> dispatchKeyUp(event)
            KeyEvent.ACTION_MULTIPLE -> {
                if (event.keyCode == KeyEvent.KEYCODE_UNKNOWN) {
                    val chars = event.characters
                    if (!chars.isNullOrEmpty()) {
                        nativeCommitText(chars)
                        return true
                    }
                }
                false
            }
            else -> false
        }
    }

    private fun dispatchKeyDown(event: KeyEvent): Boolean {
        return nativeKeyDown(
            event.keyCode,
            event.metaState,
            event.unicodeChar,
            event.getUnicodeChar(0),
            event.repeatCount > 0,
        )
    }

    private fun dispatchKeyUp(event: KeyEvent): Boolean {
        return nativeKeyUp(
            event.keyCode,
            event.metaState,
            event.unicodeChar,
            event.getUnicodeChar(0),
        )
    }

    private fun density(): Float {
        val d = resources.displayMetrics.density
        return if (d.isFinite() && d > 0f) d else 1f
    }

    private fun isDarkMode(): Boolean {
        val mask = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
        return mask == Configuration.UI_MODE_NIGHT_YES
    }

    private fun syncTouchSettings() {
        nativeTouchSettings(pointerConfiguration.scaledTouchSlop, resources.displayMetrics.density, ViewConfiguration.getDoubleTapTimeout())
    }

    private fun syncLongPressTimeout() {
        nativeLongPressTimeout(ViewConfiguration.getLongPressTimeout())
    }

    private fun syncSystemPreferences(
        configuration: Configuration = resources.configuration,
        initial: Boolean = false,
    ): Unit = systemPrefs.sync(configuration, initial, ::nativeSystemPreferences)

    private fun dispatchInsets(insets: WindowInsets): WindowInsets {
        val scale = density()
        if (Build.VERSION.SDK_INT >= 30) {
            val bars = insets.getInsets(
                WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout(),
            )
            val ime = insets.getInsets(WindowInsets.Type.ime())
            nativeInsets(bars.top, bars.right, bars.bottom, bars.left, ime.bottom, scale)
            return WindowInsets.CONSUMED
        }
        @Suppress("DEPRECATION")
        val bottom = insets.systemWindowInsetBottom
        @Suppress("DEPRECATION")
        val stableBottom = insets.stableInsetBottom
        val imeBottom = if (bottom > stableBottom) bottom else 0
        @Suppress("DEPRECATION")
        nativeInsets(
            insets.systemWindowInsetTop,
            insets.systemWindowInsetRight,
            minOf(bottom, stableBottom),
            insets.systemWindowInsetLeft,
            imeBottom,
            scale,
        )
        @Suppress("DEPRECATION")
        return insets.consumeSystemWindowInsets()
    }

    override fun performClick(): Boolean {
        super.performClick()
        return true
    }

    private fun isMouse(event: MotionEvent): Boolean =
        event.pointerCount > 0 && event.getToolType(0) == MotionEvent.TOOL_TYPE_MOUSE

    private fun forwardPointer(event: MotionEvent) {
        val action = if (event.actionMasked == MotionEvent.ACTION_UP && event.flags and FLAG_CANCELED != 0) {
            MotionEvent.ACTION_CANCEL
        } else {
            event.actionMasked
        }
        nativePointer(action, event.x, event.y, event.buttonState, event.actionButton, event.metaState)
    }

    override fun onGenericMotionEvent(event: MotionEvent): Boolean = when (event.actionMasked) {
        MotionEvent.ACTION_SCROLL -> {
            when {
                event.isFromSource(InputDevice.SOURCE_ROTARY_ENCODER) -> {
                    // Wear OS crown/bezel delivers AXIS_SCROLL with no pointer position; aim at view center.
                    val delta = event.getAxisValue(MotionEvent.AXIS_SCROLL)
                    val cx = width * 0.5f
                    val cy = height * 0.5f
                    nativeWheel(
                        cx, cy,
                        0f, delta,
                        0f, pointerConfiguration.scaledVerticalScrollFactor,
                        event.metaState,
                    )
                    true
                }
                event.isFromSource(InputDevice.SOURCE_CLASS_POINTER) -> {
                    nativeWheel(
                        event.x, event.y,
                        event.getAxisValue(MotionEvent.AXIS_HSCROLL), event.getAxisValue(MotionEvent.AXIS_VSCROLL),
                        pointerConfiguration.scaledHorizontalScrollFactor, pointerConfiguration.scaledVerticalScrollFactor,
                        event.metaState,
                    )
                    true
                }
                else -> super.onGenericMotionEvent(event)
            }
        }
        MotionEvent.ACTION_HOVER_ENTER, MotionEvent.ACTION_HOVER_MOVE, MotionEvent.ACTION_HOVER_EXIT ->
            forwardPointerHover(event) || super.onGenericMotionEvent(event)
        MotionEvent.ACTION_BUTTON_PRESS, MotionEvent.ACTION_BUTTON_RELEASE -> {
            if (isMouse(event)) {
                forwardPointer(event)
                true
            } else {
                super.onGenericMotionEvent(event)
            }
        }
        else -> super.onGenericMotionEvent(event)
    }

    private fun sendTouch(event: MotionEvent, idx: Int) {
        nativeTouch(
            event.actionMasked, event.flags, event.getPointerId(idx), event.getToolType(idx),
            event.getX(idx), event.getY(idx), event.getPressure(idx),
            event.getAxisValue(MotionEvent.AXIS_TILT, idx),
            event.getAxisValue(MotionEvent.AXIS_ORIENTATION, idx), event.eventTime,
        )
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (isMouse(event)) {
            forwardPointer(event)
            return true
        }
        val action = event.actionMasked
        val flags = event.flags
        val count = event.pointerCount
        when (action) {
            MotionEvent.ACTION_DOWN -> {
                if (count <= 0) return false
                sendTouch(event, 0)
                return true
            }
            MotionEvent.ACTION_POINTER_DOWN -> {
                val idx = event.actionIndex
                if (idx !in 0 until count) return false
                sendTouch(event, idx)
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val history = event.historySize
                val total = (history + 1) * count
                if (total <= 1) {
                    if (count <= 0) return false
                    sendTouch(event, 0)
                    return true
                }
                if (touchTimes.size < total) {
                    val next = total.coerceAtLeast(touchTimes.size * 2)
                    touchIdsAndTools = IntArray(next * 2)
                    touchAxes = FloatArray(next * TOUCH_AXES)
                    touchTimes = LongArray(next)
                }
                var out = 0
                for (h in 0 until history) {
                    val t = event.getHistoricalEventTime(h)
                    for (p in 0 until count) {
                        touchIdsAndTools[out * 2] = event.getPointerId(p)
                        touchIdsAndTools[out * 2 + 1] = event.getToolType(p)
                        val offset = out * TOUCH_AXES
                        touchAxes[offset] = event.getHistoricalX(p, h)
                        touchAxes[offset + 1] = event.getHistoricalY(p, h)
                        touchAxes[offset + 2] = event.getHistoricalPressure(p, h)
                        touchAxes[offset + 3] = event.getHistoricalAxisValue(MotionEvent.AXIS_TILT, p, h)
                        touchAxes[offset + 4] = event.getHistoricalAxisValue(MotionEvent.AXIS_ORIENTATION, p, h)
                        touchTimes[out] = t
                        out++
                    }
                }
                val t = event.eventTime
                for (p in 0 until count) {
                    touchIdsAndTools[out * 2] = event.getPointerId(p)
                    touchIdsAndTools[out * 2 + 1] = event.getToolType(p)
                    val offset = out * TOUCH_AXES
                    touchAxes[offset] = event.getX(p)
                    touchAxes[offset + 1] = event.getY(p)
                    touchAxes[offset + 2] = event.getPressure(p)
                    touchAxes[offset + 3] = event.getAxisValue(MotionEvent.AXIS_TILT, p)
                    touchAxes[offset + 4] = event.getAxisValue(MotionEvent.AXIS_ORIENTATION, p)
                    touchTimes[out] = t
                    out++
                }
                nativeTouchBatch(
                    MotionEvent.ACTION_MOVE,
                    flags,
                    out,
                    touchIdsAndTools,
                    touchAxes,
                    touchTimes,
                )
                return true
            }
            MotionEvent.ACTION_POINTER_UP -> {
                val idx = event.actionIndex
                if (idx !in 0 until count) return false
                sendTouch(event, idx)
                return true
            }
            MotionEvent.ACTION_UP -> {
                if (count <= 0) return false
                sendTouch(event, 0)
                if ((flags and FLAG_CANCELED) == 0) {
                    performClick()
                }
                return true
            }
            MotionEvent.ACTION_CANCEL -> {
                for (p in 0 until count) {
                    sendTouch(event, p)
                }
                return true
            }
            else -> return super.onTouchEvent(event)
        }
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        if (Build.VERSION.SDK_INT >= 30) {
            val maxRate = display?.supportedModes?.maxOfOrNull { it.refreshRate } ?: 0f
            if (maxRate > 60f) {
                holder.surface.setFrameRate(
                    maxRate,
                    Surface.FRAME_RATE_COMPATIBILITY_DEFAULT,
                )
            }
        }
        val frame = holder.surfaceFrame
        val w = if (frame.width() > 0) frame.width() else width
        val h = if (frame.height() > 0) frame.height() else height
        val activity = findActivity(context) as? HobelActivity
        val wide = nativeSurfaceCreated(holder.surface, w, h, density(), isDarkMode(), activity?.supportsWideColor() == true)
        activity?.applyWideColor(wide)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        nativeSurfaceChanged(width, height, density())
        requestApplyInsets()
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        selectionOverlay.dismissAll()
        cancelFrame()
        nativeSurfaceDestroyed()
    }

    override fun doFrame(frameTimeNanos: Long) {
        frameScheduled = false
        nativeFrame(frameTimeNanos)
        onBackSync?.invoke()
    }

    /** Called by Rust (UI thread) when a redraw is needed on the next vsync. */
    fun scheduleFrame() {
        if (!frameScheduled) {
            frameScheduled = true
            Choreographer.getInstance().postFrameCallback(this)
        }
    }

    /** Called by Rust (UI thread) on pause, surface loss, or destroy. */
    fun cancelFrame() {
        if (frameScheduled) {
            frameScheduled = false
            Choreographer.getInstance().removeFrameCallback(this)
        }
        mainHandler.removeCallbacks(wakeRunnable)
        mainHandler.removeCallbacks(timerWakeRunnable)
        cancelA11yWake()
    }

    /** Called by Rust (UI thread) when a runtime timer needs a wake after [delayMs] ms. */
    fun scheduleWakeAfter(delayMs: Long) {
        mainHandler.removeCallbacks(timerWakeRunnable)
        mainHandler.postDelayed(timerWakeRunnable, delayMs.coerceAtLeast(1L))
    }

    /** Called by Rust (UI thread) when scroll-paced accessibility sync needs a delayed wake. */
    fun scheduleA11yWakeAfter(attempt: Long, delayMs: Long) {
        cancelA11yWake()
        val runnable = Runnable {
            a11yWakeRunnable = null
            nativeA11yWake(attempt)
        }
        a11yWakeRunnable = runnable
        mainHandler.postDelayed(runnable, delayMs.coerceAtLeast(1L))
    }

    /** Called by Rust (UI thread) to cancel any pending scroll-paced accessibility wake. */
    fun cancelA11yWake() {
        a11yWakeRunnable?.let { mainHandler.removeCallbacks(it) }
        a11yWakeRunnable = null
    }

    /** Called by Rust from any thread (via JNI) when a [Waker] or [AppHandle] wakes the app. */
    fun postWake() {
        mainHandler.post(wakeRunnable)
    }

    @Suppress("unused") // Called by the inspector worker through JNI.
    fun postInspectWake() {
        mainHandler.post(inspectWakeRunnable)
    }

    internal fun startDevReload(debuggable: Boolean, port: Int, secret: String) {
        nativeStartDevReload(debuggable, port, secret)
    }

    internal fun startInspector(debuggable: Boolean, port: Int, token: String) {
        nativeStartInspector(debuggable, port, token)
    }

    /**
     * Called by Rust (UI thread) after a drawn frame to play one
     * [android.view.HapticFeedbackConstants] effect on this view without override flags, requiring
     * no `VIBRATE` permission and following the system Touch Feedback setting.
     */
    fun performHaptic(feedbackConstant: Int) {
        performHapticFeedback(feedbackConstant)
    }

    /** Called by Rust during [nativeInit] to bind the process-wide clipboard wrapper. */
    fun getClipboard(): HobelClipboard = clipboard

    /**
     * Called by Rust (UI thread) when the active window requests a translucent surface
     * (`WindowOptions { transparent: true, .. }`) or returns to an opaque one.
     *
     * Sets the [SurfaceHolder] buffer format to [PixelFormat.TRANSLUCENT] (or back to
     * [PixelFormat.OPAQUE]) so SurfaceFlinger composites per-pixel alpha from the GPU swapchain.
     */
    fun setSurfaceTranslucent(translucent: Boolean) {
        if (surfaceTranslucent == translucent) return
        surfaceTranslucent = translucent
        holder.setFormat(if (translucent) PixelFormat.TRANSLUCENT else PixelFormat.OPAQUE)
    }

    /**
     * Called by Rust (via JNI) to open an `http:`, `https:`, or `mailto:` link using
     * `Intent.ACTION_VIEW`. Returns `null` on success, or an error string when no app handles
     * the link or the launch fails.
     */
    fun openUrl(url: String): String? {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url))
        val target = findActivity(context)
        if (target == null) {
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        return try {
            (target ?: context).startActivity(intent)
            null
        } catch (_: ActivityNotFoundException) {
            "no app opens this link"
        } catch (e: RuntimeException) {
            e.message ?: e.javaClass.simpleName
        }
    }

    /**
     * Called by Rust (via JNI) to launch the system package installer for a local APK file.
     *
     * Copies the APK into `cacheDir/hobel-updates/` if needed so [HobelCaptureProvider] can serve
     * it with a temporary read-only `content://` grant. On Android 8+ (API 26+), opens the
     * per-app "Install unknown apps" settings screen when [PackageManager.canRequestPackageInstalls]
     * is false, returning `"permission_required"` so the caller can retry once granted.
     * Returns `null` on success, or an error string on failure.
     */
    fun installApk(path: String): String? {
        val source = File(path)
        if (!source.isFile) return "APK file not found"
        val app = context.applicationContext
        val target = findActivity(context)
        if (Build.VERSION.SDK_INT >= 26 && !app.packageManager.canRequestPackageInstalls()) {
            val settings = Intent(
                android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${app.packageName}"),
            )
            if (target == null) settings.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            return try {
                (target ?: context).startActivity(settings)
                "permission_required"
            } catch (e: RuntimeException) {
                e.message ?: e.javaClass.simpleName
            }
        }
        val updatesDir = HobelCaptureProvider.apkDirectory(app)
        if (!updatesDir.mkdirs() && !updatesDir.isDirectory) return "could not create update directory"
        val rawName = source.name.replace(Regex("[^A-Za-z0-9._-]"), "_")
        val safeName = if (rawName.endsWith(".apk", ignoreCase = true)) rawName else "$rawName.apk"
        val staged = File(updatesDir, safeName)
        try {
            if (source.canonicalFile != staged.canonicalFile) {
                source.inputStream().use { input ->
                    staged.outputStream().use { output -> input.copyTo(output) }
                }
            }
        } catch (e: IOException) {
            return e.message ?: "could not stage APK"
        }
        val uri = HobelCaptureProvider.apkUri(app, safeName)
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            if (target == null) addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        return try {
            (target ?: context).startActivity(intent)
            null
        } catch (_: ActivityNotFoundException) {
            "no package installer available"
        } catch (e: RuntimeException) {
            e.message ?: e.javaClass.simpleName
        }
    }

    /**
     * Called by Rust (via JNI) to present an Android share chooser (`Intent.ACTION_SEND`,
     * `text/plain`). Returns `null` on success, or an error string when no activity handles the
     * share intent or launching fails.
     */
    fun shareText(text: String, title: String?, subject: String?): String? {
        val send = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, text)
            if (!subject.isNullOrEmpty()) {
                putExtra(Intent.EXTRA_SUBJECT, subject)
            }
        }
        val chooser = Intent.createChooser(send, title?.ifEmpty { null })
        val target = findActivity(context)
        if (target == null) {
            chooser.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        return try {
            (target ?: context).startActivity(chooser)
            null
        } catch (_: ActivityNotFoundException) {
            "no app can share text"
        } catch (e: RuntimeException) {
            e.message ?: e.javaClass.simpleName
        }
    }

    fun postShareFiles(id: Long, text: String, title: String?, subject: String?, names: Array<String>, mimes: Array<String>, bytes: Array<ByteArray>): Boolean {
        val app = context.applicationContext
        return try {
            Thread({
                val prepared = runCatching { HobelShare.prepare(app, text, subject, names, mimes, bytes) }
                mainHandler.post {
                    val error = prepared.mapCatching {
                        if (destroyed) throw IOException("share activity closed")
                        HobelShare.launch(context, findActivity(context), it, title)
                    }.exceptionOrNull()
                    nativeShareResult(id, error?.let { it.message ?: it.javaClass.simpleName })
                }
            }, "hobel-share-files").start()
            true
        } catch (_: RuntimeException) { false }
    }

    /** Delivers what another app shared, once that app has named its files off the UI thread. */
    internal fun deliverIncomingShare(text: String?, subject: String?, mime: String?, uris: List<Uri>) {
        val uriStrings = Array(uris.size) { i -> uris[i].toString() }
        if (uris.isEmpty()) {
            nativeReceiveShare(text, subject, mime, uriStrings, uriStrings)
            return
        }
        Thread({
            val names = Array(uris.size) { i -> queryDisplayName(uris[i]) }
            mainHandler.post { nativeReceiveShare(text, subject, mime, uriStrings, names) }
        }, "hobel-share-names").start()
    }

    fun postAuthSession(id: Long, url: String): Boolean = mainHandler.post {
        authSession.open(if (isAttachedToWindow) findActivity(context) else null, id, url)
    }

    private fun findActivity(ctx: Context): Activity? {
        var cur: Context? = ctx
        while (cur is ContextWrapper) {
            if (cur is Activity) return cur
            cur = cur.baseContext
        }
        return null
    }

    fun openAppSettings(): Boolean = HobelSystemUi.openSettings(context, findActivity(context))

    fun applyKeepAwake(on: Boolean) {
        val activity = findActivity(context)
        if (activity != null) HobelSystemUi.keepAwake(activity, on) else keepScreenOn = on
    }

    fun postScreenOrientation(orientation: Int) {
        if (screenOrientation == orientation) return
        screenOrientation = orientation
        postDisplayRequests()
    }

    fun postSystemBars(mode: Int) {
        systemBars = mode
        postDisplayRequests()
    }

    fun postSystemBarsAppearance(statusBar: Int, navigationBar: Int) {
        val status = HobelSystemUi.sanitizeIconPolicy(statusBar)
        val nav = HobelSystemUi.sanitizeIconPolicy(navigationBar)
        barAppearanceFromNative = true
        if (statusBarAppearance == status && navigationBarAppearance == nav) return
        statusBarAppearance = status
        navigationBarAppearance = nav
        appliedBarAppearance = null
        postDisplayRequests()
    }

    internal fun saveBarAppearanceState(outState: Bundle) {
        outState.putInt(STATE_STATUS_BAR_APPEARANCE, statusBarAppearance)
        outState.putInt(STATE_NAV_BAR_APPEARANCE, navigationBarAppearance)
    }

    internal fun restoreBarAppearanceState(savedInstanceState: Bundle) {
        if (barAppearanceFromNative) return
        val status = HobelSystemUi.sanitizeIconPolicy(
            savedInstanceState.getInt(STATE_STATUS_BAR_APPEARANCE, HobelSystemUi.ICONS_AUTO),
        )
        val nav = HobelSystemUi.sanitizeIconPolicy(
            savedInstanceState.getInt(STATE_NAV_BAR_APPEARANCE, HobelSystemUi.ICONS_AUTO),
        )
        if (status == HobelSystemUi.ICONS_AUTO && nav == HobelSystemUi.ICONS_AUTO) return
        statusBarAppearance = status
        navigationBarAppearance = nav
        appliedBarAppearance = null
        if (!destroyed) nativeRestoreSystemBarsAppearance(status, nav)
    }

    internal fun syncBarAppearance(
        activity: Activity,
        configuration: Configuration,
        force: Boolean = false,
    ) {
        appliedBarAppearance = HobelSystemUi.applyBarAppearanceIfNeeded(
            activity,
            configuration,
            statusBarAppearance,
            navigationBarAppearance,
            appliedBarAppearance,
            force = force,
        )
    }

    private fun postDisplayRequests() {
        mainHandler.removeCallbacks(applyDisplay)
        mainHandler.post(applyDisplay)
    }

    private fun applyDisplayRequests() {
        if (!isAttachedToWindow) return
        val activity = findActivity(context) ?: return
        screenOrientation?.let { HobelSystemUi.orientation(activity, it) }
        systemBars?.let {
            HobelSystemUi.bars(activity, it)
            appliedBarAppearance = null
        }
        syncBarAppearance(activity, resources.configuration)
    }

    fun biometricAvailability(allowCredential: Boolean): Int =
        if (findActivity(context) != null) HobelBiometrics.availability(context, allowCredential) else HobelBiometrics.UNSUPPORTED

    fun postBiometricPrompt(
        id: Long, title: String, subtitle: String, description: String, cancelLabel: String,
        allowCredential: Boolean,
    ): Boolean = mainHandler.post {
        val activity = if (isAttachedToWindow) findActivity(context) else null
        val prompt = biometrics
        if (activity == null || prompt == null || activity.isFinishing || activity.isDestroyed) {
            nativeBiometricResult(id, HobelBiometrics.UNSUPPORTED, null)
        } else {
            prompt.start(activity, title, subtitle, description, cancelLabel, allowCredential) { status, message ->
                nativeBiometricResult(id, status, message)
            }
        }
    }

    /** Posts presentation so an AlertDialog cannot re-enter Rust during the current input frame. */
    fun postMessageDialog(
        id: Long, title: String, body: String, caution: Boolean, labels: Array<String>,
        slots: IntArray, defaultIndex: Int,
    ): Boolean = mainHandler.post {
        val resolve: (Int) -> Unit = { result ->
            nativeMessageDialogResult(id, result)
            if (isAttachedToWindow) postWake()
        }
        val dialogs = messageDialogs
        val activity = if (isAttachedToWindow) findActivity(context) else null
        if (dialogs == null || activity == null) {
            resolve(HobelDialogs.UNSUPPORTED)
        } else {
            dialogs.show(activity, title, body, caution, labels, slots, defaultIndex, resolve)
        }
    }

    /**
     * Called by Rust (UI thread) when the app invokes `Tx::pick_file`, `Tx::pick_files`, or
     * `Tx::pick_photos` or `Tx::pick_save_file`.
     */
    fun startDocumentPick(
        requestId: Long,
        action: Int,
        multiple: Boolean,
        fileName: String,
        mimeType: String,
        extraMimeTypes: Array<String>,
    ) {
        val intent = when (action) {
            PICK_OPEN_TREE -> HobelFolders.intent()
            PICK_CREATE_DOCUMENT -> Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = mimeType.ifEmpty { "application/octet-stream" }
                if (fileName.isNotEmpty()) {
                    putExtra(Intent.EXTRA_TITLE, fileName)
                }
            }
            PICK_IMAGES -> Intent(MediaStore.ACTION_PICK_IMAGES).apply {
                type = mimeType
                if (multiple) putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, MediaStore.getPickImagesMaxLimit())
            }
            else -> Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = mimeType.ifEmpty { "*/*" }
                if (extraMimeTypes.isNotEmpty()) {
                    putExtra(Intent.EXTRA_MIME_TYPES, extraMimeTypes)
                }
                if (multiple) {
                    putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                }
            }
        }
        val launcher = onDocumentPick
        if (launcher == null) {
            nativeFilePickError(requestId, "no Android document picker launcher is registered on HobelView")
            return
        }
        try {
            launcher(requestId, intent)
        } catch (t: Throwable) {
            nativeFilePickError(requestId, t.message ?: t.javaClass.simpleName)
        }
    }

    /**
     * Opens a SAF `content://` URI with [mode] (`"r"` or `"wt"`) and returns a detached POSIX
     * file descriptor owned by the caller. Called by Rust from worker threads via JNI.
     */
    fun openDocumentFd(uriString: String, mode: String): Int {
        val uri = Uri.parse(uriString)
        val pfd = context.applicationContext.contentResolver.openFileDescriptor(uri, mode)
            ?: throw IOException("ContentResolver returned null descriptor for $uriString")
        return pfd.detachFd()
    }

    fun listDocumentTree(uri: String): Array<String> =
        HobelFolders.list(context.applicationContext.contentResolver, Uri.parse(uri))

    internal fun onFolderPickActivityResult(requestId: Long, resultCode: Int, data: Intent?) {
        if (resultCode != Activity.RESULT_OK || data == null) {
            nativeFilePickCancelled(requestId)
            return
        }
        try {
            val uri = HobelFolders.picked(context.contentResolver, data)
            nativeFolderPicked(requestId, uri.toString(), "")
        } catch (e: Exception) {
            nativeFilePickError(requestId, e.message ?: e.javaClass.simpleName)
        }
    }

    /** Forwards a raw [Activity.onActivityResult] from a document picker back to Rust. */
    fun onDocumentPickActivityResult(requestId: Long, resultCode: Int, data: Intent?) {
        if (resultCode != Activity.RESULT_OK || data == null) {
            nativeFilePickCancelled(requestId)
            return
        }
        val uris = ArrayList<Uri>()
        val clip = data.clipData
        if (clip != null && clip.itemCount > 0) {
            for (i in 0 until clip.itemCount) {
                clip.getItemAt(i)?.uri?.let { uris.add(it) }
            }
        } else {
            data.data?.let { uris.add(it) }
        }
        if (uris.isEmpty()) {
            nativeFilePickCancelled(requestId)
            return
        }
        deliverDocumentPick(requestId, uris)
    }

    /** Delivers one or more picked document [Uri]s back to Rust. */
    fun deliverDocumentPick(requestId: Long, uris: List<Uri>) {
        if (uris.isEmpty()) {
            nativeFilePickCancelled(requestId)
            return
        }
        val uriStrings = Array(uris.size) { i -> uris[i].toString() }
        val names = Array(uris.size) { i -> queryDisplayName(uris[i]) }
        nativeFilePickResult(requestId, uriStrings, names)
    }

    /** Delivers a user cancellation for [requestId] back to Rust. */
    fun deliverDocumentPickCancelled(requestId: Long) {
        nativeFilePickCancelled(requestId)
    }

    /** Delivers a launcher or picker error for [requestId] back to Rust. */
    fun deliverDocumentPickError(requestId: Long, message: String) {
        nativeFilePickError(requestId, message)
    }

    private fun queryDisplayName(uri: Uri): String {
        try {
            context.applicationContext.contentResolver.query(
                uri,
                arrayOf(OpenableColumns.DISPLAY_NAME),
                null,
                null,
                null,
            )?.use { cursor ->
                val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0 && cursor.moveToFirst()) {
                    val name = cursor.getString(idx)
                    if (!name.isNullOrEmpty()) {
                        return name
                    }
                }
            }
        } catch (_: Throwable) {
            // Fall back to URI segment when a provider refuses metadata queries.
        }
        return uri.lastPathSegment
            ?.substringAfterLast('/')
            ?.substringAfterLast(':')
            ?.ifEmpty { null }
            ?: "document"
    }

    /** Forward the hosting Activity's `onStart`. */
    fun onStart() = nativeVisibilityChanged(true)

    /** Forward the hosting Activity's `onStop`. */
    fun onStop() {
        cancelFrame()
        nativeVisibilityChanged(false)
    }

    /** Forward the hosting Activity's `onTrimMemory` level. */
    fun onTrimMemory(level: Int) = nativeMemoryWarning(level)

    /** Refresh display density, insets, and preferences without rebuilding the Rust app. */
    fun onHostConfigurationChanged(configuration: Configuration) {
        pointerConfiguration = ViewConfiguration.get(context)
        syncTouchSettings()
        syncSystemPreferences(configuration)
        val frame = holder.surfaceFrame
        if (holder.surface.isValid) nativeSurfaceChanged(frame.width(), frame.height(), density())
        rootWindowInsets?.let(::dispatchInsets)
        requestApplyInsets()
        findActivity(context)?.let { syncBarAppearance(it, configuration) }
        postDisplayRequests()
    }

    fun onResume() {
        HobelRequests.resume(context)
        authSession.resume()
        syncLongPressTimeout()
        syncSystemPreferences()
        postDisplayRequests()
        nativeResume()
    }

    fun onPause() {
        HobelRequests.pause(context)
        authSession.pause()
        selectionOverlay.dismissAll()
        cancelFrame()
        nativePause()
    }

    fun onDarkModeChanged(dark: Boolean) {
        nativeDarkMode(dark)
    }

    /** Updates Hobel's preferred languages after a host configuration change. */
    fun onLocalesChanged(locales: LocaleList) {
        nativeLocalesChanged(locales.toLanguageTags())
    }

    /** Forwards a deep link from the host activity to the first listening Hobel page. */
    fun handleOpenUrl(url: String) {
        if (nativeOpenUrl(url)) authSession.consumed()
    }

    /** Returns true if Hobel consumed Back (an Escape to the app, marked as Back); false lets the Activity go back. */
    fun handleBack(): Boolean {
        if (!keyboardShown()) return nativeBack()
        hideKeyboard()
        return true
    }

    private fun keyboardShown(): Boolean =
        Build.VERSION.SDK_INT >= 30 && rootWindowInsets?.isVisible(WindowInsets.Type.ime()) == true

    private fun hideKeyboard() {
        val imm = context.getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager
        imm?.hideSoftInputFromWindow(windowToken, 0)
    }

    internal enum class BackPhase(val code: Int) { START(0), PROGRESS(1), CANCEL(2), COMMIT(3) }

    internal fun canHandleBack(): Boolean = nativeCanHandleBack()

    internal fun handleBackGesture(phase: BackPhase, progress: Float = 0f, edge: Int = 0): Boolean {
        // The keyboard's own Back callback loses to one the app registers after it, so Back is
        // checked here too: closing a form while its keyboard is open would discard the text.
        if (phase != BackPhase.CANCEL && keyboardShown()) {
            if (phase == BackPhase.COMMIT) {
                nativeBackGesture(BackPhase.CANCEL.code, 0f, 0)
                hideKeyboard()
            }
            return true
        }
        val consumed = nativeBackGesture(phase.code, progress, edge)
        if (phase == BackPhase.CANCEL || phase == BackPhase.COMMIT) onBackSync?.invoke()
        return consumed
    }

    fun checkSpelling(language: String, text: String): String? = spellChecker.check(language, text)

    fun addToDictionary(word: String) = spellChecker.addToDictionary(word)

    /**
     * Called by Rust (UI thread) to position or hide native selection handles, the drag magnifier,
     * and the floating `ActionMode` toolbar in view-local pixels.
     */
    @Suppress("LongParameterList")
    fun updateSelectionUi(
        hasStart: Boolean, startX: Float, startTop: Float, startBottom: Float,
        hasEnd: Boolean, endX: Float, endTop: Float, endBottom: Float,
        hasCaret: Boolean, caretX: Float, caretTop: Float, caretBottom: Float,
        hasMagnifier: Boolean, magX: Float, magY: Float,
        toolbarActions: Int,
        rectLeft: Float, rectTop: Float, rectRight: Float, rectBottom: Float,
        spellLabels: Array<String>?,
    ) {
        selectionOverlay.update(
            hasStart, startX, startTop, startBottom,
            hasEnd, endX, endTop, endBottom,
            hasCaret, caretX, caretTop, caretBottom,
            hasMagnifier, magX, magY,
            toolbarActions,
            rectLeft, rectTop, rectRight, rectBottom,
            spellLabels,
        )
    }

    fun onDestroy() {
        destroyed = true
        spellChecker.close()
        authSession.destroy()
        mainHandler.removeCallbacks(applyDisplay)
        connectivity.stop()
        val prompt = biometrics
        biometrics = null
        prompt?.cancel()
        selectionOverlay.dismissAll()
        val dialogs = messageDialogs
        messageDialogs = null
        dialogs?.dismissAll()
        cancelFrame()
        nativeDestroy()
    }

    private external fun nativeProvideAutofillStructure(structure: ViewStructure)
    private external fun nativeApplyAutofill(virtualIds: IntArray, values: Array<String>)

    private external fun nativeBiometricResult(id: Long, code: Int, message: String?)
    private external fun nativeAttachMediaContext(context: Context)
    private external fun nativeAuthSessionResult(id: Long, code: Int, message: String?)
    private external fun nativeFolderPicked(id: Long, uri: String, name: String)
    private external fun nativeReceiveShare(text: String?, subject: String?, mime: String?, uris: Array<String>, names: Array<String>)
    private external fun nativeShareResult(id: Long, error: String?)

    private external fun nativeInit(
        filesDir: String,
        cacheDir: String,
        noBackupFilesDir: String?,
        downloadsDir: String?,
        languageTags: String,
    )
    private external fun nativeStartDevReload(debuggable: Boolean, port: Int, secret: String)
    private external fun nativeStartInspector(debuggable: Boolean, port: Int, token: String)
    private external fun nativeInspectWake()
    private external fun nativeLocalesChanged(languageTags: String)
    private external fun nativeOpenUrl(url: String): Boolean
    private external fun nativeSurfaceCreated(
        surface: Surface,
        width: Int,
        height: Int,
        density: Float,
        dark: Boolean,
        displayWideColor: Boolean,
    ): Boolean
    private external fun nativeSurfaceChanged(width: Int, height: Int, density: Float)
    private external fun nativeSurfaceDestroyed()
    private external fun nativeFrame(frameTimeNanos: Long)
    internal fun onDisplayFeatures(features: IntArray) {
        if (!destroyed) nativeDisplayFeatures(features, resources.displayMetrics.density)
    }
    private external fun nativeDisplayFeatures(features: IntArray, density: Float)

    internal fun onHardwareKeyboardChanged(present: Boolean) {
        if (!destroyed) nativeHardwareKeyboardPresent(present)
    }
    private external fun nativeHardwareKeyboardPresent(present: Boolean)
    private external fun nativeInsets(
        top: Int,
        right: Int,
        bottom: Int,
        left: Int,
        imeBottom: Int,
        density: Float,
    )
    private external fun nativeDarkMode(dark: Boolean)
    private external fun nativeResume()
    private external fun nativeRestoreSystemBarsAppearance(statusBar: Int, navigationBar: Int)
    private external fun nativePause()
    private external fun nativeSystemPreferences(
        dark: Boolean,
        fontScale: Float,
        reducedMotion: Boolean,
        increasedContrast: Boolean,
        lightArgb: Long,
        darkArgb: Long,
        dynamicPalette: IntArray?,
        roundScreen: Boolean,
        initial: Boolean,
    )
    private external fun nativeVisibilityChanged(visible: Boolean)
    private external fun nativeFocusChanged(focused: Boolean)
    private external fun nativeMemoryWarning(level: Int)
    private external fun nativeBack(): Boolean
    private external fun nativeCanHandleBack(): Boolean
    private external fun nativeBackGesture(phase: Int, progress: Float, edge: Int): Boolean
    private external fun nativePointer(
        action: Int, xPx: Float, yPx: Float, buttons: Int, actionButton: Int, metaState: Int,
    )
    private external fun nativeWheel(
        xPx: Float, yPx: Float, horizontal: Float, vertical: Float,
        horizontalFactor: Float, verticalFactor: Float, metaState: Int,
    )
    private external fun nativeTouch(
        action: Int,
        flags: Int,
        pointerId: Int,
        toolType: Int,
        xPx: Float,
        yPx: Float,
        pressure: Float,
        tilt: Float,
        orientation: Float,
        timeMs: Long,
    )
    private external fun nativeTouchBatch(
        action: Int,
        flags: Int,
        count: Int,
        idsAndTools: IntArray,
        axes: FloatArray,
        timesMs: LongArray,
    )
    private external fun nativeTouchSettings(pixels: Int, density: Float, doubleTapMs: Int)
    private external fun nativeLongPressTimeout(timeoutMs: Int)
    private external fun nativeWake()
    private external fun nativeDestroy()
    private external fun nativeFilePickResult(
        requestId: Long,
        uris: Array<String>,
        names: Array<String>,
    )
    private external fun nativeFilePickCancelled(requestId: Long)
    private external fun nativeFilePickError(requestId: Long, message: String)
    private external fun nativeMessageDialogResult(id: Long, result: Int)
    private external fun nativeGetContentMimeTypes(): Array<String>?
    private external fun nativeCommitContent(bytes: ByteArray, mime: String, label: String?, link: String?)
    private external fun nativeCommitText(text: String)
    private external fun nativeSetComposingText(text: String, newCursorPosition: Int)
    private external fun nativeSetComposingRegion(start: Int, end: Int)
    private external fun nativeFinishComposingText()
    private external fun nativeSetSelection(start: Int, end: Int)
    private external fun nativeDeleteSurroundingText(beforeLength: Int, afterLength: Int)
    private external fun nativeDeleteSurroundingTextInCodePoints(beforeLength: Int, afterLength: Int)
    private external fun nativeGetTextBeforeCursor(n: Int): String?
    private external fun nativeGetTextAfterCursor(n: Int): String?
    private external fun nativeGetSelectedText(): String?
    private external fun nativeGetWindowText(): String?
    private external fun nativeGetSelection(): IntArray?
    private external fun nativeEditorAction(actionCode: Int): Boolean
    private external fun nativeKeyDown(
        keyCode: Int,
        metaState: Int,
        unicodeChar: Int,
        unmodifiedChar: Int,
        repeat: Boolean,
    ): Boolean
    private external fun nativeKeyUp(
        keyCode: Int,
        metaState: Int,
        unicodeChar: Int,
        unmodifiedChar: Int,
    ): Boolean
    private external fun nativeA11yCreateNodeInfo(virtualViewId: Int): AccessibilityNodeInfo?
    private external fun nativeA11yFindFocus(focusType: Int): AccessibilityNodeInfo?
    private external fun nativeA11yPerformAction(
        virtualViewId: Int,
        action: Int,
        arguments: Bundle?,
    ): Boolean
    private external fun nativeA11yHover(action: Int, x: Float, y: Float): Boolean
    private external fun nativeA11yWake(attempt: Long)
    private external fun nativeA11yNodeFlags(
        className: String,
        left: Int,
        top: Int,
        right: Int,
        bottom: Int,
        hasBounds: Boolean,
        contentDescription: String?,
        text: String?,
        childCount: Int,
        focusable: Boolean,
        clickable: Boolean,
    ): Int
    private external fun nativeSelectionHandleGrab(kind: Int, xPx: Float, yPx: Float)
    private external fun nativeSelectionHandleMove(xPx: Float, yPx: Float)
    private external fun nativeSelectionHandleRelease()
    private external fun nativeSelectionCaretTap()
    private external fun nativeSelectionToolbarAction(action: Int)

    private companion object {
        const val TOUCH_AXES = 5
        /** API 33+ MotionEvent.FLAG_CANCELED, safe to mask on API 26+. */
        private const val FLAG_CANCELED: Int = 0x20
        private const val FLAG_SCREEN_READER_FOCUSABLE = 1 shl 0
        private const val FLAG_HEADING = 1 shl 1
        private const val PICK_CREATE_DOCUMENT = 1
        private const val PICK_IMAGES = 2
        private const val PICK_OPEN_TREE = 3
        private const val STATE_STATUS_BAR_APPEARANCE = "hobel.status_bar_appearance"
        private const val STATE_NAV_BAR_APPEARANCE = "hobel.nav_bar_appearance"
    }
}
