package dev.cyqle.app

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.view.WindowManager
import android.webkit.WebView
import androidx.core.content.FileProvider
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

@InvokeArg
class SecureArgs {
    var enabled: Boolean = false
}

@InvokeArg
class IconArgs {
    /** `default` or `discreet`: the launcher alias to show. */
    lateinit var icon: String
}

@InvokeArg
class ShareFileArgs {
    lateinit var path: String
    var mimeType: String = "application/pdf"
    var title: String = "Share file"
}

@InvokeArg
class InstallApkArgs {
    lateinit var path: String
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

    @Command
    fun takePartnerInvite(invoke: Invoke) {
        activity.runOnUiThread {
            val intent = activity.intent
            val token = if (intent.action == Intent.ACTION_VIEW) {
                Regex("cyqle://invite/([A-Za-z0-9_-]{43})").matchEntire(intent.dataString.orEmpty())
                    ?.groupValues?.get(1)
            } else null
            if (token != null) intent.data = null
            invoke.resolve(JSObject().apply { put("token", token) })
        }
    }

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
            prefs.edit().putString(ICON, wanted).apply()
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "icon switch failed")
        }
    }

    @Command
    fun status(invoke: Invoke) {
        invoke.resolve(JSObject().apply {
            put("secureScreen", prefs.getBoolean(SECURE, false))
            put("icon", prefs.getString(ICON, "default") ?: "default")
        })
    }

    /** Opens the Android share sheet for a file inside the app cache dir (Epic 6.2, spec §3.9). */
    @Command
    fun shareFile(invoke: Invoke) {
        val args = invoke.parseArgs(ShareFileArgs::class.java)
        try {
            val file = File(args.path)
            val uri = FileProvider.getUriForFile(
                activity,
                "${activity.packageName}.fileprovider",
                file
            )
            val send = Intent(Intent.ACTION_SEND).apply {
                type = args.mimeType
                putExtra(Intent.EXTRA_STREAM, uri)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            val chooser = Intent.createChooser(send, args.title)
            activity.runOnUiThread {
                activity.startActivity(chooser)
                invoke.resolve()
            }
        } catch (e: Exception) {
            invoke.reject(e.message ?: "share failed")
        }
    }

    /** Launches the Android package installer for a verified APK inside the app cache dir. */
    @Command
    fun installApk(invoke: Invoke) {
        val args = invoke.parseArgs(InstallApkArgs::class.java)
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
                !activity.packageManager.canRequestPackageInstalls()
            ) {
                val settings = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES).apply {
                    data = Uri.parse("package:${activity.packageName}")
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                activity.runOnUiThread {
                    activity.startActivity(settings)
                    invoke.resolve(JSObject().apply {
                        put("started", false)
                        put("needsPermission", true)
                    })
                }
                return
            }
            val file = File(args.path)
            if (!file.exists()) {
                invoke.reject("APK file not found")
                return
            }
            val uri = FileProvider.getUriForFile(
                activity,
                "${activity.packageName}.fileprovider",
                file
            )
            val install = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "application/vnd.android.package-archive")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            activity.runOnUiThread {
                activity.startActivity(install)
                invoke.resolve(JSObject().apply {
                    put("started", true)
                    put("needsPermission", false)
                })
            }
        } catch (e: Exception) {
            invoke.reject(e.message ?: "install failed")
        }
    }

    private fun applySecure(enabled: Boolean) {
        val flag = WindowManager.LayoutParams.FLAG_SECURE
        if (enabled) activity.window.addFlags(flag) else activity.window.clearFlags(flag)
    }

    private companion object {
        const val SECURE = "secure"
        const val ICON = "icon"
        /** Suffixes of the `LauncherDefault` and `LauncherDiscreet` aliases in the manifest. */
        val ALIASES = listOf("default", "discreet")
    }
}
