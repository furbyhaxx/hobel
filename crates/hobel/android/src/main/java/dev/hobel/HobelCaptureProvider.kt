package dev.hobel

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import java.io.File
import java.io.FileNotFoundException

/** Grants access to individual camera captures or read-only share attachments. */
class HobelCaptureProvider : ContentProvider() {
    override fun onCreate() = true

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val item = item(uri)
        if (item.shared && mode != "r") throw FileNotFoundException()
        return ParcelFileDescriptor.open(item.file, ParcelFileDescriptor.parseMode(mode) and ParcelFileDescriptor.MODE_CREATE.inv())
    }

    override fun getType(uri: Uri): String = item(uri).mime

    override fun query(uri: Uri, projection: Array<out String>?, selection: String?, selectionArgs: Array<out String>?, order: String?): Cursor {
        val item = item(uri)
        val columns = (projection ?: arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE))
            .filter { it == OpenableColumns.DISPLAY_NAME || it == OpenableColumns.SIZE }
        return MatrixCursor(columns.toTypedArray(), 1).apply {
            addRow(columns.map { if (it == OpenableColumns.DISPLAY_NAME) item.name else item.file.length() })
        }
    }

    override fun insert(uri: Uri, values: ContentValues?): Uri? = throw UnsupportedOperationException()
    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?): Int = throw UnsupportedOperationException()
    override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<out String>?): Int = throw UnsupportedOperationException()

    private data class Item(val file: File, val name: String, val mime: String, val shared: Boolean)

    private fun item(uri: Uri): Item {
        val host = context ?: throw FileNotFoundException()
        if (uri.authority != authority(host)) throw FileNotFoundException()
        val parts = uri.pathSegments
        if (parts.size == 4 && parts[0] == "share" && ID.matches(parts[1])) {
            return Item(File(HobelShare.directory(host), parts[1]), parts[3], parts[2], true)
        }
        if (parts.size == 2 && parts[0] == "apk" && APK_NAME.matches(parts[1])) {
            return Item(File(apkDirectory(host), parts[1]), parts[1], MIME_APK, true)
        }
        val name = parts.singleOrNull()?.takeIf(NAME::matches) ?: throw FileNotFoundException()
        return Item(File(directory(host), name), name, "image/jpeg", false)
    }

    companion object {
        private const val UUID = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}"
        private const val MIME_APK = "application/vnd.android.package-archive"
        private val ID = Regex(UUID)
        private val NAME = Regex("$UUID\\.jpg")
        private val APK_NAME = Regex("[A-Za-z0-9._-]+\\.apk")
        private fun authority(host: Context) = "${host.packageName}.hobel.capture"
        internal fun directory(host: Context): File = File(host.cacheDir, "hobel-capture")
        internal fun apkDirectory(host: Context): File = File(host.cacheDir, "hobel-updates")
        internal fun uri(host: Context, name: String): Uri =
            Uri.Builder().scheme("content").authority(authority(host)).appendPath(name).build()
        internal fun shareUri(host: Context, id: String, name: String, mime: String): Uri =
            uri(host, "share").buildUpon().appendPath(id).appendPath(mime).appendPath(name).build()
        internal fun apkUri(host: Context, name: String): Uri =
            uri(host, "apk").buildUpon().appendPath(name).build()
    }
}
