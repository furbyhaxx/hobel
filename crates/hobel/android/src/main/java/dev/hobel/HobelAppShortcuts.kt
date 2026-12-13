package dev.hobel

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.graphics.drawable.Icon
import android.net.Uri
import android.os.UserManager
import org.json.JSONArray
import org.json.JSONObject

/** Framework shortcut operations, called on HobelRequests' shortcuts worker. */
object HobelAppShortcuts {
    private const val PREFIX = "hobel.dynamic."
    private var pending: JSONObject? = null
    private val applied = mutableMapOf<String, String>()

    private class Problem(val code: String, message: String = code) : Exception(message)
    private data class Item(val id: String, val label: String, val longLabel: String?, val url: String, val icon: String?)

    private fun failure(code: String, message: String? = null): JSONObject = JSONObject().put("error", code).also {
        if (message != null) it.put("message", message)
    }

    private fun manager(context: Context): ShortcutManager = context.getSystemService(ShortcutManager::class.java)
        ?: throw Problem("Unsupported")

    private fun launcher(context: Context): ComponentName = context.packageManager
        .getLaunchIntentForPackage(context.packageName)?.component ?: throw Problem("Unsupported", "no launcher activity")

    private fun id(value: String): String {
        if (!value.matches(Regex("[A-Za-z0-9_.-]{1,128}"))) throw Problem("Invalid", "invalid shortcut ID")
        return PREFIX + value
    }

    private fun item(context: Context, activity: ComponentName, json: JSONObject): Item {
        val key = id(json.optString("id"))
        val label = json.optString("label")
        val longLabel = if (json.isNull("long_label")) null else json.optString("long_label")
        val icon = if (json.isNull("icon")) null else json.optString("icon")
        val url = json.optString("url")
        if (label.isBlank() || (longLabel != null && longLabel.isBlank())) throw Problem("Invalid", "empty label")
        if (icon != null && (!icon.matches(Regex("[a-z0-9_]+")) || context.resources.getIdentifier(icon, "drawable", context.packageName) == 0)) {
            throw Problem("Invalid", "missing drawable")
        }
        val uri = Uri.parse(url)
        if (!uri.isHierarchical || uri.scheme.isNullOrBlank() || uri.host.isNullOrBlank() || uri.userInfo != null || uri.fragment != null) {
            throw Problem("Invalid", "invalid route")
        }
        val probe = Intent(Intent.ACTION_VIEW, uri).addCategory(Intent.CATEGORY_BROWSABLE).setPackage(context.packageName)
        @Suppress("DEPRECATION")
        val matches = context.packageManager.queryIntentActivities(probe, 0)
        if (matches.none { it.activityInfo?.let { a -> a.packageName == activity.packageName && a.name == activity.className } == true }) {
            throw Problem("Invalid", "route is not handled by the launcher")
        }
        return Item(key, label, longLabel, url, icon)
    }

