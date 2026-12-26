package io.github.thebengine.relay

import android.content.Context
import android.util.Log
import androidx.annotation.Keep
import org.json.JSONObject
import org.json.JSONTokener
import java.io.File
import java.nio.ByteBuffer

/**
 * Relay's core (Rust, crates/relay-client/src/android). It lives as long as the
 * process: the window can go and come back while it stays connected.
 */
object Core {
    private var started = false

    /** The address of the page, once the core can answer it. */
    @Volatile
    var origin: String? = null
        private set

    /** Null when it runs, else why it cannot. */
    @Synchronized
    fun start(context: Context, invitation: String?): String? {
        if (started) return null
        val app = context.applicationContext
        val key = try {
            MasterKey.open(File(app.filesDir, "master.key"))
        } catch (error: Exception) {
            Log.e(TAG, "the key store refused", error)
            return "Relay could not open this phone's key store. Restart the phone and try again."
        }
        Phone.attach(app)
        val settings = JSONObject()
            .put("files", app.filesDir.path)
            .put("cache", app.cacheDir.path)
            .put("libraries", app.applicationInfo.nativeLibraryDir)
            // The interface lies in the app's own package.
            .put("web", app.packageCodePath)
        System.loadLibrary("relay_android")
        started = start(app, settings.toString(), key, invitation)
        key.fill(0)
        return if (started) null else "Relay's core did not start."
    }

    /** Every question of the core. The answer is JSON; null means there is none. */
    @Keep
    @JvmStatic
    fun asked(what: String, with: String): String? {
        if (what == "ready") origin = JSONTokener(with).nextValue() as String
        return Phone.asked(what, with)
    }

    fun happened(what: String, with: Any?) {
        if (started) happened(what, JSONObject.wrap(with).let { if (it is String) JSONObject.quote(it) else it.toString() })
    }

    /** A picture of a call for the page, on its way from `android/pictures.rs`. */
    @Keep
    @JvmStatic
    fun picture(message: ByteArray): Boolean = Phone.window?.picture(message) == true

    @JvmStatic
    private external fun start(context: Context, settings: String, key: ByteArray, invitation: String?): Boolean

    @JvmStatic
    private external fun happened(what: String, with: String)

    /** Waits for the core; see the layout in `android/mod.rs`. */
    @JvmStatic
    external fun request(method: String, path: String, body: ByteArray?): ByteArray?

    @JvmStatic
    external fun page(message: String)

    /** A picture of the phone's camera, `turned` degrees from upright. */
    @JvmStatic
    external fun camera(
        y: ByteBuffer, u: ByteBuffer, v: ByteBuffer, yRow: Int, row: Int, step: Int, width: Int, height: Int, turned: Int,
    )

    /** A picture of the phone's screen for the call that asked with this number. */
    @JvmStatic
    external fun screen(capture: Int, pixels: ByteBuffer, row: Int, width: Int, height: Int)

    /** 20 ms of what the shared apps play. */
    @JvmStatic
    external fun screenSound(samples: ShortArray)

    const val TAG = "Relay"
}
