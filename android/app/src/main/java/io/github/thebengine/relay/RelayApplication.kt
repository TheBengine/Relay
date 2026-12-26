package io.github.thebengine.relay

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager

class RelayApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        getSystemService(NotificationManager::class.java).createNotificationChannels(
            listOf(
                NotificationChannel(MESSAGES, "Messages", NotificationManager.IMPORTANCE_HIGH),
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
    }
}
