package dev.hobel.alarms

import android.app.Activity
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.format.DateFormat
import android.view.Gravity
import android.view.WindowManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import dev.hobel.HobelRequests
import java.lang.ref.WeakReference
import java.util.Date

/** Lock-screen controls for an active alarm; closing this screen never dismisses it. */
class HobelAlarmActivity : Activity() {
    private var generation = 0L

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= 27) {
            setShowWhenLocked(true)
            setTurnScreenOn(true)
        } else {
            @Suppress("DEPRECATION")
            window.addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED or WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON)
        }
    }

    override fun onResume() {
        super.onResume()
        activity = WeakReference(this)
        refresh()
    }

    override fun onPause() {
        if (activity?.get() === this) activity = null
        generation++
        super.onPause()
    }

    private fun refresh() {
        val version = ++generation
        if (!HobelRequests.enqueue("alarms") {
            val rings = HobelAlarms.active(applicationContext)
            main.post { if (!isFinishing && version == generation) render(rings) }
        }) finish()
    }

    private fun render(rings: List<Ring>) {
        if (rings.isEmpty()) { finish(); return }
        val density = resources.displayMetrics.density
        fun dp(n: Int) = (n * density + 0.5f).toInt()
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp(24), dp(48), dp(24), dp(32))
        }
        fun label(value: String, size: Float) = TextView(this).apply {
            text = value
            textSize = size
            gravity = Gravity.CENTER
            setPadding(0, dp(8), 0, dp(8))
        }
        fun button(ring: Ring, text: String, action: String) {
            column.addView(Button(this).apply {
                this.text = text
                minHeight = dp(64)
                textSize = 20f
                setOnClickListener { command(ring.token, action) }
            }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(16)
            })
        }
        val format = DateFormat.getTimeFormat(this)
        for ((index, ring) in rings.withIndex()) {
            column.addView(label(format.format(Date(ring.due)), 48f))
            column.addView(label(HobelAlarmResources.text(this, "hobel_alarm_title"), 24f))
            if (index == 0 && rings.size > 1) column.addView(label(HobelAlarmResources.text(this, "hobel_alarm_others", rings.size - 1), 18f))
            button(ring, HobelAlarmResources.text(this, "hobel_alarm_snooze", ring.snoozeMinutes), "snooze")
            button(ring, HobelAlarmResources.text(this, "hobel_alarm_dismiss"), "dismiss")
        }
        setContentView(ScrollView(this).apply { isFillViewport = true; addView(column) })
    }

    private fun command(token: String, action: String) {
        val accepted = HobelRequests.enqueue("alarms") {
            val ok = HobelAlarms.event(applicationContext, token, action)
            main.post {
                if (!ok && !isFinishing) Toast.makeText(this, HobelAlarmResources.text(this, "hobel_alarm_action_failed"), Toast.LENGTH_LONG).show()
                if (!isFinishing) refresh()
            }
        }
        if (!accepted) Toast.makeText(this, HobelAlarmResources.text(this, "hobel_alarm_action_failed"), Toast.LENGTH_LONG).show()
    }

    companion object {
        private val main = Handler(Looper.getMainLooper())
        private var activity: WeakReference<HobelAlarmActivity>? = null
        internal fun changed() { main.post { activity?.get()?.refresh() } }
    }
}
