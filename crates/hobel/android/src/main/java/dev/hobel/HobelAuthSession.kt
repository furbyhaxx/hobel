package dev.hobel

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.IBinder

internal class HobelAuthSession(private val reply: (Long, Int, String?) -> Unit) {
    private sealed interface State {
        object Idle : State
        data class Launching(val id: Long) : State
        data class Away(val id: Long) : State
    }

    private var state: State = State.Idle

    fun open(activity: Activity?, id: Long, url: String) {
        if (activity == null || activity.isFinishing || activity.isDestroyed) {
            reply(id, 2, null)
            return
        }
        state = State.Launching(id)
        try {
            val view = Intent(Intent.ACTION_VIEW, Uri.parse(url)).addCategory(Intent.CATEGORY_BROWSABLE)
            val service = Intent("android.support.customtabs.action.CustomTabsService")
            @Suppress("DEPRECATION")
            val browser = activity.packageManager.queryIntentServices(service, 0).firstOrNull { info ->
                Intent(view).setPackage(info.serviceInfo.packageName).resolveActivity(activity.packageManager) != null
            }?.serviceInfo?.packageName
            if (browser != null) {
                val tab = Intent(view).setPackage(browser).putExtras(Bundle().apply {
                    putBinder("android.support.customtabs.extra.SESSION", null as IBinder?)
                    putInt("androidx.browser.customtabs.extra.SHARE_STATE", 2)
                })
                try {
                    activity.startActivity(tab)
                    return
                } catch (_: ActivityNotFoundException) {
                    // The browser may have been removed between lookup and start.
                }
            }
            activity.startActivity(view)
        } catch (_: ActivityNotFoundException) {
            state = State.Idle
            reply(id, 2, null)
        } catch (e: RuntimeException) {
            state = State.Idle
            reply(id, 3, e.message ?: e.javaClass.simpleName)
        }
    }

    fun pause() { (state as? State.Launching)?.let { state = State.Away(it.id) } }

    fun resume() {
        val id = (state as? State.Away)?.id ?: return
        state = State.Idle
        reply(id, 1, null)
    }

    fun consumed() { state = State.Idle }

    fun destroy() {
        val id = when (val current = state) {
            State.Idle -> return
            is State.Away -> current.id
            is State.Launching -> current.id
        }
        state = State.Idle
        reply(id, 1, null)
    }
}
