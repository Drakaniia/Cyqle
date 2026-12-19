package dev.cyqle.app

import android.app.Activity
import android.util.Log
import androidx.credentials.CredentialManager
import androidx.credentials.CustomCredential
import androidx.credentials.GetCredentialRequest
import androidx.credentials.exceptions.GetCredentialCancellationException
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.google.android.libraries.identity.googleid.GetSignInWithGoogleOption
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

@InvokeArg
class IdTokenArgs {
    /** The server (web) OAuth client ID; the token's audience. */
    lateinit var serverClientId: String
}

/** Sign in with Google through Credential Manager. Resolves `{ idToken }`. */
@TauriPlugin
class GoogleSignInPlugin(private val activity: Activity) : Plugin(activity) {
    private companion object {
        const val TAG = "CyqleGoogleSignIn"
    }

    @Command
    fun idToken(invoke: Invoke) {
        val args = invoke.parseArgs(IdTokenArgs::class.java)
        val request = GetCredentialRequest.Builder()
            .addCredentialOption(GetSignInWithGoogleOption.Builder(args.serverClientId).build())
            .build()
        CoroutineScope(Dispatchers.Main).launch {
            try {
                val credential = CredentialManager.create(activity)
                    .getCredential(activity, request)
                    .credential
                if (credential is CustomCredential &&
                    credential.type == GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_CREDENTIAL
                ) {
                    val token = GoogleIdTokenCredential.createFrom(credential.data).idToken
                    invoke.resolve(JSObject().apply { put("idToken", token) })
                } else {
                    invoke.reject("unexpected credential type")
                }
            } catch (e: GetCredentialCancellationException) {
                val msg = e.message
                Log.w(TAG, "sign-in cancelled: $msg")
                // Play services also reports post-selection failures (e.g. "[16] Account reauth failed."
                // when this APK's SHA-1 has no Android OAuth client) as GetCredentialCancellationException.
                // shortcut: matches Play services' message text; switch if it exposes a typed error.
                val userCancelled = msg.isNullOrBlank() ||
                    msg.contains("by the user", ignoreCase = true) ||
                    msg.contains("user cancel", ignoreCase = true)
                if (userCancelled) {
                    invoke.reject("CYQLE_SIGN_IN_CANCELLED", "CANCELLED")
                } else {
                    invoke.reject(msg)
                }
            } catch (e: Exception) {
                Log.w(TAG, "sign-in failed", e)
                invoke.reject(e.message ?: "google sign-in failed")
            }
        }
    }
}
