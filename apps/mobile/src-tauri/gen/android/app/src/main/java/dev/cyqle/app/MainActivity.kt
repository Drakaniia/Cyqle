package dev.cyqle.app

import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.addCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

class MainActivity : TauriActivity() {
  private var appView: WebView? = null

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    setIntent(intent)
    if (intent.action == Intent.ACTION_VIEW && intent.data?.host == "invite") {
      appView?.evaluateJavascript("window.dispatchEvent(new Event('cyqle-invite'))", null)
    }
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)

    // Older WebViews report zero CSS safe-area insets even under system buttons.
    val content = findViewById<View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
      )
      view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      // Pass the remaining insets through so newer WebViews don't reserve the bars twice.
      insets.inset(bars.left, bars.top, bars.right, bars.bottom)
    }
    ViewCompat.requestApplyInsets(content)
    applySystemTheme(isDark = false)
  }

  private fun applySystemTheme(isDark: Boolean) {
    val bgColor = Color.parseColor(if (isDark) "#15131C" else "#FFFFFF")
    window.decorView.setBackgroundColor(bgColor)
    findViewById<View>(android.R.id.content)?.setBackgroundColor(bgColor)
    val controller = WindowInsetsControllerCompat(window, window.decorView)
    controller.isAppearanceLightStatusBars = !isDark
    controller.isAppearanceLightNavigationBars = !isDark
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    appView = webView
    webView.addJavascriptInterface(
      object {
        @JavascriptInterface
        fun setTheme(resolved: String, mode: String) {
          val isDark = resolved == "dark"
          runOnUiThread {
            if (!isFinishing && !isDestroyed) {
              applySystemTheme(isDark)
            }
          }
        }
      },
      "CyqleAppearance"
    )
    webView.settings.useWideViewPort = true
    webView.settings.loadWithOverviewMode = true
    webView.settings.setSupportZoom(false)
    webView.settings.builtInZoomControls = false
    webView.settings.displayZoomControls = false
    // Bind to this activity's WebView, including after Android recreates the activity.
    onBackPressedDispatcher.addCallback(this) {
      webView.evaluateJavascript(
        "window.dispatchEvent(new Event('cyqle-back', { cancelable: true }))"
      ) { unhandled ->
        // Only an explicit unhandled event may take the task to the background.
        if (unhandled == "true" && !isFinishing && !isDestroyed) {
          if (!moveTaskToBack(true)) finish()
        }
      }
    }
  }
}
