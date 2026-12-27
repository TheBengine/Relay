package io.github.thebengine.relay

import android.app.AlarmManager
import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.SystemClock
import android.util.Log
import androidx.core.app.ServiceCompat

/** Keeps the process, and with it the core's connections, while the window is away. */
class ConnectionService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val type = if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_REMOTE_MESSAGING else 0
        try {
            ServiceCompat.startForeground(this, NOTIFICATION, notification(), type)
        } catch (error: Exception) {
            Log.e(Core.TAG, "Android did not let Relay stay connected", error)
            stopSelf()
            return START_NOT_STICKY
        }
        running = this
        // Android may have ended the process and started only this again.
        Core.start(this, null)
        lookLater(this)
        return if (SignedIn.saved(this)) START_STICKY else START_NOT_STICKY
    }

    override fun onDestroy() {
        if (running === this) running = null
        super.onDestroy()
    }

    private fun notification(): Notification {
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, RelayApplication.CONNECTION)
            // Or Android folds it together with the messages.
            .setGroup("connection")
            .setSmallIcon(R.drawable.notification)
            .setContentTitle(
                when {
                    inBrowser && !SignedIn.saved(this) -> "Relay is waiting for your sign-in"
                    away -> "Relay is waiting for a connection"
                    else -> "Relay is connected"
                },
            )
            .setContentIntent(open)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .build()
    }

    private fun showAgain() =
        getSystemService(android.app.NotificationManager::class.java).notify(NOTIFICATION, notification())

    /**
     * What Android wakes Relay for: the phone started, a new version was
     * installed, or it is time to look whether the connections still answer.
     */
    class Wake : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == Intent.ACTION_MY_PACKAGE_REPLACED) Installer.updated(context)
            if (!SignedIn.saved(context)) return
            if (running == null) return start(context)
            Awake.hold(context, 10)
            Core.happened("look", true)
            lookLater(context)
        }
    }

    companion object {
        private const val NOTIFICATION = 2

        // For the main thread only.
        private var running: ConnectionService? = null
        private var away = false
        private var inBrowser = false

        /**
         * The person signs in in the browser, which then asks the core on this
         * phone. Android would soon make a Relay out of sight stand still.
         */
        fun toBrowser(context: Context) {
            inBrowser = true
            if (running == null) start(context)
        }

        fun backFromBrowser(context: Context) {
            if (!inBrowser) return
            inBrowser = false
            if (!SignedIn.saved(context)) context.stopService(Intent(context, ConnectionService::class.java))
        }

        fun start(context: Context) {
            try {
                context.startForegroundService(Intent(context, ConnectionService::class.java))
            } catch (error: IllegalStateException) {
                Log.e(Core.TAG, "Android did not let Relay stay connected", error)
            }
        }

        /** The core's logins changed: how many there are, and how many do not answer. */
        fun logins(context: Context, all: Int, silent: Int) {
            SignedIn.save(context, all > 0)
            val changed = away != (all > 0 && silent == all)
            away = all > 0 && silent == all
            when {
                all == 0 && inBrowser -> {}
                all == 0 -> context.stopService(Intent(context, ConnectionService::class.java))
                running == null -> start(context)
                changed || inBrowser -> running?.showAgain()
            }
        }

        /**
         * A sleeping phone stops the core's clocks, so it would not see that a
         * connection ended. Android lets an app look this often, whenever it suits.
         */
        private fun lookLater(context: Context) {
            val again = PendingIntent.getBroadcast(
                context, 0, Intent(context, Wake::class.java), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            context.getSystemService(AlarmManager::class.java).setAndAllowWhileIdle(
                AlarmManager.ELAPSED_REALTIME_WAKEUP, SystemClock.elapsedRealtime() + AlarmManager.INTERVAL_FIFTEEN_MINUTES, again,
            )
        }
    }
}
