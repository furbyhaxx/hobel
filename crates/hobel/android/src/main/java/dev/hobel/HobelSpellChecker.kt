package dev.hobel

import android.content.Context
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.provider.UserDictionary
import android.view.textservice.SentenceSuggestionsInfo
import android.view.textservice.SpellCheckerSession
import android.view.textservice.SuggestionsInfo
import android.view.textservice.TextInfo
import android.view.textservice.TextServicesManager
import java.util.Locale
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/** The native spell worker waits for a reply; the session's own looper must remain free. */
internal class HobelSpellChecker(context: Context) {
    private val app = context.applicationContext
    private var handler: Handler? = null
    private var closed = false
    private var pending: Request? = null // Spell looper only.
    private val busy = AtomicBoolean()

    @Synchronized
    private fun worker(): Handler? {
        if (closed) return null
        return handler ?: Handler(HandlerThread("HobelSpell").apply { start() }.looper).also { handler = it }
    }

    fun check(language: String, text: String): String? {
        if (Looper.myLooper() == Looper.getMainLooper()) return null
        val worker = worker() ?: return null
        // Don't queue more text behind a stalled Binder call after a timeout.
        if (!busy.compareAndSet(false, true)) return null
        val request = Request()
        if (!worker.post { request.start(language, text) }) {
            busy.set(false)
            return null
        }
        return try {
            if (request.done.await(1000, TimeUnit.MILLISECONDS)) request.reply else null
        } catch (_: InterruptedException) {
            Thread.currentThread().interrupt()
            null
        } finally {
            worker.post { request.finish(null) }
        }
    }

    fun addToDictionary(word: String) {
        worker()?.post {
            try {
                UserDictionary.Words.addWord(app, word, 250, null, Locale.getDefault())
            } catch (_: RuntimeException) {
                // Some providers restrict writes. The native checker also remembers learned words.
            }
        }
    }

    @Synchronized
    fun close() {
        closed = true
        handler?.let { worker ->
            worker.post { pending?.finish(null) }
            worker.looper.quitSafely()
        }
        handler = null
    }

    private inner class Request : SpellCheckerSession.SpellCheckerSessionListener {
        val done = CountDownLatch(1)
        var reply: String? = null
        private var session: SpellCheckerSession? = null

        fun start(language: String, text: String) {
            pending = this
            try {
                val manager = app.getSystemService(TextServicesManager::class.java) ?: return finish(null)
                val locale = Locale.forLanguageTag(language)
                // Before API 31 only the settings-aware overload respects the system off switch.
                val useSettings = Build.VERSION.SDK_INT < 31 || locale.language == Locale.getDefault().language
                if (Build.VERSION.SDK_INT >= 31 && !manager.isSpellCheckerEnabled) return finish(null)
                session = manager.newSpellCheckerSession(null, locale, this, useSettings) ?: return finish(null)
                session?.getSentenceSuggestions(arrayOf(TextInfo(text)), 5)
            } catch (_: RuntimeException) {
                finish(null)
            }
        }

        fun finish(result: String?) {
            if (pending !== this) return
            pending = null
            reply = result
            busy.set(false)
            done.countDown()
            try {
                session?.close()
            } catch (_: RuntimeException) {
                // The remote spell service can die between the callback and close.
            }
            session = null
        }

        override fun onGetSentenceSuggestions(results: Array<out SentenceSuggestionsInfo>?) {
            val sentence = results?.firstOrNull() ?: return finish(null)
            try {
                finish(buildString {
                    for (i in 0 until sentence.suggestionsCount) {
                        val info = sentence.getSuggestionsInfoAt(i) ?: continue
                        val flags = info.suggestionsAttributes
                        if (flags and SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO == 0 ||
                            flags and SuggestionsInfo.RESULT_ATTR_IN_THE_DICTIONARY != 0 ||
                            flags and SuggestionsInfo.RESULT_ATTR_DONT_SHOW_UI_FOR_SUGGESTIONS != 0
                        ) continue
                        append(sentence.getOffsetAt(i)).append('\t').append(sentence.getLengthAt(i))
                        for (n in 0 until minOf(5, info.suggestionsCount)) {
                            val candidate = info.getSuggestionAt(n) ?: continue
                            if (candidate.length <= 256 && candidate.none { it.isISOControl() }) {
                                append('\t').append(candidate)
                            }
                        }
                        append('\n')
                    }
                })
            } catch (_: RuntimeException) {
                finish(null)
            }
        }

        override fun onGetSuggestions(results: Array<out SuggestionsInfo>?) = finish(null)
    }
}
