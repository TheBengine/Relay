package io.github.thebengine.relay

import android.Manifest
import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.lifecycle.Lifecycle
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener

/**
 * What the core asks of the phone. Questions come from the core's own threads;
 * one that needs the person waits there, never on the window's thread.
 */
@SuppressLint("StaticFieldLeak") // Holds the application, not a window.
object Phone {
    private lateinit var app: Context
    private val main = Handler(Looper.getMainLooper())

    /** The window, while there is one. Only for the main thread. */
    @Volatile
    var window: MainActivity? = null

    fun attach(application: Context) {
        app = application
        Sound.attach(application)
        Ringing.attach(application)
        Camera.attach(application)
    }

    fun asked(what: String, with: String): String? = try {
        val value = JSONTokener(with).nextValue()
        when (what) {
            // The message is JSON already; the page reads it as it is.
            "page" -> window { it.toPage(with) }
            "ready" -> window { it.load() }
            "reload" -> window { it.load() }
            "trouble" -> window { it.trouble(value as? String) }
            "show" -> done { bringToFront() }
            "close" -> window { it.finishAndRemoveTask() }
            "ended" -> done { main.post { ended() } }
            "open" -> done { open(value as String) }
            "badge" -> done {}
            "notify" -> notify(value as JSONObject)
            "clipboard.read" -> readClipboard()
            "clipboard.write" -> done { writeClipboard(value as String) }
            "file.pick" -> Files.pick(value as JSONObject)?.let(JSONObject::quote)
            "file.save" -> Files.save(app, (value as JSONObject).getString("name")).let(JSONObject::quote)
            "call" -> done { Sound.during(value as? JSONObject) }
            "microphone" -> Sound.microphone()
            "routes" -> Sound.routes()
            "route" -> done { Sound.choose(value as? String) }
            "ringing" -> done { Ringing.update(value as JSONArray) }
            "camera.list" -> Camera.list()
            "camera.open" -> Camera.open(value as JSONObject)
            "camera.close" -> done { Camera.close() }
            else -> null
        }
    } catch (error: Exception) {
        Log.e(Core.TAG, "the phone could not do $what", error)
        null
    }

    /** Asks the person for a permission. Without a window the answer is no. */
    fun ask(permission: String, answered: (Boolean) -> Unit) {
        main.post { window?.ask(permission, answered) ?: answered(false) }
    }

    /** Relay's window is on the screen. */
    fun seen() = window?.lifecycle?.currentState?.isAtLeast(Lifecycle.State.STARTED) == true

    private inline fun done(work: () -> Unit): String {
        work()
        return "true"
    }

    /** Without a window there is nobody to tell; the next one starts afresh. */
    private fun window(work: (MainActivity) -> Unit): String = done { main.post { window?.let(work) } }

    private fun ended() {
        Sound.during(null)
        app.stopService(Intent(app, ConnectionService::class.java))
        window?.finishAndRemoveTask()
        // The core starts once in the life of a process.
        android.os.Process.killProcess(android.os.Process.myPid())
    }

    private fun entry() = Intent(app, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    private fun bringToFront() = app.startActivity(entry())

    private fun open(address: String) {
        val uri = Uri.parse(address)
        // Never one of the phone's own functions on a page's word.
        require(uri.scheme in setOf("http", "https", "mailto"))
        app.startActivity(Intent(Intent.ACTION_VIEW, uri).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    // Android gives the text only to the app on the screen.
    private fun readClipboard(): String? {
        val clip = app.getSystemService(ClipboardManager::class.java).primaryClip ?: return null
        if (clip.itemCount == 0) return null
        return clip.getItemAt(0).coerceToText(app)?.let { JSONObject.quote(it.toString()) }
    }

    private fun writeClipboard(text: String) =
        app.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Relay", text))

    private fun notify(told: JSONObject): String? {
        val manager = app.getSystemService(NotificationManager::class.java)
        val allowed = Build.VERSION.SDK_INT < 33 ||
            app.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        if (!allowed || !manager.areNotificationsEnabled()) return null
        val id = told.getLong("id")
        val tap = PendingIntent.getActivity(
            app,
            id.toInt(),
            entry().putExtra(MainActivity.NOTIFICATION, id),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val text = told.getString("body")
        manager.notify(
            told.getString("group"),
            MESSAGE,
            Notification.Builder(app, RelayApplication.MESSAGES)
                .setSmallIcon(R.drawable.notification)
                .setColor(app.getColor(R.color.accent))
                .setContentTitle(told.getString("title"))
                .setContentText(text)
                .setStyle(Notification.BigTextStyle().bigText(text))
                .setCategory(Notification.CATEGORY_MESSAGE)
                .setVisibility(Notification.VISIBILITY_PRIVATE)
                .setAutoCancel(true)
                .setContentIntent(tap)
                .build(),
        )
        return "true"
    }

    private const val MESSAGE = 1
}
