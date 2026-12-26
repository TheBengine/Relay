package io.github.thebengine.relay

import android.app.Application
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager

class RelayApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        getSystemService(NotificationManager::class.java).createNotificationChannels(
            listOf(
                NotificationChannel(MESSAGES, "Messages", NotificationManager.IMPORTANCE_HIGH),
                // The phone rings itself (`Ringing.kt`), so the notification is silent.
                NotificationChannel(RINGING, "Incoming calls", NotificationManager.IMPORTANCE_HIGH).apply {
                    setSound(null, null)
                    enableVibration(false)
                    lockscreenVisibility = Notification.VISIBILITY_PUBLIC
                },
                // Not lower, or Android folds the button that hangs up out of sight.
                NotificationChannel(CALL, "Ongoing call", NotificationManager.IMPORTANCE_DEFAULT).apply {
                    setSound(null, null)
                    setShowBadge(false)
                },
                NotificationChannel(CONNECTION, "Connection", NotificationManager.IMPORTANCE_MIN).apply {
                    description = "Keeps Relay connected so that messages and calls reach this phone."
                    setShowBadge(false)
                },
            ),
        )
    }

    companion object {
        const val MESSAGES = "messages"
        const val CONNECTION = "connection"
        const val RINGING = "ringing"
        const val CALL = "call"
    }
}
