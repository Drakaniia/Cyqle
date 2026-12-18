package dev.cyqle.app

import android.app.Activity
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
                invoke.reject("cancelled", "CANCELLED")
            } catch (e: Exception) {
                invoke.reject(e.message ?: "google sign-in failed")
            }
        }
    }
}
