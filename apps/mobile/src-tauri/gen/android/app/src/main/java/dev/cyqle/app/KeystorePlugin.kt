package dev.cyqle.app

import android.app.Activity
import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The SQLCipher cache key (spec §8.3). A random 32-byte key, stored only wrapped by an AES key
 * that never leaves the Android Keystore.
 */
@TauriPlugin
class KeystorePlugin(private val activity: Activity) : Plugin(activity) {
    private val prefs = activity.getSharedPreferences("cyqle_keystore", Context.MODE_PRIVATE)

    /**
     * Resolves `{ key, fresh }`. `fresh` means a new key was made (first run, or the old one could
     * not be unwrapped), so any existing cache file is unreadable and must be deleted.
     */
    @Command
    fun cacheKey(invoke: Invoke) {
        try {
            val wrapped = prefs.getString(PREF, null)
            val existing = wrapped?.let { runCatching { unwrap(it) }.getOrNull() }
            val key = existing ?: ByteArray(32).also {
                SecureRandom().nextBytes(it)
                // commit, not apply: the key must be on disk before the cache is written with it.
                check(prefs.edit().putString(PREF, wrap(it)).commit()) { "could not store key" }
            }
            invoke.resolve(JSObject().apply {
                put("key", Base64.encodeToString(key, Base64.NO_WRAP))
                put("fresh", existing == null)
            })
        } catch (e: Exception) {
            invoke.reject(e.message ?: "keystore failed")
        }
    }

    private fun wrapKey(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val spec = KeyGenParameterSpec.Builder(
            ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
            .apply { init(spec) }
            .generateKey()
    }

    /** Base64 of the 12-byte IV followed by the GCM ciphertext. */
    private fun wrap(key: ByteArray): String {
        val cipher = Cipher.getInstance(TRANSFORM).apply { init(Cipher.ENCRYPT_MODE, wrapKey()) }
        return Base64.encodeToString(cipher.iv + cipher.doFinal(key), Base64.NO_WRAP)
    }

    private fun unwrap(stored: String): ByteArray {
        val bytes = Base64.decode(stored, Base64.NO_WRAP)
        val cipher = Cipher.getInstance(TRANSFORM)
        cipher.init(Cipher.DECRYPT_MODE, wrapKey(), GCMParameterSpec(128, bytes, 0, 12))
        return cipher.doFinal(bytes, 12, bytes.size - 12)
    }

    private companion object {
        const val ALIAS = "cyqle-cache-wrap"
        const val PREF = "cache_key"
        const val TRANSFORM = "AES/GCM/NoPadding"
    }
}
