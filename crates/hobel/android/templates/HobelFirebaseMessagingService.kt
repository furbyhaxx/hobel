package dev.hobel

import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import org.json.JSONObject

/** Copy into the app's Firebase-enabled Gradle source set only. */
class HobelFirebaseMessagingService : FirebaseMessagingService() {
    override fun onNewToken(token: String) {
        HobelNotify.attachPush(this)
        HobelNotify.pushStatus(HobelNotify.PushState.FCM, token)
    }

    override fun onMessageReceived(message: RemoteMessage) {
        HobelNotify.attachPush(this)
        HobelNotify.pushMessage(message.messageId, JSONObject(message.data).toString().toByteArray())
    }
}
