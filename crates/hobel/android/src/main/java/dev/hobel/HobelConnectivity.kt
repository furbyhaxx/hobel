package dev.hobel

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Handler

internal class HobelConnectivity(context: Context, private val handler: Handler) {
    private val manager = context.applicationContext.getSystemService(ConnectivityManager::class.java)
    private var monitoring: ConnectivityManager.NetworkCallback? = null
    private val refresh = Runnable { if (monitoring != null) manager?.let(::publish) }

    fun start() {
        if (monitoring != null) return
        val service = manager ?: return publishUnknown()
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = refresh()
            override fun onLost(network: Network) = refresh()
            override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) = refresh()

            private fun refresh() {
                if (monitoring !== this) return
                handler.removeCallbacks(this@HobelConnectivity.refresh)
                handler.post(this@HobelConnectivity.refresh)
            }
        }
        try {
            service.registerDefaultNetworkCallback(callback, handler)
            monitoring = callback
            publish(service)
        } catch (_: SecurityException) {
            publishUnknown()
        }
    }

    fun stop() {
        val callback = monitoring ?: return
        monitoring = null
        handler.removeCallbacks(refresh)
        manager?.unregisterNetworkCallback(callback)
    }

    private fun publish(manager: ConnectivityManager) {
        try {
            val network = manager.activeNetwork ?: return nativeStatus(false, NONE, false)
            val caps = manager.getNetworkCapabilities(network) ?: return publishUnknown()
            val kind = when {
                caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> WIFI
                caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> CELLULAR
                caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> ETHERNET
                else -> OTHER
            }
            val online = caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) &&
                caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
            nativeStatus(online, kind, manager.isActiveNetworkMetered)
        } catch (_: SecurityException) {
            publishUnknown()
        }
    }

    private fun publishUnknown() = nativeStatus(true, UNKNOWN, false)

    companion object {
        private const val UNKNOWN = 0
        private const val NONE = 1
        private const val WIFI = 2
        private const val CELLULAR = 3
        private const val ETHERNET = 4
        private const val OTHER = 5

        @JvmStatic private external fun nativeStatus(online: Boolean, kind: Int, metered: Boolean)
    }
}
