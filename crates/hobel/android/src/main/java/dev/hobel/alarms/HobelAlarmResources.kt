package dev.hobel.alarms

import android.content.Context

internal object HobelAlarmResources {
    fun id(context: Context, type: String, name: String): Int {
        val id = context.resources.getIdentifier(name, type, context.packageName)
        check(id != 0) { "Missing alarm resource $type/$name" }
        return id
    }

    fun text(context: Context, name: String): String =
        context.getString(id(context, "string", name))

    fun text(context: Context, name: String, vararg args: Any): String =
        context.getString(id(context, "string", name), *args)
}
