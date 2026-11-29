// Plays haptic feedback (Android) with View.performHapticFeedback on the current activity's
// window, so the user's system "touch feedback" setting is respected and no VIBRATE permission
// is needed. Constants added in later API levels fall back to older ones.

package net.mathru.whisker.haptics

import android.os.Build
import android.view.HapticFeedbackConstants
import rs.whisker.runtime.Module
import rs.whisker.runtime.ModuleDefinition
import rs.whisker.runtime.WhiskerModule

@WhiskerModule
class HapticsModule : Module() {
    override fun definition() = ModuleDefinition {
        Name("Haptics")

        // play({ kind }) -> true
        // kind: lightImpact | mediumImpact | heavyImpact | selection | success | warning | error
        Function("play") { args ->
            try {
                val kind = Bridge.args(args).optString("kind")
                val constant = constant(kind) ?: return@Function Bridge.err(IllegalArgumentException("unknown haptic kind: $kind"))
                Bridge.onMain {
                    appContext.currentActivity?.window?.decorView?.performHapticFeedback(constant)
                }
                Bridge.ok(true)
            } catch (error: Throwable) {
                Bridge.err(error)
            }
        }
    }

    private fun constant(kind: String): Int? = when (kind) {
        "lightImpact" -> HapticFeedbackConstants.CLOCK_TICK
        "mediumImpact" -> HapticFeedbackConstants.VIRTUAL_KEY
        "heavyImpact" -> HapticFeedbackConstants.LONG_PRESS
        "selection" ->
            if (Build.VERSION.SDK_INT >= 27) HapticFeedbackConstants.KEYBOARD_RELEASE else HapticFeedbackConstants.CLOCK_TICK
        "success" ->
            if (Build.VERSION.SDK_INT >= 30) HapticFeedbackConstants.CONFIRM else HapticFeedbackConstants.VIRTUAL_KEY
        "warning" -> HapticFeedbackConstants.LONG_PRESS
        "error" ->
            if (Build.VERSION.SDK_INT >= 30) HapticFeedbackConstants.REJECT else HapticFeedbackConstants.LONG_PRESS
        else -> null
    }
}
