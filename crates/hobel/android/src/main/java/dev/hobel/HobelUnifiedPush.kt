package dev.hobel

import android.app.BroadcastOptions
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.net.Uri
import android.os.BadParcelableException
import android.os.Binder
import android.os.Build
import dev.hobel.HobelNotify.PushState
import java.util.UUID
import java.util.concurrent.Executors

/** Opt in by declaring this receiver and HobelPushBinding in the app manifest. */
class HobelUnifiedPush : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val pending = goAsync()
        worker.execute {
            try {
                receive(context.applicationContext, intent)
            } catch (_: BadParcelableException) {
                // Untrusted broadcast extras.
            } finally {
                pending.finish()
            }
        }
    }

    companion object {
        private const val CONNECTOR = "org.unifiedpush.android.connector."
        private const val DISTRIBUTOR = "org.unifiedpush.android.distributor."
        private val worker = Executors.newSingleThreadExecutor()

        private fun storage(context: Context) =
            context.getSharedPreferences("dev.hobel.unifiedpush", Context.MODE_PRIVATE)

        private fun send(context: Context, intent: Intent) {
            if (Build.VERSION.SDK_INT >= 34) {
                val options = BroadcastOptions.makeBasic().setShareIdentityEnabled(true)
                context.sendBroadcast(intent, null, options.toBundle())
            } else {
                val identity = PendingIntent.getBroadcast(
                    context, 0, Intent().setPackage("org.unifiedpush.dummy_app"), PendingIntent.FLAG_IMMUTABLE
                )
                context.sendBroadcast(intent.putExtra("pi", identity))
            }
        }

        internal fun request(context: Context, distributor: String?, vapid: String?) {
            worker.execute {
                val prefs = storage(context)
                val previous = prefs.getString("distributor", null)
                val token = prefs.getString("token", null)
                try {
                    if (distributor != null) {
                        val incoming = Intent(CONNECTOR + "NEW_ENDPOINT").setPackage(context.packageName)
                        @Suppress("DEPRECATION")
                        if (context.packageManager.queryBroadcastReceivers(incoming, 0).none {
                                it.activityInfo.exported && it.activityInfo.name == HobelUnifiedPush::class.java.name
                            }) {
                            HobelNotify.pushStatus(PushState.FAILED, "UnifiedPush receiver not enabled")
                            return@execute
                        }
                    }
                    if (previous != null && previous != distributor && token != null) {
                        clear(prefs)
                        HobelNotify.pushStatus(PushState.UNREGISTERED)
                        send(context, Intent(DISTRIBUTOR + "UNREGISTER").setPackage(previous).putExtra("token", token))
                    }
                    if (distributor == null) {
                        if (previous == null) HobelNotify.pushStatus(PushState.UNREGISTERED)
                        return@execute
                    }
                    val register = Intent(DISTRIBUTOR + "REGISTER").setPackage(distributor)
                    @Suppress("DEPRECATION")
                    if (context.packageManager.queryBroadcastReceivers(register, 0).none { it.activityInfo.exported }) {
                        HobelNotify.pushStatus(PushState.FAILED, "UnifiedPush distributor unavailable")
                        return@execute
                    }
                    val connection = if (previous == distributor && token != null) token else UUID.randomUUID().toString()
                    if (!prefs.edit().putString("distributor", distributor).putString("token", connection).commit()) {
                        HobelNotify.pushStatus(PushState.FAILED, "Could not save UnifiedPush connection")
                        return@execute
                    }
                    if (vapid != null) register.putExtra("vapid", vapid)
                    HobelNotify.pushStatus(PushState.REGISTERING)
                    send(context, register.putExtra("token", connection))
                } catch (_: SecurityException) {
                    HobelNotify.pushStatus(PushState.FAILED, "UnifiedPush broadcast denied")
                }
            }
        }

        private fun clear(prefs: SharedPreferences) {
            prefs.edit().clear().apply()
        }

        private fun receive(context: Context, intent: Intent) {
            val prefs = storage(context)
            val token = prefs.getString("token", null) ?: return
            if (intent.getStringExtra("token") != token) return
            val distributor = prefs.getString("distributor", null) ?: return
            val id = intent.getStringExtra("id")
            if (intent.hasExtra("id") && (id == null || id.toByteArray().size > 100)) return
            HobelNotify.attachPush(context)
            when (intent.action) {
                CONNECTOR + "NEW_ENDPOINT" -> {
                    val endpoint = intent.getStringExtra("endpoint") ?: return
                    val uri = Uri.parse(endpoint)
                    if (endpoint.toByteArray().size > 1000 || uri.scheme != "https" || uri.host.isNullOrBlank()) return
                    prefs.edit().putBoolean("registered", true).apply()
                    HobelNotify.pushStatus(PushState.UNIFIED_PUSH, endpoint)
                }
                CONNECTOR + "REGISTRATION_FAILED" -> {
                    if (prefs.getBoolean("registered", false)) return
                    clear(prefs)
                    HobelNotify.pushStatus(PushState.FAILED, intent.getStringExtra("reason") ?: "Registration failed")
                }
                CONNECTOR + "TEMP_UNAVAILABLE" -> HobelNotify.pushStatus(PushState.FAILED, "TEMP_UNAVAILABLE")
                CONNECTOR + "UNREGISTERED" -> {
                    clear(prefs)
                    HobelNotify.pushStatus(PushState.UNREGISTERED)
                }
                CONNECTOR + "MESSAGE" -> {
                    val bytes = intent.getByteArrayExtra("bytesMessage") ?: return
                    if (bytes.size !in 1..4096) return
                    HobelNotify.pushMessage(id, bytes)
                }
                else -> return
            }
            if (id != null) {
                val ack = Intent(DISTRIBUTOR + "MESSAGE_ACK").setPackage(distributor)
                    .putExtra("token", token).putExtra("id", id)
                try {
                    context.sendBroadcast(ack)
                } catch (_: SecurityException) {
                    android.util.Log.w("HobelUnifiedPush", "Distributor denied acknowledgement")
                }
            }
        }
    }
}

/** Allows a distributor to temporarily raise process importance during delivery. */
class HobelPushBinding : Service() {
    override fun onBind(intent: Intent) = Binder()
}
