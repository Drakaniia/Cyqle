package dev.cyqle.app

import android.app.Activity
import android.content.Context
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec

@InvokeArg
class SetLockArgs {
    var enabled: Boolean = false
    var pin: String? = null
    var biometricEnabled: Boolean = false
    var timeoutSecs: Int = 60
}

@InvokeArg
class PinArgs {
    lateinit var pin: String
}

/**
 * The SQLCipher cache key and app-lock key gating (spec §3.10, §8.3, Epic 6.3).
 *
 * When app lock is off, the 32-byte cache key is wrapped by an unauthenticated Keystore key.
 * When app lock is on, the unauthenticated copy is deleted; the cache key is wrapped by a
 * PBKDF2-derived PIN key and (optionally) a biometric-gated Keystore key (`CryptoObject`).
 * The PIN never leaves the device.
 */
@TauriPlugin
class KeystorePlugin(private val activity: Activity) : Plugin(activity) {
    private val prefs = activity.getSharedPreferences("cyqle_keystore", Context.MODE_PRIVATE)

    @Volatile
    private var unlockedKey: ByteArray? = null

    /**
     * Resolves `{ key, fresh }`. Rejects with `"locked"` when app lock is enabled and the user
     * has not unlocked yet.
     */
    @Command
    fun cacheKey(invoke: Invoke) {
        try {
            if (isLockEnabled()) {
                val key = unlockedKey
                if (key == null) {
                    invoke.reject("locked")
                    return
                }
                invoke.resolve(JSObject().apply {
                    put("key", Base64.encodeToString(key, Base64.NO_WRAP))
                    put("fresh", false)
                })
                return
            }

            val wrapped = prefs.getString(PREF, null)
            val existing = wrapped?.let { runCatching { unwrap(it, wrapKey()) }.getOrNull() }
            val key = existing ?: ByteArray(32).also {
                SecureRandom().nextBytes(it)
                check(prefs.edit().putString(PREF, wrap(it, wrapKey())).commit()) {
                    "could not store key"
                }
            }
            unlockedKey = key.copyOf()
            invoke.resolve(JSObject().apply {
                put("key", Base64.encodeToString(key, Base64.NO_WRAP))
                put("fresh", existing == null)
            })
        } catch (e: Exception) {
            invoke.reject(e.message ?: "keystore failed")
        }
    }

    @Command
    fun lockStatus(invoke: Invoke) {
        val enabled = isLockEnabled()
        invoke.resolve(JSObject().apply {
            put("enabled", enabled)
            put("locked", enabled && unlockedKey == null)
            put("biometricEnabled", prefs.getBoolean(PREF_BIO_ENABLED, false))
            put("biometricAvailable", isBiometricAvailable())
            put("timeoutSecs", prefs.getInt(PREF_TIMEOUT, 60))
        })
    }

    @Command
    fun setLock(invoke: Invoke) {
        val args = invoke.parseArgs(SetLockArgs::class.java)
        try {
            val currentKey = ensureCurrentKey()
            if (!args.enabled) {
                val rewrapped = wrap(currentKey, wrapKey())
                check(
                    prefs.edit()
                        .putString(PREF, rewrapped)
                        .putBoolean(PREF_LOCK_ENABLED, false)
                        .putBoolean(PREF_BIO_ENABLED, false)
                        .remove(PREF_PIN_WRAPPED)
                        .remove(PREF_PIN_SALT)
                        .remove(PREF_BIO_WRAPPED)
                        .commit()
                ) { "could not save lock state" }
                invoke.resolve()
                return
            }

            val pin = args.pin?.trim() ?: ""
            if (pin.length !in 4..8 || !pin.all { it.isDigit() }) {
                invoke.reject("PIN must be 4 to 8 digits")
                return
            }
            val salt = ByteArray(16).also { SecureRandom().nextBytes(it) }
            val pinKey = derivePinKey(pin, salt)
            val pinWrapped = wrap(currentKey, pinKey)

            val wantBio = args.biometricEnabled && isBiometricAvailable()
            if (wantBio) {
                enrollBiometricWrap(currentKey, pinWrapped, salt, args.timeoutSecs, invoke)
            } else {
                check(
                    prefs.edit()
                        .remove(PREF)
                        .remove(PREF_BIO_WRAPPED)
                        .putString(PREF_PIN_WRAPPED, pinWrapped)
                        .putString(PREF_PIN_SALT, Base64.encodeToString(salt, Base64.NO_WRAP))
                        .putBoolean(PREF_LOCK_ENABLED, true)
                        .putBoolean(PREF_BIO_ENABLED, false)
                        .putInt(PREF_TIMEOUT, args.timeoutSecs.coerceAtLeast(0))
                        .commit()
                ) { "could not save lock state" }
                unlockedKey = currentKey.copyOf()
                invoke.resolve()
            }
        } catch (e: Exception) {
            invoke.reject(e.message ?: "lock setup failed")
        }
    }

