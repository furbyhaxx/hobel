package dev.hobel

import android.app.Activity
import android.content.ClipData
import android.content.ClipDescription
import android.content.Context
import android.content.Intent
import android.net.Uri
import java.io.File
import java.io.IOException
import java.util.UUID

internal object HobelShare {
    private const val MAX_AGE_MS = 24 * 60 * 60 * 1000L
    private const val MAX_CACHE_FILES = 512
    private const val MAX_CACHE_BYTES = 128L * 1024L * 1024L

    internal fun directory(context: Context) = File(context.cacheDir, "hobel-share")

    @Synchronized
    fun prepare(context: Context, text: String, subject: String?, names: Array<String>, mimes: Array<String>, bytes: Array<ByteArray>): Intent {
        val cache = directory(context)
        if (!cache.mkdirs() && !cache.isDirectory) throw IOException("could not create share cache")
        val cutoff = System.currentTimeMillis() - MAX_AGE_MS
        val existing = cache.listFiles()?.filterNot { it.lastModified() < cutoff && it.delete() }
            ?: throw IOException("could not list share cache")
        if (existing.size + names.size > MAX_CACHE_FILES ||
            existing.sumOf { it.length() } + bytes.sumOf { it.size.toLong() } > MAX_CACHE_BYTES) {
            throw IOException("Android share cache is full")
        }
        val created = ArrayList<File>()
        val streams = ArrayList<Uri>()
        try {
            for (i in names.indices) {
                val id = UUID.randomUUID().toString()
                val file = File(cache, id)
                created.add(file)
                file.writeBytes(bytes[i])
                streams.add(HobelCaptureProvider.shareUri(context, id, names[i], mimes[i]))
            }
            val type = mimes.first()
            val family = type.substringBefore('/')
            val common = when {
                mimes.all { it == type } -> type
                mimes.all { it.substringBefore('/') == family } -> "$family/*"
                else -> "*/*"
            }
            return Intent(if (streams.size == 1) Intent.ACTION_SEND else Intent.ACTION_SEND_MULTIPLE).apply {
                this.type = common
                if (text.isNotEmpty()) putExtra(Intent.EXTRA_TEXT, text)
                if (!subject.isNullOrEmpty()) putExtra(Intent.EXTRA_SUBJECT, subject)
                if (streams.size == 1) putExtra(Intent.EXTRA_STREAM, streams.first())
                else putParcelableArrayListExtra(Intent.EXTRA_STREAM, streams)
                clipData = ClipData(ClipDescription("", arrayOf(common)), ClipData.Item(streams.first())).apply {
                    streams.drop(1).forEach { addItem(ClipData.Item(it)) }
                }
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
        } catch (e: Exception) {
            created.forEach { it.delete() }
            throw e
        }
    }

    fun launch(context: Context, activity: Activity?, send: Intent, title: String?) {
        if (activity?.isDestroyed == true || activity?.isFinishing == true) throw IOException("share activity closed")
        val chooser = Intent.createChooser(send, title)
        if (activity == null) chooser.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        (activity ?: context).startActivity(chooser)
    }

    @Suppress("DEPRECATION")
    fun receive(view: HobelView, intent: Intent?) {
        if (intent?.action != Intent.ACTION_SEND && intent?.action != Intent.ACTION_SEND_MULTIPLE) return
        val content = try {
            val text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()
                ?: intent.clipData?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.text?.toString()
            val subject = intent.getCharSequenceExtra(Intent.EXTRA_SUBJECT)?.toString()
            val uris = linkedSetOf<Uri>()
            if (intent.action == Intent.ACTION_SEND) {
                (intent.getParcelableExtra<android.os.Parcelable>(Intent.EXTRA_STREAM) as? Uri)?.let(uris::add)
            } else {
                intent.getParcelableArrayListExtra<android.os.Parcelable>(Intent.EXTRA_STREAM)?.filterIsInstance<Uri>()?.let(uris::addAll)
            }
            intent.clipData?.let { clip ->
                for (i in 0 until clip.itemCount) clip.getItemAt(i).uri?.let(uris::add)
            }
            val urls = uris.filter { it.scheme == "content" && it.authority != null }.map(Uri::toString).toTypedArray()
            Triple(text, subject, urls)
        } catch (_: RuntimeException) {
            return
        }
        val (text, subject, urls) = content
        if (text != null || subject != null || urls.isNotEmpty()) view.deliverIncomingShare(text, subject, intent.type, urls)
    }
}
