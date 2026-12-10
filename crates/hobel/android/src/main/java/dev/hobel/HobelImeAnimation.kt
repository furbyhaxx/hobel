package dev.hobel

import android.annotation.TargetApi
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsAnimation

@TargetApi(30)
internal class HobelImeAnimation private constructor(
    private val view: View,
    private val dispatch: (WindowInsets) -> WindowInsets,
) : WindowInsetsAnimation.Callback(DISPATCH_MODE_STOP) {
    private var ime: WindowInsetsAnimation? = null

    override fun onPrepare(animation: WindowInsetsAnimation) {
        if (animation.typeMask and WindowInsets.Type.ime() != 0) ime = animation
    }

    override fun onProgress(
        insets: WindowInsets,
        runningAnimations: MutableList<WindowInsetsAnimation>,
    ): WindowInsets {
        val active = ime
        if (active != null && active in runningAnimations) dispatch(insets)
        return insets
    }

    override fun onEnd(animation: WindowInsetsAnimation) {
        if (ime !== animation) return
        ime = null
        view.rootWindowInsets?.let(dispatch)
    }

    companion object {
        fun install(view: View, dispatch: (WindowInsets) -> WindowInsets) {
            val animation = HobelImeAnimation(view, dispatch)
            view.setWindowInsetsAnimationCallback(animation)
            view.setOnApplyWindowInsetsListener { _, insets ->
                // Android applies the endpoint between onPrepare and the first progress sample.
                if (animation.ime == null) dispatch(insets) else WindowInsets.CONSUMED
            }
        }
    }
}