    @Command
    fun unlockWithPin(invoke: Invoke) {
        val pin = invoke.parseArgs(PinArgs::class.java).pin.trim()
        try {
            val saltB64 = prefs.getString(PREF_PIN_SALT, null)
            val wrapped = prefs.getString(PREF_PIN_WRAPPED, null)
            if (saltB64 == null || wrapped == null) {
                invoke.reject("app lock is not configured")
                return
            }
            val salt = Base64.decode(saltB64, Base64.NO_WRAP)
            val pinKey = derivePinKey(pin, salt)
            val raw = runCatching { unwrap(wrapped, pinKey) }.getOrNull()
            if (raw == null) {
                invoke.reject("wrong_pin")
                return
            }
            unlockedKey = raw
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "unlock failed")
        }
    }

    @Command
    fun unlockWithBiometric(invoke: Invoke) {
        val wrapped = prefs.getString(PREF_BIO_WRAPPED, null)
        if (wrapped == null || !isBiometricAvailable()) {
            invoke.reject("biometric unlock is not available")
            return
        }
        val fragmentActivity = activity as? FragmentActivity
        if (fragmentActivity == null) {
            invoke.reject("biometric prompt requires FragmentActivity")
            return
        }
        try {
            val bytes = Base64.decode(wrapped, Base64.NO_WRAP)
            val cipher = Cipher.getInstance(TRANSFORM)
            cipher.init(Cipher.DECRYPT_MODE, bioWrapKey(), GCMParameterSpec(128, bytes, 0, 12))
            val executor = ContextCompat.getMainExecutor(activity)
            activity.runOnUiThread {
                val prompt = BiometricPrompt(
                    fragmentActivity,
                    executor,
                    object : BiometricPrompt.AuthenticationCallback() {
                        override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                            try {
                                val authedCipher = result.cryptoObject?.cipher
                                    ?: throw IllegalStateException("missing cipher")
                                unlockedKey = authedCipher.doFinal(bytes, 12, bytes.size - 12)
                                invoke.resolve()
                            } catch (e: Exception) {
                                invoke.reject(e.message ?: "biometric decrypt failed")
                            }
                        }

                        override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                            invoke.reject("cancelled")
                        }
                    }
                )
                val info = BiometricPrompt.PromptInfo.Builder()
                    .setTitle("Unlock")
                    .setNegativeButtonText("Use PIN")
                    .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG)
                    .build()
                prompt.authenticate(info, BiometricPrompt.CryptoObject(cipher))
            }
        } catch (e: Exception) {
            invoke.reject(e.message ?: "biometric unlock failed")
        }
    }

    @Command
    fun lockNow(invoke: Invoke) {
        unlockedKey?.fill(0)
        unlockedKey = null
        invoke.resolve()
    }

    private fun enrollBiometricWrap(
        currentKey: ByteArray,
        pinWrapped: String,
        salt: ByteArray,
        timeoutSecs: Int,
        invoke: Invoke
    ) {
        val fragmentActivity = activity as? FragmentActivity
        if (fragmentActivity == null) {
            invoke.reject("biometric prompt requires FragmentActivity")
            return
        }
        val cipher = Cipher.getInstance(TRANSFORM)
        cipher.init(Cipher.ENCRYPT_MODE, bioWrapKey())
        val executor = ContextCompat.getMainExecutor(activity)
        activity.runOnUiThread {
            val prompt = BiometricPrompt(
                fragmentActivity,
                executor,
                object : BiometricPrompt.AuthenticationCallback() {
                    override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                        try {
                            val authedCipher = result.cryptoObject?.cipher
                                ?: throw IllegalStateException("missing cipher")
                            val bioWrapped = Base64.encodeToString(
                                authedCipher.iv + authedCipher.doFinal(currentKey),
                                Base64.NO_WRAP
                            )
                            check(
                                prefs.edit()
                                    .remove(PREF)
                                    .putString(PREF_PIN_WRAPPED, pinWrapped)
                                    .putString(PREF_PIN_SALT, Base64.encodeToString(salt, Base64.NO_WRAP))
                                    .putString(PREF_BIO_WRAPPED, bioWrapped)
                                    .putBoolean(PREF_LOCK_ENABLED, true)
                                    .putBoolean(PREF_BIO_ENABLED, true)
                                    .putInt(PREF_TIMEOUT, timeoutSecs.coerceAtLeast(0))
                                    .commit()
                            ) { "could not save biometric lock state" }
                            unlockedKey = currentKey.copyOf()
                            invoke.resolve()
                        } catch (e: Exception) {
                            invoke.reject(e.message ?: "biometric wrap failed")
                        }
                    }

                    override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                        invoke.reject("cancelled")
                    }
                }
            )
            val info = BiometricPrompt.PromptInfo.Builder()
                .setTitle("Enable biometric unlock")
                .setNegativeButtonText("Cancel")
                .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG)
                .build()
            prompt.authenticate(info, BiometricPrompt.CryptoObject(cipher))
        }
    }

    private fun ensureCurrentKey(): ByteArray {
        unlockedKey?.let { return it.copyOf() }
        if (!isLockEnabled()) {
            val wrapped = prefs.getString(PREF, null)
            val existing = wrapped?.let { runCatching { unwrap(it, wrapKey()) }.getOrNull() }
            if (existing != null) {
                unlockedKey = existing.copyOf()
                return existing
            }
            return ByteArray(32).also {
                SecureRandom().nextBytes(it)
                unlockedKey = it.copyOf()
            }
        }
        throw IllegalStateException("locked")
    }

    private fun isLockEnabled(): Boolean = prefs.getBoolean(PREF_LOCK_ENABLED, false)

    private fun isBiometricAvailable(): Boolean =
        BiometricManager.from(activity)
            .canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG) ==
            BiometricManager.BIOMETRIC_SUCCESS

    private fun derivePinKey(pin: String, salt: ByteArray): SecretKey {
        val spec = PBEKeySpec(pin.toCharArray(), salt, 120_000, 256)
        val factory = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256")
        return SecretKeySpec(factory.generateSecret(spec).encoded, "AES")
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

    private fun bioWrapKey(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(BIO_ALIAS, null) as? SecretKey)?.let { return it }
        val builder = KeyGenParameterSpec.Builder(
            BIO_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setUserAuthenticationRequired(true)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            builder.setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG)
        } else {
            @Suppress("DEPRECATION")
            builder.setUserAuthenticationValidityDurationSeconds(-1)
        }
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
            .apply { init(builder.build()) }
            .generateKey()
    }

    /** Base64 of the 12-byte IV followed by the GCM ciphertext. */
    private fun wrap(key: ByteArray, secretKey: SecretKey): String {
        val cipher = Cipher.getInstance(TRANSFORM).apply { init(Cipher.ENCRYPT_MODE, secretKey) }
        return Base64.encodeToString(cipher.iv + cipher.doFinal(key), Base64.NO_WRAP)
    }

    private fun unwrap(stored: String, secretKey: SecretKey): ByteArray {
        val bytes = Base64.decode(stored, Base64.NO_WRAP)
        val cipher = Cipher.getInstance(TRANSFORM)
        cipher.init(Cipher.DECRYPT_MODE, secretKey, GCMParameterSpec(128, bytes, 0, 12))
        return cipher.doFinal(bytes, 12, bytes.size - 12)
    }

    private companion object {
        const val ALIAS = "cyqle-cache-wrap"
        const val BIO_ALIAS = "cyqle-cache-wrap-bio"
        const val PREF = "cache_key"
        const val PREF_LOCK_ENABLED = "lock_enabled"
        const val PREF_BIO_ENABLED = "bio_enabled"
        const val PREF_TIMEOUT = "lock_timeout_secs"
        const val PREF_PIN_WRAPPED = "cache_key_pin"
        const val PREF_PIN_SALT = "pin_salt"
        const val PREF_BIO_WRAPPED = "cache_key_bio"
        const val TRANSFORM = "AES/GCM/NoPadding"
    }
}