    private fun build(context: Context, activity: ComponentName, item: Item, rank: Int): ShortcutInfo {
        val iconId = item.icon?.let { context.resources.getIdentifier(it, "drawable", context.packageName) }
            ?: context.applicationInfo.icon
        if (iconId == 0) throw Problem("Invalid", "missing application icon")
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(item.url)).setComponent(activity)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        val builder = ShortcutInfo.Builder(context, item.id).setActivity(activity).setShortLabel(item.label)
            .setIntent(intent).setIcon(Icon.createWithResource(context, iconId)).setRank(rank)
        item.longLabel?.let { builder.setLongLabel(it) }
        return builder.build()
    }

    private fun actual(manager: ShortcutManager, requested: List<Item>): JSONObject {
        val published = manager.dynamicShortcuts.filter { it.id.startsWith(PREFIX) }.sortedBy { it.rank }.map { it.id.removePrefix(PREFIX) }
        val present = published.toSet()
        return JSONObject().put("published", JSONArray(published))
            .put("omitted", JSONArray(requested.map { it.id.removePrefix(PREFIX) }.filterNot { it in present }))
    }

    private fun throttled(manager: ShortcutManager, requested: List<Item>): JSONObject = actual(manager, requested).put("error", "RateLimited")

    private fun publish(context: Context, manager: ShortcutManager, request: JSONObject): JSONObject {
        val activity = launcher(context)
        val array = request.optJSONArray("actions") ?: throw Problem("Invalid", "missing actions")
        val items = (0 until array.length()).map { item(context, activity, array.getJSONObject(it)) }
        if (items.map { it.id }.toSet().size != items.size) throw Problem("Invalid", "duplicate shortcut ID")
        val existing = manager.dynamicShortcuts
        val all = (existing + manager.pinnedShortcuts + manager.manifestShortcuts).associateBy { it.id }
        if (items.any { all[it.id]?.isImmutable == true }) throw Problem("Immutable")
        val staticCount = manager.manifestShortcuts.count { it.activity == activity }
        val foreignCount = existing.count { it.activity == activity && !it.id.startsWith(PREFIX) }
        val capacity = (manager.maxShortcutCountPerActivity - staticCount - foreignCount).coerceAtLeast(0)
        val selected = items.take(capacity)
        val built = items.mapIndexed { rank, it -> build(context, activity, it, rank) }
        val selectedIds = selected.map { it.id }.toSet()
        val removed = existing.filter { it.id.startsWith(PREFIX) && it.id !in selectedIds }.map { it.id }
        try {
            if (removed.isNotEmpty()) {
                manager.removeDynamicShortcuts(removed)
                removed.forEach { applied.remove(it) }
            }
            val dynamic = existing.associateBy { it.id }
            val changed = selected.zip(built).filter { (item, info) ->
                val old = dynamic[item.id]
                val fingerprint = item.toString() + ":" + info.rank
                old == null || old.activity != activity || old.rank != info.rank || old.shortLabel?.toString() != item.label ||
                    old.longLabel?.toString() != item.longLabel || old.intent?.dataString != item.url || applied[item.id] != fingerprint
            }
            val pinnedOnly = manager.pinnedShortcuts.filter { it.id !in selectedIds && !it.isDynamic }.associateBy { it.id }
            val pinnedChanges = items.filter { it.id in pinnedOnly }.map { value ->
                val old = pinnedOnly.getValue(value.id)
                value to build(context, activity, value, old.rank)
            }.filter { (value, info) ->
                val old = pinnedOnly.getValue(value.id)
                old.shortLabel?.toString() != value.label || old.longLabel?.toString() != value.longLabel ||
                    old.intent?.dataString != value.url || applied[value.id] != value.toString() + ":" + info.rank
            }
            if ((changed.isNotEmpty() || pinnedChanges.isNotEmpty()) && manager.isRateLimitingActive) {
                pending = JSONObject(request.toString())
                return throttled(manager, items)
            }
            if (changed.isNotEmpty() && !manager.addDynamicShortcuts(changed.map { it.second })) {
                pending = JSONObject(request.toString())
                return throttled(manager, items)
            }
            changed.forEach { (item, info) -> applied[item.id] = item.toString() + ":" + info.rank }
            if (pinnedChanges.isNotEmpty() && !manager.updateShortcuts(pinnedChanges.map { it.second })) {
                pending = JSONObject(request.toString())
                return throttled(manager, items)
            }
            pinnedChanges.forEach { (item, info) -> applied[item.id] = item.toString() + ":" + info.rank }
            pending = null
            return actual(manager, items)
        } catch (e: Exception) {
            pending = null
            return actual(manager, items).put("error", "Partial").put("message", e.javaClass.simpleName)
        }
    }

    /** Retries the most recent throttled publication on foreground, without polling. */
    fun resume(context: Context) {
        val request = pending ?: return
        try {
            if (context.getSystemService(UserManager::class.java)?.isUserUnlocked == true) publish(context, manager(context), request)
        } catch (_: Exception) {
            pending = null
        }
    }

    /** Handles one serialized feature request and returns its actual framework result. */
    fun request(context: Context, activity: Activity?, request: JSONObject): JSONObject {
        try {
            if (context.getSystemService(UserManager::class.java)?.isUserUnlocked != true) throw Problem("Locked")
            val manager = manager(context)
            return when (request.optString("op")) {
                "publish" -> {
                    pending = null
                    publish(context, manager, request)
                }
                "pinned" -> JSONObject().put("ids", JSONArray(manager.pinnedShortcuts.filter { it.id.startsWith(PREFIX) }.map { it.id.removePrefix(PREFIX) }))
                "update" -> {
                    pending = null
                    val target = launcher(context)
                    val value = item(context, target, request.getJSONObject("action"))
                    val old = (manager.dynamicShortcuts + manager.pinnedShortcuts).firstOrNull { it.id == value.id } ?: throw Problem("Missing")
                    if (old.isImmutable) throw Problem("Immutable")
                    val info = build(context, target, value, old.rank)
                    if (!manager.updateShortcuts(listOf(info))) throttled(manager, listOf(value))
                    else { applied[value.id] = value.toString() + ":" + info.rank; JSONObject() }
                }
                "disable", "enable", "report_used" -> {
                    val op = request.getString("op")
                    val key = id(request.optString("id"))
                    if (op != "report_used") pending = null
                    val found = (manager.dynamicShortcuts + manager.pinnedShortcuts + manager.manifestShortcuts).firstOrNull { it.id == key }
                        ?: throw Problem("Missing")
                    if (found.isImmutable) throw Problem("Immutable")
                    when (op) {
                        "disable" -> { manager.disableShortcuts(listOf(key)); applied.remove(key) }
                        "enable" -> manager.enableShortcuts(listOf(key))
                        else -> manager.reportShortcutUsed(key)
                    }
                    JSONObject()
                }
                "request_pin" -> {
                    val key = id(request.optString("id"))
                    val found = (manager.dynamicShortcuts + manager.pinnedShortcuts).firstOrNull { it.id == key } ?: throw Problem("Missing")
                    if (!manager.isRequestPinShortcutSupported) throw Problem("Unsupported")
                    HobelRequests.foreground(activity) {
                        if (manager.requestPinShortcut(found, null)) JSONObject() else failure("Refused")
                    }
                }
                else -> throw Problem("Invalid", "unknown operation")
            }
        } catch (e: Problem) {
            return failure(e.code, e.message)
        } catch (e: Exception) {
            return failure("Failed", e.javaClass.simpleName)
        }
    }
}
