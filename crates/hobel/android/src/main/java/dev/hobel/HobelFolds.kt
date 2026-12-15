package dev.hobel

import android.app.Activity
import android.graphics.Rect
import java.util.function.Consumer

/** Uses the device's optional Window Extensions v1 interface, not a bundled AndroidX runtime. */
internal class HobelFolds(private val activity: Activity, private val view: HobelView) {
    private var unregister: (() -> Unit)? = null

    fun start() {
        stop()
        val extensions = "androidx.window.extensions"
        val layout = "$extensions.layout"
        optional {
            val provider = Class.forName("$extensions.WindowExtensionsProvider")
            val window = provider.getMethod("getWindowExtensions").invoke(null)
            val component = Class.forName("$extensions.WindowExtensions")
                .getMethod("getWindowLayoutComponent").invoke(window) ?: return@optional
            val api = Class.forName("$layout.WindowLayoutComponent")
            val add = api.getMethod("addWindowLayoutInfoListener", Activity::class.java, Consumer::class.java)
            val remove = api.getMethod("removeWindowLayoutInfoListener", Consumer::class.java)
            val features = Class.forName("$layout.WindowLayoutInfo").getMethod("getDisplayFeatures")
            val fold = Class.forName("$layout.FoldingFeature")
            val bounds = fold.getMethod("getBounds")
            val type = fold.getMethod("getType")
            val state = fold.getMethod("getState")
            var active = true
            val listener = Consumer<Any> { info ->
                activity.runOnUiThread {
                    if (activity.isDestroyed || !active) return@runOnUiThread
                    optional {
                        val items = features.invoke(info) as List<*>
                        val packed = IntArray(items.size * 6)
                        var i = 0
                        for (item in items) {
                            if (!fold.isInstance(item)) continue
                            val rect = bounds.invoke(item) as Rect
                            packed[i++] = rect.left
                            packed[i++] = rect.top
                            packed[i++] = rect.right
                            packed[i++] = rect.bottom
                            packed[i++] = type.invoke(item) as Int
                            packed[i++] = state.invoke(item) as Int
                        }
                        view.onDisplayFeatures(if (i == packed.size) packed else packed.copyOf(i))
                    }
                }
            }
            unregister = {
                active = false
                remove.invoke(component, listener)
            }
            add.invoke(component, activity, listener)
        }
    }

    fun onConfigurationChanged() {
        if (unregister != null) start()
    }

    fun stop() {
        val detach = unregister ?: return
        unregister = null
        optional { detach() }
    }

    private inline fun optional(block: () -> Unit) {
        try {
            block()
        } catch (_: ReflectiveOperationException) {
            // The provider may be absent or supplied as an unsupported stub.
        } catch (_: LinkageError) {
            // Some devices ship incomplete extensions.
        } catch (_: SecurityException) {
            // The device does not expose the optional library to this app.
        }
    }
}
