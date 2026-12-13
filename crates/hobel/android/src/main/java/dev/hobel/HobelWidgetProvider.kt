package dev.hobel

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.content.Intent
import android.os.Bundle

/** Base for the stable, app-declared per-kind provider classes. */
open class HobelWidgetProvider : AppWidgetProvider() {
    override fun onReceive(context: Context, intent: Intent) {
        val pending = goAsync()
        val app = context.applicationContext
        if (!HobelRequests.enqueue("widgets") {
            try {
                if (intent.action == Intent.ACTION_LOCALE_CHANGED) {
                    HobelHomeWidgets.refresh(app, javaClass)
                } else {
                    super.onReceive(app, intent)
                }
            } finally { pending.finish() }
        }) pending.finish()
    }

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        HobelHomeWidgets.refresh(context, javaClass)
    }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) {
        HobelHomeWidgets.refresh(context, javaClass)
    }

    override fun onDeleted(context: Context, ids: IntArray) {
        HobelHomeWidgets.deleted(context, javaClass, ids)
    }

    override fun onRestored(context: Context, oldIds: IntArray, newIds: IntArray) {
        HobelHomeWidgets.restored(context, javaClass, oldIds, newIds)
    }
}
