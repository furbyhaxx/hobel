package dev.hobel

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Build
import android.os.Bundle
import android.os.CancellationSignal
import android.os.Handler
import android.os.Looper
import android.os.SystemClock

/** Obtains a single foreground location fix without Play Services. */
object HobelLocation {
    private const val FIX = 0
    private const val DENIED = 1
    private const val UNAVAILABLE = 2
    private const val UNSUPPORTED = 3
    private const val TIMEOUT = 4
    private const val FAILED = 5
    private const val COARSE = Manifest.permission.ACCESS_COARSE_LOCATION
    private const val FINE = Manifest.permission.ACCESS_FINE_LOCATION
    private const val FRESH_FIX_MS = 10_000L

    private sealed interface Pending {
        class Permission : Pending
        class Reading(val timer: Runnable, val stop: () -> Unit) : Pending
    }

    private val main = Handler(Looper.getMainLooper())
    private var activity: Activity? = null
    private val pending = mutableMapOf<Long, Pending>()

    /** Attach on the main thread before creating the HobelView. */
    fun attach(host: Activity) {
        activity?.takeIf { it !== host }?.let(::detach)
        activity = host
    }

    /** Cancel pending fixes when the hosting Activity is destroyed. */
    fun detach(host: Activity) {
        if (activity !== host) return
        activity = null
        for (id in pending.keys.toList()) finish(id, UNAVAILABLE)
    }

    @JvmStatic
    private fun start(id: Long, fine: Boolean, timeoutMs: Long): Boolean {
        if (Looper.myLooper() != Looper.getMainLooper()) return false
        val host = activity ?: return false
        return main.post {
            if (activity !== host || host.isFinishing || host.isDestroyed) {
                report(id, UNSUPPORTED)
                return@post
            }
            val waiting = Pending.Permission()
            pending[id] = waiting
            try {
                val permissions = if (fine) listOf(FINE, COARSE) else listOf(COARSE)
                if (permissions.any { !HobelPermissions.declares(host, it) }) {
                    finish(id, DENIED)
                    return@post
                }
                val queued = HobelPermissions.request(permissions) {
                    if (pending[id] !== waiting) return@request
                    try {
                        val precise = fine && granted(host, FINE)
                        if (precise || granted(host, COARSE)) {
                            locate(host, id, precise, timeoutMs)
                        } else {
                            finish(id, DENIED)
                        }
                    } catch (_: SecurityException) {
                        finish(id, DENIED)
                    } catch (e: RuntimeException) {
                        finish(id, FAILED, message = e.message ?: e.javaClass.simpleName)
                    }
                }
                if (!queued) finish(id, FAILED, message = "could not queue the location permission request")
            } catch (_: SecurityException) {
                finish(id, DENIED)
            } catch (e: RuntimeException) {
                finish(id, FAILED, message = e.message ?: e.javaClass.simpleName)
            }
        }
    }

    private fun granted(host: Activity, permission: String): Boolean =
        host.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION", "MissingPermission")
    private fun locate(host: Activity, id: Long, precise: Boolean, timeoutMs: Long) {
        if (host.isFinishing || host.isDestroyed) {
            finish(id, UNAVAILABLE)
            return
        }
        val manager = host.getSystemService(LocationManager::class.java)
        if (manager == null) {
            finish(id, UNSUPPORTED)
            return
        }
        val providers = buildList {
            if (precise) {
                add(LocationManager.GPS_PROVIDER)
                if (Build.VERSION.SDK_INT >= 31) add(LocationManager.FUSED_PROVIDER)
            } else {
                if (Build.VERSION.SDK_INT >= 31) add(LocationManager.FUSED_PROVIDER)
            }
            add(LocationManager.NETWORK_PROVIDER)
        }
        val available = manager.allProviders
        val provider = providers.firstOrNull { it in available && manager.isProviderEnabled(it) }
        if (provider == null) {
            finish(id, UNAVAILABLE)
            return
        }

        val timer = Runnable { finish(id, TIMEOUT) }
        if (Build.VERSION.SDK_INT >= 30) {
            val signal = CancellationSignal()
            pending[id] = Pending.Reading(timer, signal::cancel)
            manager.getCurrentLocation(provider, signal, host.mainExecutor) { location ->
                finish(id, if (location == null) UNAVAILABLE else FIX, location)
            }
        } else {
            val last = manager.getLastKnownLocation(provider)
            if (last != null && SystemClock.elapsedRealtime() - last.elapsedRealtimeNanos / 1_000_000 in 0..FRESH_FIX_MS) {
                finish(id, FIX, last)
                return
            }
            val listener = object : LocationListener {
                override fun onLocationChanged(location: Location) = finish(id, FIX, location)
                override fun onProviderDisabled(provider: String) = finish(id, UNAVAILABLE)
                override fun onProviderEnabled(provider: String) {}
                override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) {}
            }
            pending[id] = Pending.Reading(timer) { manager.removeUpdates(listener) }
            manager.requestSingleUpdate(provider, listener, Looper.getMainLooper())
        }
        if (pending[id] is Pending.Reading && !main.postDelayed(timer, timeoutMs)) {
            finish(id, FAILED, message = "could not schedule the location timeout")
        }
    }

    private fun finish(id: Long, status: Int, location: Location? = null, message: String? = null) {
        val request = pending.remove(id) ?: return
        if (request is Pending.Reading) {
            main.removeCallbacks(request.timer)
            runCatching(request.stop)
        }
        report(id, status, location, message)
    }

    private fun report(id: Long, status: Int, location: Location? = null, message: String? = null) {
        nativeLocationResult(id, status, location?.latitude ?: Double.NaN, location?.longitude ?: Double.NaN,
            location?.takeIf { it.hasAccuracy() }?.accuracy ?: Float.NaN,
            location?.takeIf { it.hasAltitude() }?.altitude ?: Double.NaN, location?.time ?: -1, message)
    }

    @JvmStatic private external fun nativeLocationResult(id: Long, status: Int, latitude: Double, longitude: Double,
        accuracy: Float, altitude: Double, timestamp: Long, message: String?)
}
