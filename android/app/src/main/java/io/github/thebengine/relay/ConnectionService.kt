package io.github.thebengine.relay

import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.util.Log
import androidx.core.app.ServiceCompat

/** Keeps the process, and with it the core's connections, while the window is away. */
class ConnectionService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val notification = Notification.Builder(this, RelayApplication.CONNECTION)
            .setSmallIcon(R.drawable.notification)
            .setContentTitle("Relay is connected")
            .setContentIntent(open)
            .setOngoing(true)
            .build()
        val type = if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_REMOTE_MESSAGING else 0
        try {
            ServiceCompat.startForeground(this, NOTIFICATION, notification, type)
        } catch (error: Exception) {
            Log.e(Core.TAG, "Android did not let Relay stay connected", error)
            stopSelf()
            return START_NOT_STICKY
        }
        // Android may have ended the process and started only this again.
        Core.start(this, null)
        return START_STICKY
    }

    companion object {
        private const val NOTIFICATION = 2

        fun start(context: Context) {
            context.startForegroundService(Intent(context, ConnectionService::class.java))
        }
    }
}
