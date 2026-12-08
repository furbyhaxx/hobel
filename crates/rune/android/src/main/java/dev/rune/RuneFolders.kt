package dev.rune

import android.content.ContentResolver
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import java.io.IOException

internal object RuneFolders {
    fun intent() = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(
        Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION
    )

    fun picked(resolver: ContentResolver, data: Intent): Uri {
        val uri = data.data?.takeIf { it.scheme == "content" && DocumentsContract.isTreeUri(it) }
            ?: throw IOException("Android returned no document tree")
        if (data.flags and Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION != 0 &&
            data.flags and Intent.FLAG_GRANT_READ_URI_PERMISSION != 0) {
            try {
                resolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            } catch (_: SecurityException) {
                // The temporary grant still works for this activity.
            }
        }
        return uri
    }

    fun list(resolver: ContentResolver, uri: Uri): Array<String> {
        val id = if (uri.pathSegments.size == 2) DocumentsContract.getTreeDocumentId(uri)
                 else DocumentsContract.getDocumentId(uri)
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(uri, id)
        val columns = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE)
        val rows = ArrayList<String>()
        val cursor = resolver.query(children, columns, null, null, null)
            ?: throw IOException("Android returned no tree listing")
        cursor.use {
            val idIndex = it.getColumnIndexOrThrow(Document.COLUMN_DOCUMENT_ID)
            val nameIndex = it.getColumnIndexOrThrow(Document.COLUMN_DISPLAY_NAME)
            val mimeIndex = it.getColumnIndexOrThrow(Document.COLUMN_MIME_TYPE)
            while (it.moveToNext()) {
                val childId = it.getString(idIndex) ?: continue
                rows.add(DocumentsContract.buildDocumentUriUsingTree(uri, childId).toString())
                rows.add(it.getString(nameIndex).orEmpty())
                rows.add(it.getString(mimeIndex).orEmpty())
            }
        }
        return rows.toTypedArray()
    }
}
