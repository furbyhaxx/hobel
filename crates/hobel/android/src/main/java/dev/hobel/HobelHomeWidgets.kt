package dev.hobel

import android.app.Activity
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.util.AtomicFile
import android.util.Log
import android.util.SizeF
import android.view.View
import android.widget.RemoteViews
import java.io.File
import java.io.FileNotFoundException
import org.json.JSONArray
import org.json.JSONObject

/** Worker-only widget publication and provider operations. */
object HobelHomeWidgets {
    private const val TAG = "HobelWidgets"
    private val kindPattern = Regex("[a-z][a-z0-9_]{0,47}")
    private const val MAX_CARD = 16384

    private fun failure(code: String, message: String = "") = JSONObject().put("error", code).put("message", message)
    private fun component(context: Context, kind: String): ComponentName {
        require(kindPattern.matches(kind))
        return ComponentName(context.packageName, "dev.hobel.HobelWidget_$kind")
    }
    private fun kind(type: Class<*>): String = type.simpleName.removePrefix("HobelWidget_")
    @Suppress("DEPRECATION")
    private fun info(context: Context, component: ComponentName) =
        context.packageManager.getReceiverInfo(component, PackageManager.GET_META_DATA)
    private fun resource(context: Context, type: String, name: String): Int {
        val id = context.resources.getIdentifier(name, type, context.packageName)
        check(id != 0) { "missing widget resource $type/$name" }
        return id
    }
    private fun store(context: Context, kind: String) = AtomicFile(File(context.noBackupFilesDir, "hobel_widget_$kind.json"))
    private fun emptyStore() = JSONObject().put("version", 1).put("revision", 0).put("overrides", JSONObject())
    private fun load(context: Context, kind: String): JSONObject {
        val file = store(context, kind)
        return try {
            val bytes = file.openRead().use { input ->
                val output = java.io.ByteArrayOutputStream()
                val buffer = ByteArray(8192)
                while (true) {
                    val count = input.read(buffer)
                    if (count < 0) break
                    require(output.size() + count <= 4 * 1024 * 1024)
                    output.write(buffer, 0, count)
                }
                output.toByteArray()
            }
            JSONObject(String(bytes, Charsets.UTF_8)).also {
                require(it.getInt("version") == 1 && it.getLong("revision") >= 0)
                it.getJSONObject("overrides")
            }
        } catch (_: FileNotFoundException) { emptyStore() }
        catch (_: Exception) {
            Log.w(TAG, "Invalid widget snapshot")
            emptyStore()
        }
    }
    private fun save(context: Context, kind: String, data: JSONObject) {
        data.put("revision", data.getLong("revision") + 1)
        val bytes = data.toString().toByteArray(Charsets.UTF_8)
        require(bytes.size <= 4 * 1024 * 1024) { "widget store exceeds limit" }
        val file = store(context, kind)
        val stream = file.startWrite()
        try { stream.write(bytes); file.finishWrite(stream) }
        catch (e: Exception) { file.failWrite(stream); throw e }
    }
    private fun live(context: Context, provider: ComponentName): IntArray =
        AppWidgetManager.getInstance(context).getAppWidgetIds(provider)
    private fun prune(data: JSONObject, ids: IntArray) {
        HobelWidgetState.prune(data, ids.toSet())
    }
    private fun route(url: String, base: String): Boolean {
        val uri = Uri.parse(url)
        val root = Uri.parse(base)
        return uri.isHierarchical && !uri.scheme.isNullOrEmpty() && uri.scheme == root.scheme && uri.userInfo == null
    }
    private fun validate(card: JSONObject, base: String) {
        require(card.toString().toByteArray(Charsets.UTF_8).size <= MAX_CARD)
        require(card.getString("title").isNotEmpty() && card.getString("action").isNotEmpty() && route(card.getString("url"), base))
        val rows = card.getJSONArray("rows")
        require(rows.length() <= 3)
        for (i in 0 until rows.length()) {
            val row = rows.getJSONObject(i)
            require(row.getString("label").isNotEmpty() && route(row.getString("url"), base))
        }
    }
    private fun base(context: Context, provider: ComponentName): String =
        info(context, provider).metaData?.getString("dev.hobel.widget.url") ?: error("missing widget URL")

