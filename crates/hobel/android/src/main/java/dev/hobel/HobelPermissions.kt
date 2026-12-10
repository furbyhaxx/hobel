package dev.hobel

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import java.lang.ref.WeakReference

/** Runtime permissions for Hobel features, without an AndroidX activity dependency. */
object HobelPermissions {
    private const val GRANTED = 0
    private const val DENIED = 1
    private const val UNDETERMINED = 2
    private const val RESTRICTED = 3
    private const val FIRST_REQUEST = 0x5600
    private const val LAST_REQUEST = 0x56ff
    private const val PREFERENCES = "dev.hobel.permissions"

    internal fun isGranted(status: Int): Boolean = status == GRANTED

    private class Request(val permissions: List<String>, val sinks: MutableList<(Int) -> Unit>) {
        val permission: String get() = permissions.first()
    }
    private class Active(val code: Int, val request: Request)

    @Volatile private var activity = WeakReference<Activity>(null)
    private val main = Handler(Looper.getMainLooper())
    private val queue = ArrayDeque<Request>()
    private var active: Active? = null
    private var nextCode = FIRST_REQUEST

    /** Call on the main thread before constructing the HobelView. */
    fun attach(host: Activity) {
        activity.get()?.takeIf { it !== host }?.let(::detach)
        activity = WeakReference(host)
    }

    /** Call on the main thread when the Activity is destroyed. */
    fun detach(host: Activity) {
        if (activity.get() !== host) return
        activity.clear()
        val current = active
        active = null
        current?.request?.let { answer(it, RESTRICTED) }
        while (queue.isNotEmpty()) answer(queue.removeFirst(), RESTRICTED)
    }

    @JvmStatic
    private fun query(permission: String): Int {
        val host = activity.get() ?: return RESTRICTED
        return status(host, permission)
    }

    @Suppress("DEPRECATION")
    private fun status(host: Activity, permission: String): Int {
        if (permission == Manifest.permission.POST_NOTIFICATIONS && Build.VERSION.SDK_INT < 33) {
            return GRANTED
        }
        if (permission == Manifest.permission.READ_MEDIA_AUDIO && Build.VERSION.SDK_INT < 33) {
            return RESTRICTED
        }
        if (permission == Manifest.permission.READ_EXTERNAL_STORAGE && Build.VERSION.SDK_INT >= 33) {
            return RESTRICTED
        }
        if (host.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) return GRANTED
        val manager = host.packageManager
        if (!declares(host, permission) || manager.isPermissionRevokedByPolicy(permission, host.packageName)) return RESTRICTED
        val asked = host.getSharedPreferences(PREFERENCES, Activity.MODE_PRIVATE).getBoolean(permission, false)
        return if (!asked || host.shouldShowRequestPermissionRationale(permission)) UNDETERMINED else DENIED
    }

    @Suppress("DEPRECATION")
    internal fun declares(host: Activity, permission: String): Boolean =
        host.packageManager.getPackageInfo(host.packageName, PackageManager.GET_PERMISSIONS)
            .requestedPermissions?.contains(permission) == true

    @JvmStatic
    private fun request(permission: String, token: Long): Boolean =
        request(permission) { status -> nativeResult(token, status) }

    /**
     * Asks for [permission] once its turn in Hobel's single request queue comes, then calls
     * [onResult] on the main thread with the resulting status. Android shows one permission
     * dialog at a time, so every Hobel feature goes through this queue.
     */
    fun request(permission: String, onResult: (Int) -> Unit): Boolean =
        request(listOf(permission), onResult)

    internal fun request(permissions: List<String>, onResult: (Int) -> Unit): Boolean {
        val host = activity.get()
        return main.post {
            if (host == null || activity.get() !== host) {
                onResult(RESTRICTED)
                return@post
            }
            val matching = active?.request?.takeIf { it.permissions == permissions }
                ?: queue.find { it.permissions == permissions }
            if (matching != null) matching.sinks.add(onResult)
            else queue.addLast(Request(permissions, mutableListOf(onResult)))
            launchNext()
        }
    }

    private fun launchNext() {
        while (active == null && queue.isNotEmpty()) {
            val request = queue.removeFirst()
            val host = activity.get()
            val status = if (host == null || host.isFinishing || host.isDestroyed) RESTRICTED
                else runCatching { status(host, request.permission) }.getOrDefault(RESTRICTED)
            if (status != UNDETERMINED || host == null) {
                answer(request, status)
                continue
            }
            val code = nextCode
            nextCode = if (code == LAST_REQUEST) FIRST_REQUEST else code + 1
            active = Active(code, request)
            try {
                host.requestPermissions(request.permissions.toTypedArray(), code)
            } catch (_: RuntimeException) {
                active = null
                answer(request, RESTRICTED)
            }
        }
    }

    /** Forward Activity.onRequestPermissionsResult here; returns true for a Hobel request. */
    fun deliver(host: Activity, code: Int, permissions: Array<out String>, grants: IntArray): Boolean {
        if (code !in FIRST_REQUEST..LAST_REQUEST) return false
        val current = active ?: return true
        if (activity.get() !== host || current.code != code) return true
        active = null
        val index = permissions.indexOf(current.request.permission)
        val grant = grants.getOrNull(index)
        if (grants.isNotEmpty()) {
            val asked = host.getSharedPreferences(PREFERENCES, Activity.MODE_PRIVATE).edit()
            for (permission in permissions.take(grants.size)) asked.putBoolean(permission, true)
            asked.apply()
        }
        answer(current.request, when (grant) {
            PackageManager.PERMISSION_GRANTED -> GRANTED
            null -> UNDETERMINED
            else -> DENIED
        })
        launchNext()
        return true
    }

    private fun answer(request: Request, status: Int) {
        for (sink in request.sinks) sink(status)
    }

    @JvmStatic private external fun nativeResult(token: Long, status: Int)
}
