package dev.cyqle.app

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.view.WindowManager
import android.webkit.WebView
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

@InvokeArg
class SecureArgs {
    var enabled: Boolean = false
}

@InvokeArg
class IconArgs {
    /** `default` or `discreet`: the launcher alias to show. */
    lateinit var icon: String
}

/**
 * Screen protection and the launcher icon (spec §3.10, §8.3, gate G2).
 *
 * `FLAG_SECURE` hides the app from screenshots and the app-switcher preview. The window flag is
 * lost when the activity is recreated, so the choice is stored here and applied again on load.
 *
 * The icon and name come from `activity-alias` entries in the manifest; exactly one is enabled.
 */
@TauriPlugin
class PrivacyPlugin(private val activity: Activity) : Plugin(activity) {
    private val prefs = activity.getSharedPreferences("cyqle_privacy", Context.MODE_PRIVATE)

    override fun load(webView: WebView) {
        super.load(webView)
        val enabled = prefs.getBoolean(SECURE, false)
        activity.runOnUiThread { applySecure(enabled) }
    }

    @Command
    fun setSecure(invoke: Invoke) {
        val enabled = invoke.parseArgs(SecureArgs::class.java).enabled
        prefs.edit().putBoolean(SECURE, enabled).apply()
        activity.runOnUiThread {
            applySecure(enabled)
            invoke.resolve()
        }
    }

    @Command
    fun setIcon(invoke: Invoke) {
        val wanted = invoke.parseArgs(IconArgs::class.java).icon
        if (wanted !in ALIASES) {
            invoke.reject("unknown icon: $wanted")
            return
        }
        try {
            val pm = activity.packageManager
            // Enable the new alias before disabling the old one so a launcher entry always exists.
            for (name in ALIASES.sortedBy { it != wanted }) {
                val state = if (name == wanted) {
                    PackageManager.COMPONENT_ENABLED_STATE_ENABLED
                } else {
                    PackageManager.COMPONENT_ENABLED_STATE_DISABLED
                }
                pm.setComponentEnabledSetting(
                    ComponentName(activity, "dev.cyqle.app.Launcher" + name.replaceFirstChar { it.uppercase() }),
                    state,
                    PackageManager.DONT_KILL_APP
                )
            }
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "icon switch failed")
        }
    }

    private fun applySecure(enabled: Boolean) {
        val flag = WindowManager.LayoutParams.FLAG_SECURE
        if (enabled) activity.window.addFlags(flag) else activity.window.clearFlags(flag)
    }

    private companion object {
        const val SECURE = "secure"
        /** Suffixes of the `LauncherDefault` and `LauncherDiscreet` aliases in the manifest. */
        val ALIASES = listOf("default", "discreet")
    }
}
