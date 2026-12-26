package io.github.thebengine.relay

import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.Person
import androidx.core.app.ServiceCompat

/**
 * A call that goes on while Relay is not on the screen or the phone is locked.
 * Android gives the microphone and the camera only to an app that shows this.
 */
class CallService : Service() {
    /** Taken on a locked phone: the name, until the core has the call. */
    private var answered = "Voice"

    /** Android lets the call go on in the background. */
    private var shown = false

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        running = this
        intent?.getStringExtra(NAME)?.let { answered = it }
        show()
        // Over already, or an answered call that nobody could join.
        Handler(Looper.getMainLooper()).postDelayed({ if (Sound.call == null) stopSelf(startId) }, if (intent?.hasExtra(NAME) == true) 30_000 else 0)
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        if (running === this) running = null
        super.onDestroy()
    }

    /** Also after the microphone was allowed, or the camera or the screen turned on. */
    fun show() {
        val call = Sound.call
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val person = Person.Builder().setName(call?.name ?: answered).setImportant(true).build()
        val notification = NotificationCompat.Builder(this, RelayApplication.CALL)
            .setSmallIcon(R.drawable.notification)
            .setColor(getColor(R.color.accent))
            .setContentText("In a call")
            .setContentIntent(open)
            .setCategory(NotificationCompat.CATEGORY_CALL)
            .setStyle(NotificationCompat.CallStyle.forOngoingCall(person, CallButtons.intent(this, CallButtons.HANG_UP)))
            .setWhen(call?.since ?: System.currentTimeMillis())
            .setUsesChronometer(true)
            .setOngoing(true)
            // Else Android puts it together with "Relay is connected".
            .setGroup("call")
            .build()
        val listen = if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK else 0
        var all = listen
        if (Build.VERSION.SDK_INT >= 30) {
            if (Sound.mayRecord()) all = all or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
            if (Camera.on) all = all or ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA
        }
        if (Build.VERSION.SDK_INT >= 29 && Screen.on) all = all or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION
        for (type in setOf(all, listen)) {
            try {
                ServiceCompat.startForeground(this, NOTIFICATION, notification, type)
                shown = true
                return
            } catch (error: Exception) {
                // Android gives the microphone to a call only while Relay is seen.
                Log.w(Core.TAG, "Android did not let the call go on with $type", error)
                // What it has is more than what it would get now.
                if (shown) return
            }
        }
        stopSelf()
    }

    companion object {
        private const val NOTIFICATION = 3
        private const val NAME = "name"

        @Volatile
        var running: CallService? = null
            private set

        fun update(context: Context) {
            running?.let { return Handler(Looper.getMainLooper()).post { it.show() }.let {} }
            start(context, Intent(context, CallService::class.java))
        }

        /** While the person looks at the ringing call, before the core has joined. */
        fun answered(context: Context, name: String) =
            start(context, Intent(context, CallService::class.java).putExtra(NAME, name))

        private fun start(context: Context, intent: Intent) {
            try {
                context.startForegroundService(intent)
            } catch (error: Exception) {
                Log.e(Core.TAG, "Android did not let the call go on in the background", error)
            }
        }

        fun stop(context: Context) {
            // A service that has not come up yet ends itself; stopping it now
            // would be a fault to Android.
            if (running != null) context.stopService(Intent(context, CallService::class.java))
        }
    }
}

/** The buttons of the notifications of calls. */
class CallButtons : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            HANG_UP -> {
                val call = Sound.call
                Phone.window?.toPage("{\"kind\":\"hangup\"}")
                // Without a page, or one that does not answer.
                Handler(Looper.getMainLooper()).postDelayed({
                    if (call != null && Sound.call?.since == call.since) Core.happened("hangup", true)
                }, if (Phone.window == null) 0 else 4000)
            }
            DECLINE -> Ringing.decline()
        }
    }

    companion object {
        const val HANG_UP = "io.github.thebengine.relay.HANG_UP"
        const val DECLINE = "io.github.thebengine.relay.DECLINE"

        fun intent(context: Context, action: String): PendingIntent =
            PendingIntent.getBroadcast(context, 0, Intent(context, CallButtons::class.java).setAction(action), PendingIntent.FLAG_IMMUTABLE)
    }
}
