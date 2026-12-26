package io.github.thebengine.relay

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject

/**
 * The sound of a call on the phone: that it is a call for Android, and whether it
 * comes out of the earpiece, the speaker or a headset. The core records and plays.
 */
@SuppressLint("StaticFieldLeak") // Holds the application, not a window.
object Sound {
    /** A way to play a call. The microphone follows it. */
    private class Route(val id: String, val label: String, val kind: Kind, val device: AudioDeviceInfo)
    private enum class Kind { BLUETOOTH, HEADSET, EARPIECE, SPEAKER }

    class Call(val name: String, val two: Boolean, val camera: Boolean, val since: Long)

    private lateinit var app: Context
    private lateinit var manager: AudioManager

    @Volatile
    var call: Call? = null
        private set
    private var chosen: String? = null
    private var now: String? = null
    private var focus: AudioFocusRequest? = null
    private val locks = ArrayList<() -> Unit>()
    private var near: PowerManager.WakeLock? = null

    /** Asked in this call already: the person is not asked twice. */
    private var asked = false

    fun attach(application: Context) {
        app = application
        manager = app.getSystemService(AudioManager::class.java)
        manager.registerAudioDeviceCallback(object : AudioDeviceCallback() {
            private var first = true

            override fun onAudioDevicesAdded(added: Array<AudioDeviceInfo>) {
                // Android begins with everything that is there.
                changed(!first && added.any { it.isSink && kind(it) in setOf(Kind.BLUETOOTH, Kind.HEADSET) })
                first = false
            }

            override fun onAudioDevicesRemoved(removed: Array<AudioDeviceInfo>) = changed(false)
        }, Handler(Looper.getMainLooper()))
    }

    fun mayRecord() = app.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

    /** `true`, `false`, or a word while the person is being asked. */
    @Synchronized
    fun microphone(): String {
        if (mayRecord()) return "true"
        if (Phone.window == null) return "false"
        if (!asked) {
            asked = true
            Phone.ask(Manifest.permission.RECORD_AUDIO) { allowed ->
                if (!allowed) refused = true
                CallService.running?.show()
                Core.happened("microphone", allowed)
            }
        }
        return if (refused) "false" else "\"asking\""
    }

    @Volatile
    private var refused = false

    /** The core says it before it opens the sound of a call, and with null after. */
    @Synchronized
    fun during(told: JSONObject?) {
        val before = call
        val next = told?.let {
            Call(it.getString("name"), it.getBoolean("two"), it.getBoolean("camera"), before?.since ?: System.currentTimeMillis())
        }
        call = next
        if (next == null) return end()
        if (before == null) begin()
        route()
        CallService.update(app)
    }

