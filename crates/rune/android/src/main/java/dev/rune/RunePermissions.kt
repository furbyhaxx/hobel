package dev.rune

import android.app.Activity
import android.content.pm.PackageManager
import android.os.Handler
import android.os.Looper
import java.lang.ref.WeakReference

/** Runtime permissions for Rune features, without an AndroidX activity dependency. */
object RunePermissions {
    private const val GRANTED = 0
    private const val DENIED = 1
    private const val UNDETERMINED = 2
    private const val RESTRICTED = 3
    private const val FIRST_REQUEST = 0x5600
    private const val LAST_REQUEST = 0x56ff
    private const val PREFERENCES = "dev.rune.permissions"

    private class Request(val permission: String, val sinks: MutableList<(Int) -> Unit>)
    private class Active(val code: Int, val request: Request)

    @Volatile private var activity = WeakReference<Activity>(null)
    private val main = Handler(Looper.getMainLooper())
    private val queue = ArrayDeque<Request>()
    private var active: Active? = null
    private var nextCode = FIRST_REQUEST

    /** Call on the main thread before constructing the RuneView. */
    fun attach(host: Activity) {
        activity.get()?.takeIf { it !== host }?.let(::detach)
        activity = WeakReference(host)
    }

    /** Call on the main thread when the Activity is destroyed. */
    fun detach(host: Activity) {
        if (activity.get() !== host) return
        activity.clear()
        active?.request?.let { answer(it, RESTRICTED) }
        active = null
        while (queue.isNotEmpty()) answer(queue.removeFirst(), RESTRICTED)
    }

    @JvmStatic
    private fun query(permission: String): Int {
        val host = activity.get() ?: return RESTRICTED
        return status(host, permission)
    }

    @Suppress("DEPRECATION")
    private fun status(host: Activity, permission: String): Int {
        if (host.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) return GRANTED
        val manager = host.packageManager
        val declared = manager.getPackageInfo(host.packageName, PackageManager.GET_PERMISSIONS)
            .requestedPermissions?.contains(permission) == true
        if (!declared || manager.isPermissionRevokedByPolicy(permission, host.packageName)) return RESTRICTED
        val asked = host.getSharedPreferences(PREFERENCES, Activity.MODE_PRIVATE).getBoolean(permission, false)
        return if (!asked || host.shouldShowRequestPermissionRationale(permission)) UNDETERMINED else DENIED
    }

    @JvmStatic
    private fun request(permission: String, token: Long): Boolean =
        request(permission) { status -> nativeResult(token, status) }

    /**
     * Asks for [permission] once its turn in Rune's single request queue comes, then calls
     * [onResult] on the main thread with the resulting status. Android shows one permission
     * dialog at a time, so every Rune feature goes through this queue.
     */
    fun request(permission: String, onResult: (Int) -> Unit): Boolean = main.post {
        val matching = active?.request?.takeIf { it.permission == permission }
            ?: queue.find { it.permission == permission }
        if (matching != null) matching.sinks.add(onResult)
        else queue.addLast(Request(permission, mutableListOf(onResult)))
        launchNext()
    }

    private fun launchNext() {
        while (active == null && queue.isNotEmpty()) {
            val request = queue.removeFirst()
            val host = activity.get()
            val status = if (host == null || host.isFinishing || host.isDestroyed) RESTRICTED
                else status(host, request.permission)
            if (status != UNDETERMINED || host == null) {
                answer(request, status)
                continue
            }
            val code = nextCode
            nextCode = if (code == LAST_REQUEST) FIRST_REQUEST else code + 1
            active = Active(code, request)
            host.requestPermissions(arrayOf(request.permission), code)
        }
    }

    /** Forward Activity.onRequestPermissionsResult here; returns true for a Rune request. */
    fun deliver(host: Activity, code: Int, permissions: Array<out String>, grants: IntArray): Boolean {
        if (code !in FIRST_REQUEST..LAST_REQUEST) return false
        val current = active ?: return true
        if (activity.get() !== host || current.code != code) return true
        active = null
        val index = permissions.indexOf(current.request.permission)
        val grant = grants.getOrNull(index)
        if (grant != null) {
            host.getSharedPreferences(PREFERENCES, Activity.MODE_PRIVATE).edit()
                .putBoolean(current.request.permission, true).apply()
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
