package io.github.thebengine.relay

import android.Manifest
import android.annotation.SuppressLint
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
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
import androidx.browser.customtabs.CustomTabsIntent
import androidx.core.app.NotificationCompat
import androidx.core.app.Person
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
        NetworkWatch(app).start()
        Sound.attach(application)
        Ringing.attach(application)
        Camera.attach(application)
        Screen.attach(application)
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
            "install" -> Installer.install(app, value as JSONObject).toString()
            "badge" -> done {}
            "notify" -> notify(value as JSONObject)
            "notify.cancel" -> done { manager().cancel(value as String, MESSAGE) }
            "awake" -> done { Awake.hold(app, 10) }
            "logins" -> done {
                val told = value as JSONObject
                main.post { ConnectionService.logins(app, told.getInt("logins"), told.getInt("away")) }
            }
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
            "screen.open" -> Screen.open(value as JSONObject)
            "screen.close" -> done { Screen.close(value as Int) }
            "screen.sound" -> done { Screen.sound(value as Boolean) }
            "screen.end" -> done { Screen.end() }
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
        val signIn = uri.isHierarchical && uri.getQueryParameter("redirect_uri")?.startsWith("http://127.0.0.1:") == true
        main.post { if (signIn) signIn(uri) else show(uri) }
    }

    /** A second sign-in page that came while the browser still covered Relay. */
    private var nextPage: Uri? = null

    /**
     * The browser brings the answer of a sign-in to the core. It lies over Relay's
     * window for that, so that Relay can come back by itself.
     */
    private fun signIn(page: Uri) {
        ConnectionService.toBrowser(app)
        // Android lets only an app that is seen open something.
        if (seen()) show(page) else nextPage = page
    }

    /** Relay's window is on the screen again. */
    fun back(window: MainActivity) {
        val page = nextPage.also { nextPage = null } ?: return ConnectionService.backFromBrowser(window)
        show(page, window)
    }

    private fun show(page: Uri, over: MainActivity? = window.takeIf { seen() }) = try {
        if (over != null && page.scheme != "mailto") {
            CustomTabsIntent.Builder().build().launchUrl(over, page)
        } else {
            app.startActivity(Intent(Intent.ACTION_VIEW, page).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
    } catch (error: android.content.ActivityNotFoundException) {
        Log.e(Core.TAG, "nothing on this phone opens the address", error)
    }

    // Android gives the text only to the app on the screen.
    private fun readClipboard(): String? {
        val clip = app.getSystemService(ClipboardManager::class.java).primaryClip ?: return null
        if (clip.itemCount == 0) return null
        return clip.getItemAt(0).coerceToText(app)?.let { JSONObject.quote(it.toString()) }
    }

    private fun writeClipboard(text: String) =
        app.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Relay", text))

    private fun manager() = app.getSystemService(NotificationManager::class.java)

    private fun notify(told: JSONObject): String? {
        val allowed = Build.VERSION.SDK_INT < 33 ||
            app.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        if (!allowed || !manager().areNotificationsEnabled()) return null
        val name = told.getString("name")
        val number = name.hashCode()
        val flags = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        val tap = entry().putExtra(MainActivity.NAME, name).putExtra(MainActivity.ADDRESS, told.getString("url"))
        val swept = Intent(app, Swept::class.java).putExtra(MainActivity.NAME, name)
        val built = NotificationCompat.Builder(app, RelayApplication.MESSAGES)
            .setSmallIcon(R.drawable.notification)
            .setColor(app.getColor(R.color.accent))
            .setCategory(NotificationCompat.CATEGORY_MESSAGE)
            .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
            .setAutoCancel(true)
            .setSilent(told.optBoolean("silent"))
            .setContentIntent(PendingIntent.getActivity(app, number, tap, flags))
            .setDeleteIntent(PendingIntent.getBroadcast(app, number, swept, flags))
        val lines = told.optJSONArray("lines")
        if (lines == null) {
            val text = told.getString("body")
            built.setContentTitle(told.getString("title")).setContentText(text)
                .setStyle(NotificationCompat.BigTextStyle().bigText(text))
        } else {
            val chat = NotificationCompat.MessagingStyle(Person.Builder().setName("You").build())
            if (told.getBoolean("group")) chat.setConversationTitle(told.getString("title")).setGroupConversation(true)
            for (at in 0 until lines.length()) {
                val line = lines.getJSONObject(at)
                chat.addMessage(line.getString("text"), line.getLong("at"), Person.Builder().setName(line.getString("who")).build())
            }
            built.setStyle(chat)
        }
        manager().notify(name, MESSAGE, built.build())
        return "true"
    }

    /** Swept away: its lines do not come back with the next message. */
    class Swept : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            intent.getStringExtra(MainActivity.NAME)?.let { Core.happened("notification.gone", it) }
        }
    }

    private const val MESSAGE = 1
}
