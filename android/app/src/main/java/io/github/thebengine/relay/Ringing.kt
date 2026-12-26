package io.github.thebengine.relay

import android.annotation.SuppressLint
import android.app.KeyguardManager
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.Ringtone
import android.media.RingtoneManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.VibrationEffect
import android.os.Vibrator
import android.util.Log
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.core.app.NotificationCompat
import androidx.core.app.Person
import org.json.JSONArray
import org.json.JSONObject

/** Somebody calls: the phone rings with its own ringtone and shows who it is. */
@SuppressLint("StaticFieldLeak") // Holds the application, not a window.
object Ringing {
    private lateinit var app: Context
    private val main = Handler(Looper.getMainLooper())

    // Only for the main thread, like the rest.
    var call: JSONObject? = null
        private set
    private var bell: Ringtone? = null
    private var watching: (() -> Unit)? = null
    private val over = Runnable { show(null) }

    /** The person took the call; the page joins it as soon as it can. */
    var answering = false
        private set

    fun attach(application: Context) {
        app = application
    }

    /** Everybody who calls now, on all servers. */
    fun update(calls: JSONArray) {
        main.post { show(calls.optJSONObject(0)) }
    }

    private fun show(next: JSONObject?) {
        if (next?.getString("id") == call?.optString("id")) return
        quiet()
        main.removeCallbacks(over)
        call = next
        watching?.invoke()
        look()
        if (next == null) return
        answering = false
        main.postDelayed(over, next.getLong("seconds") * 1000)
        if (!next.getBoolean("quiet") && Sound.call == null) ring()
    }

    private fun ring() {
        val attributes = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_NOTIFICATION_RINGTONE)
            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
            .build()
        val mode = app.getSystemService(AudioManager::class.java).ringerMode
        try {
            if (mode == AudioManager.RINGER_MODE_NORMAL) {
                bell = RingtoneManager.getRingtone(app, RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE))?.apply {
                    audioAttributes = attributes
                    if (Build.VERSION.SDK_INT >= 28) isLooping = true
                    play()
                }
            }
            if (mode != AudioManager.RINGER_MODE_SILENT) {
                app.getSystemService(Vibrator::class.java)
                    .vibrate(VibrationEffect.createWaveform(longArrayOf(0, 800, 1200), 0), attributes)
            }
        } catch (error: Exception) {
            Log.w(Core.TAG, "the phone did not ring", error)
        }
    }

    private fun quiet() {
        bell?.stop()
        bell = null
        app.getSystemService(Vibrator::class.java).cancel()
    }

    /** The notification is for when Relay is not on the screen; there the page shows the call. */
    fun look() {
        val manager = app.getSystemService(NotificationManager::class.java)
        val call = call
        if (call == null || Phone.seen()) return manager.cancel(NOTIFICATION)
        val person = Person.Builder().setName(call.getString("name")).setImportant(true).build()
        fun screen(action: String?, code: Int) = PendingIntent.getActivity(
            app, code,
            Intent(app, CallActivity::class.java).setAction(action).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_IMMUTABLE,
        )
        val open = screen(null, 0)
        manager.notify(
            NOTIFICATION,
            NotificationCompat.Builder(app, RelayApplication.RINGING)
                .setSmallIcon(R.drawable.notification)
                .setColor(app.getColor(R.color.accent))
                .setContentText("is calling you in Relay")
                .setCategory(NotificationCompat.CATEGORY_CALL)
                .setPriority(NotificationCompat.PRIORITY_MAX)
                .setStyle(
                    NotificationCompat.CallStyle.forIncomingCall(
                        person, CallButtons.intent(app, CallButtons.DECLINE), screen(CallActivity.ANSWER, 1),
                    ),
                )
                .setContentIntent(open)
                .setFullScreenIntent(open, true)
                .setOngoing(true)
                .setTimeoutAfter(call.getLong("seconds") * 1000)
                .build(),
        )
    }

    fun decline() {
        val declined = call ?: return
        Core.happened("decline", JSONObject().put("server", declined.getString("server")).put("peer", declined.getString("peer")))
        // Quiet at once; the core tells the caller.
        show(null)
    }

    /** From a window of Relay that is on the screen, or Android keeps the microphone. */
    fun answer() {
        val taken = call ?: return
        CallService.answered(app, taken.getString("name"))
        show(null)
        answering = true
        Phone.window?.answer()
    }

    /** The page has the message. */
    fun handedOver() {
        answering = false
    }

    fun watch(changed: (() -> Unit)?) {
        watching = changed
    }

    private const val NOTIFICATION = 4
}

/** Who is calling, over a locked screen. Nothing else of Relay is shown there. */
class CallActivity : ComponentActivity() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        if (Build.VERSION.SDK_INT >= 27) {
            setShowWhenLocked(true)
            setTurnScreenOn(true)
        } else {
            @Suppress("DEPRECATION")
            window.addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED or WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON)
        }
        val call = Ringing.call ?: return finish()
        val space = (24 * resources.displayMetrics.density).toInt()
        fun words(text: String, size: Float) = TextView(this).apply {
            this.text = text
            textSize = size
            gravity = Gravity.CENTER
            setTextColor(getColor(android.R.color.white))
        }
        fun button(text: String, color: Int, act: () -> Unit) = Button(this).apply {
            this.text = text
            isAllCaps = false
            textSize = 17f
            setTextColor(getColor(android.R.color.white))
            backgroundTintList = getColorStateList(color)
            setOnClickListener { act() }
        }
        setContentView(
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                setPadding(space, space, space, space)
                setBackgroundColor(getColor(R.color.background))
                addView(words(call.getString("name"), 30f))
                addView(words("is calling you in Relay", 17f).apply { setPadding(0, space / 3, 0, space * 4) })
                addView(
                    LinearLayout(context).apply {
                        val half = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { setMargins(space / 3, 0, space / 3, 0) }
                        addView(button("Decline", R.color.decline) { Ringing.decline() }, half)
                        addView(button("Answer", R.color.answer, ::answer), LinearLayout.LayoutParams(half))
                    },
                    LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT),
                )
            },
        )
        Ringing.watch { if (Ringing.call == null && !Ringing.answering && !taking) finish() }
    }

    private var taking = false

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
    }

    override fun onResume() {
        super.onResume()
        if (intent.action == ANSWER) answer() else if (Ringing.call == null && !taking) finish()
    }

    private fun answer() {
        if (taking) return
        taking = true
        Ringing.answer()
        val locked = getSystemService(KeyguardManager::class.java).isKeyguardLocked
        // Relay's window is there and joins behind the lock. Without one it has
        // to be opened, which the person unlocks the phone for.
        if (!locked || Phone.window == null) startActivity(Intent(this, MainActivity::class.java))
        // Android looks whether Relay is seen when it gives the microphone.
        window.decorView.postDelayed(::finish, 1500)
    }

    override fun onDestroy() {
        Ringing.watch(null)
        super.onDestroy()
    }

    companion object {
        const val ANSWER = "answer"
    }
}
