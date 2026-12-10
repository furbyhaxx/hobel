package dev.hobel

import android.app.Activity
import android.app.AlertDialog
import android.content.DialogInterface
import android.content.res.Configuration
import android.view.KeyEvent
import android.view.WindowManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

internal class HobelDialogs {
    private val active = mutableSetOf<AlertDialog>()

    fun show(
        activity: Activity, title: String, body: String, caution: Boolean, labels: Array<String>,
        slots: IntArray, defaultIndex: Int, resolve: (Int) -> Unit,
    ) {
        if (activity.isFinishing || activity.isDestroyed) {
            resolve(UNSUPPORTED)
            return
        }
        val dark = (activity.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) ==
            Configuration.UI_MODE_NIGHT_YES
        val theme = if (dark) android.R.style.Theme_DeviceDefault_Dialog_Alert
            else android.R.style.Theme_DeviceDefault_Light_Dialog_Alert
        val builder = AlertDialog.Builder(activity, theme)
        if (title.isNotEmpty()) {
            builder.setTitle(title)
            builder.setIcon(if (caution) android.R.drawable.ic_dialog_alert else android.R.drawable.ic_dialog_info)
        }
        if (body.isNotEmpty() && labels.size <= slots.size) builder.setMessage(body)
        var selected = DISMISSED
        val (positive, negative, neutral) = slots
        if (positive >= 0) builder.setPositiveButton(labels[positive]) { _, _ -> selected = positive }
        if (negative >= 0) builder.setNegativeButton(labels[negative]) { _, _ -> selected = negative }
        if (neutral >= 0) builder.setNeutralButton(labels[neutral]) { _, _ -> selected = neutral }
        val dialog = builder.create()
        if (labels.size > slots.size) {
            val actions = LinearLayout(builder.context).apply {
                orientation = LinearLayout.VERTICAL
                val padding = (24 * resources.displayMetrics.density).toInt()
                setPadding(padding, 0, padding, 0)
            }
            if (body.isNotEmpty()) {
                actions.addView(TextView(builder.context).apply {
                    text = body
                    textSize = 16f
                })
            }
            for ((index, label) in labels.withIndex()) {
                if (index in slots) continue
                actions.addView(Button(builder.context).apply {
                    text = label
                    setOnClickListener {
                        selected = index
                        dialog.dismiss()
                    }
                })
            }
            dialog.setView(ScrollView(builder.context).apply { addView(actions) })
        }
        val defaultSlot = when (defaultIndex) {
            positive -> DialogInterface.BUTTON_POSITIVE
            negative -> DialogInterface.BUTTON_NEGATIVE
            else -> DialogInterface.BUTTON_NEUTRAL
        }
        dialog.setOnShowListener { dialog.getButton(defaultSlot)?.requestFocus() }
        dialog.setOnKeyListener { _, key, event ->
            if (key != KeyEvent.KEYCODE_ENTER && key != KeyEvent.KEYCODE_NUMPAD_ENTER) {
                false
            } else {
                if (event.action == KeyEvent.ACTION_UP && !event.isCanceled) {
                    val button = dialog.currentFocus as? Button ?: dialog.getButton(defaultSlot)
                    button?.performClick()
                }
                true
            }
        }
        dialog.setCanceledOnTouchOutside(true)
        dialog.setOnDismissListener {
            active.remove(dialog)
            resolve(selected)
        }
        try {
            dialog.show()
            active.add(dialog)
        } catch (_: WindowManager.BadTokenException) {
            resolve(UNSUPPORTED)
        } catch (_: WindowManager.InvalidDisplayException) {
            resolve(UNSUPPORTED)
        }
    }

    fun dismissAll() {
        while (true) {
            val dialog = active.firstOrNull() ?: break
            active.remove(dialog)
            dialog.dismiss()
        }
    }

    companion object {
        private const val DISMISSED = -1
        const val UNSUPPORTED = -2
    }
}
