package io.github.thebengine.relay

import android.annotation.SuppressLint
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.os.PowerManager

/** Keeps a sleeping phone awake for the seconds it takes to read something. */
object Awake {
    private var lock: PowerManager.WakeLock? = null

    // The time limit lets it go.
    @SuppressLint("WakelockTimeout")
    @Synchronized
    fun hold(context: Context, seconds: Long) {
        val held = lock ?: context.getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "relay:read")
            .apply { setReferenceCounted(false) }
            .also { lock = it }
        held.acquire(seconds * 1000)
    }
}

/** Tells the core that the phone moved, as from Wi-Fi to the mobile network. */
class NetworkWatch(private val context: Context) : ConnectivityManager.NetworkCallback() {
    // The one the core's connections were opened on; none before the first.
    private var known: Network? = null
    private var lost = false
    private var blocked = false

    fun start() = context.getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(this)

    override fun onAvailable(network: Network) {
        val moved = lost || known != null && known != network
        known = network
        lost = false
        if (moved) moved("network")
    }

    override fun onLost(network: Network) {
        // Also the same network is a new way once it is back.
        lost = true
    }

    // Android holds back an app's traffic to save battery or data.
    override fun onBlockedStatusChanged(network: Network, blocked: Boolean) {
        if (this.blocked && !blocked) moved("look")
        this.blocked = blocked
    }

    private fun moved(what: String) {
        Awake.hold(context, 15)
        Core.happened(what, true)
    }
}

/** Whether Relay has a login to stay connected for, also after the phone started. */
object SignedIn {
    private fun kept(context: Context) = context.getSharedPreferences("relay", Context.MODE_PRIVATE)

    fun saved(context: Context) = kept(context).getBoolean("signed-in", false)

    fun save(context: Context, yes: Boolean) = kept(context).edit().putBoolean("signed-in", yes).apply()

    /** True once: the question whether Android may stop Relay is asked a single time. */
    fun askOnce(context: Context): Boolean {
        val first = !kept(context).getBoolean("asked-battery", false)
        if (first) kept(context).edit().putBoolean("asked-battery", true).apply()
        return first
    }
}
