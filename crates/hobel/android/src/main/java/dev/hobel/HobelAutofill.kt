package dev.hobel

import android.annotation.TargetApi
import android.graphics.Rect
import android.os.Build
import android.os.Looper
import android.util.SparseArray
import android.view.View
import android.view.ViewStructure
import android.view.autofill.AutofillManager
import android.view.autofill.AutofillValue

@TargetApi(Build.VERSION_CODES.O)
internal class HobelAutofill(private val host: View) {
    private val manager = host.context.getSystemService(AutofillManager::class.java)
    private val screenLocation = IntArray(2)

    val enabled: Boolean get() = host.isAttachedToWindow && manager?.isEnabled == true

    fun addField(
        structure: ViewStructure, index: Int, count: Int, id: Int,
        left: Int, top: Int, right: Int, bottom: Int, inputType: Int,
        focused: Boolean, visible: Boolean, hints: Array<String>, value: String,
    ) {
        if (index == 0) structure.setChildCount(count)
        structure.newChild(index).apply {
            setAutofillId(host.autofillId, id)
            setAutofillType(View.AUTOFILL_TYPE_TEXT)
            setAutofillHints(hints)
            setAutofillValue(AutofillValue.forText(value))
            setDataIsSensitive(true)
            setDimens(left, top, 0, 0, right - left, bottom - top)
            setVisibility(if (visible) View.VISIBLE else View.INVISIBLE)
            setClassName("android.widget.EditText")
            setInputType(inputType)
            setEnabled(true)
            setFocusable(true)
            setFocused(focused)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_YES)
            }
        }
    }

    fun apply(values: SparseArray<AutofillValue>, deliver: (IntArray, Array<String>) -> Unit) {
        if (!enabled) return
        val ids = IntArray(values.size())
        val text = ArrayList<String>(values.size())
        for (i in 0 until values.size()) {
            val field = values.valueAt(i) ?: continue
            if (!field.isText) continue
            ids[text.size] = values.keyAt(i)
            text.add(field.textValue.toString())
        }
        if (text.isEmpty()) return
        val virtualIds = if (text.size == ids.size) ids else ids.copyOf(text.size)
        val filled = text.toTypedArray()
        if (Looper.myLooper() == Looper.getMainLooper()) deliver(virtualIds, filled)
        else host.post { if (enabled) deliver(virtualIds, filled) }
    }

    fun entered(id: Int, left: Int, top: Int, right: Int, bottom: Int) {
        if (!enabled) return
        host.getLocationOnScreen(screenLocation)
        val (x, y) = screenLocation
        manager?.notifyViewEntered(host, id, Rect(x + left, y + top, x + right, y + bottom))
    }

    fun exited(id: Int) {
        if (enabled) manager?.notifyViewExited(host, id)
    }

    fun valueChanged(id: Int, value: String) {
        if (enabled) manager?.notifyValueChanged(host, id, AutofillValue.forText(value))
    }

    fun commit() {
        if (enabled) manager?.commit()
    }
}
