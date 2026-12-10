package dev.hobel

import android.Manifest
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import java.io.File
import java.io.IOException
import java.util.UUID

/** Bridges one delegated camera request to the Activity result and owns its temporary URI grant. */
object HobelCapture {
    private const val CAPTURED = 0
    private const val CANCELLED = 1
    private const val DENIED = 2
    private const val UNSUPPORTED = 3
    private const val FAILED = 4
    private const val FIRST_REQUEST = 0x5700
    private const val LAST_REQUEST = 0x57ff
    private const val URI_FLAGS = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION

    private sealed interface Pending {
        val id: Long
        class Permission(override val id: Long) : Pending
        class Camera(override val id: Long, val code: Int, val photo: File, val uri: Uri) : Pending
    }

    private val main = Handler(Looper.getMainLooper())
    private var activity: Activity? = null
    private var pending: Pending? = null
    private var nextCode = FIRST_REQUEST

    /** Attach on the main thread before creating the HobelView. */
    fun attach(host: Activity) {
        activity?.takeIf { it !== host }?.let(::detach)
        activity = host
    }

    /** Cancel any pending capture when the hosting Activity is destroyed. */
    fun detach(host: Activity) {
        if (activity !== host) return
        activity = null
        val request = pending ?: return
        if (request is Pending.Camera) cleanup(host, request, keepPhoto = false)
        finish(request, CANCELLED)
    }

    @JvmStatic
    private fun start(id: Long, front: Boolean): Boolean {
        if (Looper.myLooper() != Looper.getMainLooper()) return false
        val host = activity ?: return false
        return main.post {
            if (activity !== host || host.isFinishing || host.isDestroyed) {
                nativeCaptureResult(id, UNSUPPORTED, null)
                return@post
            }
            if (pending != null) {
                nativeCaptureResult(id, FAILED, "another camera request is already open")
                return@post
            }
            val request = Pending.Permission(id)
            pending = request
            try {
                val permission = Manifest.permission.CAMERA
                if (HobelPermissions.declares(host, permission)
                    && host.checkSelfPermission(permission) != PackageManager.PERMISSION_GRANTED) {
                    val queued = HobelPermissions.request(permission) {
                        if (pending !== request) return@request
                        if (HobelPermissions.isGranted(it)) launch(host, request, front)
                        else finish(request, DENIED)
                    }
                    if (!queued) finish(request, FAILED, "could not queue the camera permission request")
                } else {
                    launch(host, request, front)
                }
            } catch (e: SecurityException) {
                finish(request, DENIED)
            } catch (e: RuntimeException) {
                finish(request, FAILED, e.message ?: e.javaClass.simpleName)
            }
        }
    }

    @Suppress("DEPRECATION")
    private fun launch(host: Activity, request: Pending.Permission, front: Boolean) {
        if (host.isFinishing || host.isDestroyed) {
            finish(request, CANCELLED)
            return
        }
        val photo: File
        val uri: Uri
        try {
            photo = File(HobelCaptureProvider.directory(host), "${UUID.randomUUID()}.jpg")
            uri = HobelCaptureProvider.uri(host, photo.name)
        } catch (e: RuntimeException) {
            finish(request, FAILED, e.message ?: e.javaClass.simpleName)
            return
        }
        val code = nextCode
        nextCode = if (code == LAST_REQUEST) FIRST_REQUEST else code + 1
        val camera = Pending.Camera(request.id, code, photo, uri)
        pending = camera
        val status = try {
            if (host.packageManager.resolveContentProvider(uri.authority!!, 0) == null) {
                throw IOException("HobelCaptureProvider is missing from the app manifest")
            }
            photo.parentFile?.mkdirs()
            if (!photo.createNewFile()) throw IOException("could not create a camera output file")
            val intent = Intent(MediaStore.ACTION_IMAGE_CAPTURE).apply {
                putExtra(MediaStore.EXTRA_OUTPUT, uri)
                clipData = ClipData.newRawUri("Hobel photo", uri)
                addFlags(URI_FLAGS)
                putExtra("android.intent.extras.CAMERA_FACING", if (front) 1 else 0)
                if (front) putExtra("android.intent.extra.USE_FRONT_CAMERA", true)
            }
            host.startActivityForResult(intent, code)
            return
        } catch (_: ActivityNotFoundException) {
            UNSUPPORTED to null
        } catch (_: SecurityException) {
            DENIED to null
        } catch (e: Exception) {
            FAILED to (e.message ?: e.javaClass.simpleName)
        }
        cleanup(host, camera, keepPhoto = false)
        finish(camera, status.first, status.second)
    }

    /** Forward Activity.onActivityResult here; returns true for a Hobel camera request. */
    fun deliver(host: Activity, code: Int, result: Int): Boolean {
        if (code !in FIRST_REQUEST..LAST_REQUEST) return false
        val request = pending as? Pending.Camera ?: return true
        if (activity !== host || code != request.code) return true
        val hasPhoto = result == Activity.RESULT_OK && runCatching { request.photo.length() > 0 }.getOrDefault(false)
        cleanup(host, request, keepPhoto = hasPhoto)
        when {
            hasPhoto -> finish(request, CAPTURED, request.photo.absolutePath)
            result == Activity.RESULT_OK -> finish(request, FAILED, "camera did not write a photo")
            result == Activity.RESULT_CANCELED -> finish(request, CANCELLED)
            else -> finish(request, FAILED, "unexpected camera result $result")
        }
        return true
    }

    private fun cleanup(host: Activity, request: Pending.Camera, keepPhoto: Boolean) {
        runCatching { host.revokeUriPermission(request.uri, URI_FLAGS) }
        if (!keepPhoto) runCatching { request.photo.delete() }
    }

    private fun finish(request: Pending, status: Int, value: String? = null) {
        if (pending !== request) return
        pending = null
        nativeCaptureResult(request.id, status, value)
    }

    @JvmStatic private external fun nativeCaptureResult(id: Long, status: Int, value: String?)
}
