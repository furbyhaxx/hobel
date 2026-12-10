package dev.hobel

import android.Manifest
import android.annotation.TargetApi
import android.app.Activity
import android.app.KeyguardManager
import android.content.Context
import android.content.pm.PackageManager
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.hardware.fingerprint.FingerprintManager
import android.os.Build
import android.os.CancellationSignal

internal class HobelBiometrics {
    private class Prompt(val signal: CancellationSignal, val reply: (Int, String?) -> Unit)
    private var active: Prompt? = null

    @Suppress("DEPRECATION")
    @TargetApi(28)
    fun start(
        activity: Activity, title: String, subtitle: String, description: String,
        cancelLabel: String, allowCredential: Boolean, reply: (Int, String?) -> Unit,
    ) {
        if (Build.VERSION.SDK_INT < 28) { reply(UNSUPPORTED, null); return }
        if (active != null) { reply(FAILED, "An authentication prompt is already open"); return }
        val status = availability(activity, allowCredential)
        if (status != BiometricManager.BIOMETRIC_SUCCESS &&
            (Build.VERSION.SDK_INT >= 29 || status == BiometricManager.BIOMETRIC_ERROR_HW_UNAVAILABLE)
        ) {
            reply(status, null)
            return
        }

        val prompt = Prompt(CancellationSignal(), reply)
        val executor = activity.mainExecutor
        val credential = allowCredential && Build.VERSION.SDK_INT >= 29
        try {
            val builder = BiometricPrompt.Builder(activity).setTitle(title)
            if (subtitle.isNotEmpty()) builder.setSubtitle(subtitle)
            if (description.isNotEmpty()) builder.setDescription(description)
            if (Build.VERSION.SDK_INT >= 30) builder.setAllowedAuthenticators(authenticators(credential))
            else if (credential) builder.setDeviceCredentialAllowed(true)
            if (!credential) {
                builder.setNegativeButton(cancelLabel, executor) { _, _ ->
                    complete(prompt, BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED, null)
                }
            }
            active = prompt
            builder.build().authenticate(prompt.signal, executor, object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    complete(prompt, BiometricManager.BIOMETRIC_SUCCESS, null)
                }

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                    complete(prompt, errorCode, errString.toString())
                }
            })
        } catch (e: RuntimeException) {
            if (active === prompt) active = null
            reply(if (e is SecurityException) BiometricManager.BIOMETRIC_ERROR_HW_UNAVAILABLE else FAILED, e.message)
        }
    }

    private fun complete(prompt: Prompt, status: Int, message: String?) {
        if (active !== prompt) return
        active = null
        prompt.reply(status, message)
    }

    fun cancel() {
        val prompt = active ?: return
        active = null
        prompt.signal.cancel()
        prompt.reply(BiometricPrompt.BIOMETRIC_ERROR_CANCELED, null)
    }

    companion object {
        const val UNSUPPORTED = -1
        private const val FAILED = -2

        @TargetApi(30)
        private fun authenticators(credential: Boolean): Int =
            BiometricManager.Authenticators.BIOMETRIC_STRONG or
                (if (credential) BiometricManager.Authenticators.DEVICE_CREDENTIAL else 0)

        @Suppress("DEPRECATION")
        fun availability(context: Context, credential: Boolean): Int {
            if (Build.VERSION.SDK_INT < 28) return UNSUPPORTED
            if (context.checkSelfPermission(Manifest.permission.USE_BIOMETRIC) != PackageManager.PERMISSION_GRANTED &&
                context.checkSelfPermission(Manifest.permission.USE_FINGERPRINT) != PackageManager.PERMISSION_GRANTED
            ) return BiometricManager.BIOMETRIC_ERROR_HW_UNAVAILABLE

            return try {
                when {
                    Build.VERSION.SDK_INT >= 30 -> context.getSystemService(BiometricManager::class.java)
                        ?.canAuthenticate(authenticators(credential)) ?: BiometricManager.BIOMETRIC_ERROR_HW_UNAVAILABLE
                    Build.VERSION.SDK_INT == 29 -> {
                        val secure = credential && context.getSystemService(KeyguardManager::class.java)?.isDeviceSecure == true
                        if (secure) BiometricManager.BIOMETRIC_SUCCESS
                        else context.getSystemService(BiometricManager::class.java)?.canAuthenticate()
                            ?: BiometricManager.BIOMETRIC_ERROR_HW_UNAVAILABLE
                    }
                    else -> {
                        val manager = context.getSystemService(FingerprintManager::class.java)
                        when {
                            manager?.isHardwareDetected != true -> BiometricManager.BIOMETRIC_ERROR_NO_HARDWARE
                            !manager.hasEnrolledFingerprints() -> BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED
                            else -> BiometricManager.BIOMETRIC_SUCCESS
                        }
                    }
                }
            } catch (_: SecurityException) {
                BiometricManager.BIOMETRIC_ERROR_HW_UNAVAILABLE
            }
        }
    }
}