    /** Called by the shared serial request worker. */
    fun request(context: Context, activity: Activity?, request: JSONObject): JSONObject {
        try {
            val kind = request.getString("kind")
            val provider = component(context, kind)
            info(context, provider)
            val manager = AppWidgetManager.getInstance(context)
            val ids = live(context, provider)
            val op = request.getString("op")
            if (op == "instances") {
                val result = JSONArray()
                ids.sorted().forEach { id ->
                    val options = manager.getAppWidgetOptions(id)
                    result.put(JSONObject().put("id", id).put("width", options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH)).put("height", options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT)))
                }
                return JSONObject().put("instances", result)
            }
            if (op == "request_pin") {
                if (!manager.isRequestPinAppWidgetSupported || activity == null) return failure("Unsupported")
                return HobelRequests.foreground(activity) {
                    if (manager.requestPinAppWidget(provider, null, null)) JSONObject() else failure("Failed", "launcher refused pin request")
                }
            }
            val id = if (op.endsWith("_instance")) request.getInt("id") else 0
            if (op.endsWith("_instance") && id !in ids) return failure("Missing")
            val data = load(context, kind)
            val previous = JSONObject(data.toString())
            prune(data, ids)
            val overrides = data.getJSONObject("overrides")
            when (op) {
                "publish", "publish_instance" -> {
                    val card = request.getJSONObject("card")
                    validate(card, base(context, provider))
                    if (op == "publish") data.put("default", card) else overrides.put(id.toString(), card)
                }
                "clear" -> { data.remove("default"); data.put("overrides", JSONObject()) }
                "clear_instance" -> overrides.remove(id.toString())
                else -> return failure("Invalid", "unknown widget operation")
            }
            save(context, kind, data)
            ids.forEach { cancelTokens(context, provider, it, previous) }
            renderAll(context, provider, data)
            return JSONObject()
        } catch (e: PackageManager.NameNotFoundException) { return failure("Missing") }
        catch (e: IllegalArgumentException) { return failure("Invalid", e.message ?: "invalid widget") }
        catch (_: Exception) { Log.w(TAG, "Widget operation failed"); return failure("Failed", "widget operation failed") }
    }

    internal fun refresh(context: Context, type: Class<*>) {
        try {
            val kind = kind(type)
            val provider = component(context, kind)
            val data = load(context, kind)
            val before = data.getJSONObject("overrides").length()
            prune(data, live(context, provider))
            if (before != data.getJSONObject("overrides").length()) save(context, kind, data)
            renderAll(context, provider, data)
        } catch (_: Exception) { Log.w(TAG, "Widget refresh failed") }
    }
    internal fun deleted(context: Context, type: Class<*>, ids: IntArray) {
        try {
            val kind = kind(type); val provider = component(context, kind); val data = load(context, kind)
            val current = live(context, provider).toSet()
            ids.filter { it !in current }.forEach { cancelTokens(context, provider, it, data) }
            ids.filter { it !in current }.forEach { data.getJSONObject("overrides").remove(it.toString()) }
            prune(data, current.toIntArray()); save(context, kind, data)
        } catch (_: Exception) { Log.w(TAG, "Widget deletion failed") }
    }
    internal fun restored(context: Context, type: Class<*>, oldIds: IntArray, newIds: IntArray) {
        try {
            val kind = kind(type); val provider = component(context, kind); val data = load(context, kind)
            oldIds.forEach { cancelTokens(context, provider, it, data) }
            val current = live(context, provider).toSet()
            HobelWidgetState.restore(data, oldIds, newIds, current); save(context, kind, data)
            newIds.filter { it in current }.forEach {
                AppWidgetManager.getInstance(context).updateAppWidgetOptions(it, Bundle().apply { putBoolean(AppWidgetManager.OPTION_APPWIDGET_RESTORE_COMPLETED, true) })
            }
            renderAll(context, provider, data)
        } catch (_: Exception) { Log.w(TAG, "Widget restore failed") }
    }

    private fun intent(context: Context, provider: ComponentName, id: Int, slot: Int, url: String): Intent {
        val launcher = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: error("missing launcher activity")
        return Intent(Intent.ACTION_VIEW, Uri.parse(url)).setComponent(launcher.component)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
            .putExtra("hobel.widget.instance", id)
            .addCategory("dev.hobel.widget.${provider.className}.$id.$slot")
    }
    private fun cancelTokens(context: Context, provider: ComponentName, id: Int, data: JSONObject) {
        val card = data.getJSONObject("overrides").optJSONObject(id.toString()) ?: data.optJSONObject("default")
        val urls = mutableListOf(card?.optString("url") ?: base(context, provider))
        val rows = card?.optJSONArray("rows") ?: JSONArray()
        for (i in 0 until rows.length()) urls.add(rows.getJSONObject(i).getString("url"))
        urls.forEachIndexed { slot, url ->
            PendingIntent.getActivity(context, 0, intent(context, provider, id, slot, url), PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE)?.cancel()
        }
    }

    private fun renderAll(context: Context, provider: ComponentName, data: JSONObject) {
        val manager = AppWidgetManager.getInstance(context)
        val url = base(context, provider)
        val receiver = info(context, provider)
        val label = receiver.loadLabel(context.packageManager).toString()
        val emptyId = receiver.metaData?.getInt("dev.hobel.widget.empty") ?: 0
        check(emptyId != 0) { "missing widget empty label" }
        val empty = context.getString(emptyId)
        live(context, provider).forEach { id ->
            val card = data.getJSONObject("overrides").optJSONObject(id.toString()) ?: data.optJSONObject("default")
            val safe = try { if (card != null) validate(card, url); card } catch (_: Exception) { null }
            val options = manager.getAppWidgetOptions(id)
            val expanded = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH) >= 220 && options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT) >= 256
            val views = if (Build.VERSION.SDK_INT >= 31) {
                RemoteViews(mapOf(SizeF(120f, 96f) to render(context, provider, id, safe, label, empty, url, false), SizeF(220f, 256f) to render(context, provider, id, safe, label, empty, url, true)))
            } else render(context, provider, id, safe, label, empty, url, expanded)
            if (id in live(context, provider)) manager.updateAppWidget(id, views)
        }
    }
    private fun render(context: Context, provider: ComponentName, id: Int, card: JSONObject?, label: String, empty: String, base: String, expanded: Boolean): RemoteViews {
        val views = RemoteViews(context.packageName, resource(context, "layout", if (expanded) "hobel_widget_expanded" else "hobel_widget_compact"))
        fun view(name: String) = resource(context, "id", "hobel_widget_$name")
        views.setTextViewText(view("title"), card?.optString("title") ?: label)
        views.setTextViewText(view("action"), card?.optString("action") ?: empty)
        fun tap(slot: Int, url: String): PendingIntent {
            return PendingIntent.getActivity(context, 0, intent(context, provider, id, slot, url), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        }
        views.setOnClickPendingIntent(view("action"), tap(0, card?.optString("url") ?: base))
        if (expanded) {
            val rows = card?.optJSONArray("rows") ?: JSONArray()
            val maxRows = when {
                context.resources.configuration.fontScale >= 2f -> 1
                context.resources.configuration.fontScale >= 1.4f -> 2
                else -> 3
            }
            for (i in 0..2) {
                val target = view("row${i + 1}")
                val row = if (i < maxRows) rows.optJSONObject(i) else null
                views.setViewVisibility(target, if (row == null) View.GONE else View.VISIBLE)
                views.setTextViewText(target, row?.optString("label") ?: "")
                if (row != null) views.setOnClickPendingIntent(target, tap(i + 1, row.getString("url")))
            }
        }
        return views
    }
}