    private fun begin() {
        asked = false
        refused = false
        val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_VOICE_COMMUNICATION)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                    .build(),
            )
            .build()
        manager.requestAudioFocus(request)
        focus = request
        manager.mode = AudioManager.MODE_IN_COMMUNICATION
        val power = app.getSystemService(PowerManager::class.java)
        power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "relay:call").apply {
            acquire(LONGEST)
            locks += { if (isHeld) release() }
        }
        // Without it Wi-Fi rests between packets while the screen is off.
        @Suppress("DEPRECATION")
        val kind = if (Build.VERSION.SDK_INT >= 34) WifiManager.WIFI_MODE_FULL_LOW_LATENCY else WifiManager.WIFI_MODE_FULL_HIGH_PERF
        app.getSystemService(WifiManager::class.java)?.createWifiLock(kind, "relay:call")?.apply {
            acquire()
            locks += { if (isHeld) release() }
        }
        if (power.isWakeLockLevelSupported(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK)) {
            near = power.newWakeLock(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK, "relay:ear")
        }
    }

    private fun end() {
        Screen.end()
        CallService.stop(app)
        hold(false)
        near = null
        locks.forEach { it() }
        locks.clear()
        chosen = null
        now = null
        if (Build.VERSION.SDK_INT >= 31) manager.clearCommunicationDevice() else old(null)
        manager.mode = AudioManager.MODE_NORMAL
        focus?.let(manager::abandonAudioFocusRequest)
        focus = null
    }

    /** The phone has the ear at the earpiece: the screen goes off and takes no touches. */
    private fun hold(ear: Boolean) {
        val lock = near ?: return
        if (ear && !lock.isHeld) lock.acquire(LONGEST)
        if (!ear && lock.isHeld) lock.release()
    }

    private fun kind(device: AudioDeviceInfo): Kind? = when (device.type) {
        AudioDeviceInfo.TYPE_BUILTIN_EARPIECE -> Kind.EARPIECE
        AudioDeviceInfo.TYPE_BUILTIN_SPEAKER -> Kind.SPEAKER
        AudioDeviceInfo.TYPE_WIRED_HEADSET, AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_USB_HEADSET -> Kind.HEADSET
        AudioDeviceInfo.TYPE_BLUETOOTH_SCO, AudioDeviceInfo.TYPE_BLE_HEADSET, AudioDeviceInfo.TYPE_HEARING_AID -> Kind.BLUETOOTH
        else -> null
    }

    private fun all(): List<Route> {
        val devices = if (Build.VERSION.SDK_INT >= 31) {
            manager.availableCommunicationDevices
        } else {
            manager.getDevices(AudioManager.GET_DEVICES_OUTPUTS).toList()
        }
        return devices.mapNotNull { device ->
            when (val kind = kind(device)) {
                null -> null
                Kind.SPEAKER -> Route("speaker", "Speaker", kind, device)
                Kind.EARPIECE -> Route("earpiece", "Earpiece", kind, device)
                Kind.HEADSET -> Route("headset", "Headset", kind, device)
                Kind.BLUETOOTH -> {
                    val name = device.productName?.toString().orEmpty().ifBlank { "Bluetooth" }
                    Route("bluetooth:$name", name, kind, device)
                }
            }
        }.distinctBy { it.id }.sortedBy { it.kind }
    }

    /** A headset if there is one. Between two people the phone is held like a phone. */
    private fun usual(all: List<Route>): Route? {
        val quiet = call?.let { it.two && !it.camera } ?: false
        return all.firstOrNull { it.kind == Kind.BLUETOOTH || it.kind == Kind.HEADSET }
            ?: all.firstOrNull { it.kind == if (quiet) Kind.EARPIECE else Kind.SPEAKER }
            ?: all.firstOrNull()
    }

    private fun route() {
        val all = all()
        val to = all.firstOrNull { it.id == chosen } ?: usual(all) ?: return
        if (to.id != now) {
            Log.i(Core.TAG, "a call plays on ${to.kind}")
            val taken = if (Build.VERSION.SDK_INT >= 31) manager.setCommunicationDevice(to.device) else old(to.kind)
            if (!taken) Log.w(Core.TAG, "Android did not take ${to.kind}")
            now = to.id
            Core.happened("routes", true)
        }
        hold(to.kind == Kind.EARPIECE)
    }

    /** Before Android 12. */
    @Suppress("DEPRECATION")
    private fun old(to: Kind?): Boolean {
        if (to == Kind.BLUETOOTH) {
            manager.startBluetoothSco()
            manager.isBluetoothScoOn = true
        } else if (manager.isBluetoothScoOn) {
            manager.isBluetoothScoOn = false
            manager.stopBluetoothSco()
        }
        manager.isSpeakerphoneOn = to == Kind.SPEAKER
        return true
    }

    @Synchronized
    private fun changed(headsetCame: Boolean) {
        if (headsetCame) chosen = null
        if (call != null) {
            // The same name may be another device now.
            now = null
            route()
        } else {
            Core.happened("routes", true)
        }
    }

    @Synchronized
    fun choose(id: String?) {
        chosen = id
        if (call != null) route()
    }

    @Synchronized
    fun routes(): String {
        val all = all()
        val list = JSONArray()
        all.forEach {
            list.put(JSONObject().put("id", it.id).put("label", it.label).put("bluetooth", it.kind == Kind.BLUETOOTH))
        }
        return JSONObject().put("all", list).put("now", now ?: chosen ?: JSONObject.NULL).toString()
    }

    private const val LONGEST = 12 * 60 * 60 * 1000L
}
