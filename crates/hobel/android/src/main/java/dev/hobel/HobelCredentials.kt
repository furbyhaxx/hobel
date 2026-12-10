package dev.hobel

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Android Keystore (AES-256-GCM) credential store backed by app-private [android.content.SharedPreferences].
 *
 * Keeps `dev.hobel` free of AndroidX (`androidx.security:security-crypto`) so Gradle-less builds
 * work without external AARs. Each service entry stores a base64-encoded `ivLen(1) || iv || ciphertext`
 * blob where the plaintext is the Rust-framed `account || secret` payload.
 */
object HobelCredentials {
    private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
    private const val KEY_ALIAS = "dev.hobel.credentials.v1"
    private const val PREFS_NAME = "dev.hobel.credentials"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val GCM_TAG_BITS = 128

    private val lock = Any()
    @Volatile private var appContext: Context? = null

    /** Call with any Context before Rust accesses `Credentials::system()`. */
    fun attach(context: Context) {
        appContext = context.applicationContext
    }

    /** Encrypts and stores [payload] under [service]. Returns `null` on success or an error message. */
    @JvmStatic
    fun write(service: String, payload: ByteArray): String? {
        val ctx = appContext ?: return "Android credentials not initialized"
        return synchronized(lock) {
            try {
                val cipher = Cipher.getInstance(TRANSFORMATION)
                val key = getOrCreateKey()
                cipher.init(Cipher.ENCRYPT_MODE, key)
                val iv = cipher.iv
                if (iv == null || iv.isEmpty() || iv.size > 255) {
                    return@synchronized "unexpected AES-GCM IV length"
                }
                val ciphertext = cipher.doFinal(payload)
                val packed = ByteArray(1 + iv.size + ciphertext.size)
                packed[0] = iv.size.toByte()
                System.arraycopy(iv, 0, packed, 1, iv.size)
                System.arraycopy(ciphertext, 0, packed, 1 + iv.size, ciphertext.size)
                val encoded = Base64.encodeToString(packed, Base64.NO_WRAP)
                val ok = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                    .edit()
                    .putString(service, encoded)
                    .commit()
                if (ok) null else "failed to commit Android credentials"
            } catch (e: KeyPermanentlyInvalidatedException) {
                resetKeyAndPrefs(ctx)
                e.message ?: "Android Keystore key invalidated"
            } catch (e: GeneralSecurityException) {
                e.message ?: e.javaClass.simpleName
            } catch (e: RuntimeException) {
                e.message ?: e.javaClass.simpleName
            }
        }
    }

    /**
     * Reads and decrypts the entry for [service].
     *
     * Returns `null` when absent (or if an unreadable/invalidated entry was cleared), or a
     * 2-element `Array<Any?>`: `[payloadBytes, errorString]` where exactly one element is non-null.
     */
    @JvmStatic
    fun read(service: String): Array<Any?>? {
        val ctx = appContext ?: return arrayOf(null, "Android credentials not initialized")
        return synchronized(lock) {
            try {
                val prefs = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                val encoded = prefs.getString(service, null) ?: return@synchronized null
                val packed = try {
                    Base64.decode(encoded, Base64.NO_WRAP)
                } catch (_: IllegalArgumentException) {
                    prefs.edit().remove(service).apply()
                    return@synchronized null
                }
                if (packed.size < 2) {
                    prefs.edit().remove(service).apply()
                    return@synchronized null
                }
                val ivLen = packed[0].toInt() and 0xFF
                if (ivLen == 0 || packed.size <= 1 + ivLen) {
                    prefs.edit().remove(service).apply()
                    return@synchronized null
                }
                val key = loadKey() ?: run {
                    // Key disappeared (for example after backup restore without Keystore keys).
                    prefs.edit().remove(service).apply()
                    return@synchronized null
                }
                val cipher = Cipher.getInstance(TRANSFORMATION)
                val spec = GCMParameterSpec(GCM_TAG_BITS, packed, 1, ivLen)
                cipher.init(Cipher.DECRYPT_MODE, key, spec)
                val plaintext = cipher.doFinal(packed, 1 + ivLen, packed.size - 1 - ivLen)
                arrayOf(plaintext, null)
            } catch (_: KeyPermanentlyInvalidatedException) {
                resetKeyAndPrefs(ctx)
                null
            } catch (_: javax.crypto.AEADBadTagException) {
                // Corrupt entry or key mismatch: drop the unreadable entry so callers see None.
                ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                    .edit()
                    .remove(service)
                    .apply()
                null
            } catch (e: GeneralSecurityException) {
                arrayOf(null, e.message ?: e.javaClass.simpleName)
            } catch (e: RuntimeException) {
                arrayOf(null, e.message ?: e.javaClass.simpleName)
            }
        }
    }

    /** Deletes the entry for [service]. Returns `null` on success or an error message. */
    @JvmStatic
    fun delete(service: String): String? {
        val ctx = appContext ?: return "Android credentials not initialized"
        return synchronized(lock) {
            try {
                val ok = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                    .edit()
                    .remove(service)
                    .commit()
                if (ok) null else "failed to commit Android credentials delete"
            } catch (e: RuntimeException) {
                e.message ?: e.javaClass.simpleName
            }
        }
    }

    private fun loadKey(): SecretKey? {
        val ks = KeyStore.getInstance(KEYSTORE_PROVIDER)
        ks.load(null)
        return ks.getKey(KEY_ALIAS, null) as? SecretKey
    }

    private fun getOrCreateKey(): SecretKey {
        loadKey()?.let { return it }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        gen.init(spec)
        return gen.generateKey()
    }

    private fun resetKeyAndPrefs(ctx: Context) {
        try {
            val ks = KeyStore.getInstance(KEYSTORE_PROVIDER)
            ks.load(null)
            if (ks.containsAlias(KEY_ALIAS)) {
                ks.deleteEntry(KEY_ALIAS)
            }
        } catch (_: Throwable) {
            // Best-effort cleanup of invalidated alias.
        }
        try {
            ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).edit().clear().apply()
        } catch (_: Throwable) {
            // Best-effort cleanup of unreadable ciphertexts.
        }
    }
}
