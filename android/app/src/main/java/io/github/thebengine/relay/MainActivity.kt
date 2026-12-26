package io.github.thebengine.relay

import android.Manifest
import android.annotation.SuppressLint
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.graphics.ColorUtils
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature

/** Relay's window: the interface in a browser surface over the whole screen. */
class MainActivity : ComponentActivity() {
    private lateinit var root: FrameLayout
    private var web: WebView? = null
    @Volatile
    private var toPage: JavaScriptReplyProxy? = null
    private var notice: View? = null

    /** The page's address to begin at, when a notification was tapped. */
    private var wanted: String? = null

    private var chosen: ((Uri?) -> Unit)? = null
    private val chooser = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        chosen.also { chosen = null }?.invoke(uri)
    }
    private var attached: ValueCallback<Array<Uri>>? = null
    private val attachments = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        attached?.onReceiveValue(WebChromeClient.FileChooserParams.parseResult(result.resultCode, result.data))
        attached = null
    }
    private val screen = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        askingForScreen = false
        Screen.answered(result.resultCode, result.data)
    }
    private var askingForScreen = false

    /** Android asks one thing at a time. */
    private val questions = ArrayDeque<Pair<String, (Boolean) -> Unit>>()
    private val permission = registerForActivityResult(ActivityResultContracts.RequestPermission()) { allowed ->
        questions.removeFirstOrNull()?.second?.invoke(allowed)
        questions.firstOrNull()?.let { askNow(it.first) }
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        root = FrameLayout(this)
        surround(getColor(R.color.background))
        setContentView(root)
        // The page keeps clear of the clock, the camera, the bar and the keyboard.
        ViewCompat.setOnApplyWindowInsetsListener(root) { view, insets ->
            val taken = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime(),
            )
            view.setPadding(taken.left, taken.top, taken.right, taken.bottom)
            WindowInsetsCompat.CONSUMED
        }
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                val web = web
                if (web == null) {
                    moveTaskToBack(true)
                    return
                }
                // The page knows what lies on top (relay/screens/phoneBackSteps.ts).
                web.evaluateJavascript("!!window.__relayBack && window.__relayBack()") { went ->
                    // Out of Relay, but it stays connected.
                    if (went != "true") moveTaskToBack(true)
                }
            }
        })
        Phone.window = this
        Installer.seen(this)
        val problem = Core.start(this, invitation(intent))
        if (problem != null) return tell(problem, "Try again") { recreate() }
        if (SignedIn.saved(this)) ConnectionService.start(this)
        if (Build.VERSION.SDK_INT >= 33) ask(Manifest.permission.POST_NOTIFICATIONS) {}
        // A window that Android makes again has its old intent, already answered.
        if (state == null) tapped(intent)
        if (Core.origin != null) load()
    }

    /** The strips behind the clock and the bar below, and signs on them that can be seen. */
    private fun surround(color: Int) {
        root.setBackgroundColor(color)
        val light = ColorUtils.calculateLuminance(color) > 0.5
        val style = if (light) SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT) else SystemBarStyle.dark(Color.TRANSPARENT)
        enableEdgeToEdge(style, style)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        invitation(intent)?.let { Core.happened("invitation", it) }
        tapped(intent)
    }

    override fun onStart() {
        super.onStart()
        web?.onResume()
        Core.happened("focus", true)
        Phone.back(this)
        askToStay()
        // A call that rings is shown by the page from here on.
        root.post(Ringing::look)
    }

    override fun onStop() {
        Core.happened("focus", false)
        web?.onPause()
        super.onStop()
        root.post(Ringing::look)
    }

    override fun onDestroy() {
        if (Phone.window === this) Phone.window = null
        dropPage()
        // Whoever waits for an answer gets one.
        while (true) (questions.removeFirstOrNull() ?: break).second(false)
        super.onDestroy()
    }

    private fun invitation(intent: Intent?): String? =
        intent?.takeIf { it.action == Intent.ACTION_VIEW }?.data?.takeIf { it.scheme == "relay" && it.host != "back" }?.toString()

    /** A notification was tapped: its chat opens, now or with the page. */
    private fun tapped(intent: Intent?) {
        val address = intent?.getStringExtra(ADDRESS)?.takeIf { CHAT.matches(it) } ?: return
        intent.getStringExtra(NAME)?.let { Core.happened("notification.gone", it) }
        if (web == null) wanted = address else Core.happened("open", address)
    }

    /**
     * Some phones stop apps that work in the background, and then no message
     * arrives. Android's own question comes once, from the second visit on.
     */
    @SuppressLint("BatteryLife")
    private fun askToStay() {
        if (!SignedIn.saved(this) || getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(packageName)) return
        if (!SignedIn.askOnce(this)) return
        try {
            startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName")))
        } catch (_: android.content.ActivityNotFoundException) {
            // This phone has no such question.
        }
    }

    private fun dropPage() {
        toPage = null
        web?.let {
            root.removeView(it)
            it.destroy()
            Core.happened("page.left", true)
        }
        web = null
    }

    @SuppressLint("SetJavaScriptEnabled", "RequiresFeature")
    fun load() {
        val origin = Core.origin ?: return
        notice?.let(root::removeView)
        notice = null
        val address = origin + (wanted ?: "/channels/@me")
        wanted = null
        web?.let { return it.loadUrl(address) }
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            return tell("Relay needs a newer Android System WebView. Update it in the Play Store and open Relay again.", "Close") { finish() }
        }
        WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
        val page = Page { runOnUiThread { dropPage(); load() } }
        web = WebView(this).apply {
            setBackgroundColor(getColor(R.color.background))
            overScrollMode = View.OVER_SCROLL_NEVER
            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                allowFileAccess = false
                allowContentAccess = false
                mediaPlaybackRequiresUserGesture = false
                setGeolocationEnabled(false)
                setSupportZoom(false)
                // The interface follows the phone's text size itself.
                textZoom = 100
            }
            webViewClient = page
            webChromeClient = Chrome()
            WebViewCompat.addWebMessageListener(this, "relayHost", setOf(origin)) { _, message, _, mainFrame, reply ->
                if (mainFrame) {
                    val fresh = toPage == null
                    toPage = reply
                    if (fresh && Ringing.answering) answer()
                    val said = message.data ?: return@addWebMessageListener
                    if (said.startsWith(SURROUND)) {
                        runCatching { surround(Color.parseColor(said.removePrefix(SURROUND))) }
                    } else if (said == "screen") {
                        askForScreen()
                    } else {
                        page.heard(said)
                    }
                }
            }
            root.addView(this, 0, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            loadUrl(address)
        }
    }

    fun toPage(message: String) {
        toPage?.postMessage(message)
    }

    private val showsPictures by lazy { WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_ARRAY_BUFFER) }

    /** From the core's thread. False when there is no page for it. */
    @SuppressLint("RequiresFeature")
    fun picture(message: ByteArray): Boolean {
        if (toPage == null || !showsPictures) return false
        return root.post { toPage?.postMessage(message) }
    }

    /** The page takes the call that rings, as if the person pressed its button. */
    fun answer() {
        val page = toPage ?: return
        page.postMessage("{\"kind\":\"answer\"}")
        Ringing.handedOver()
    }

    fun ask(what: String, answered: (Boolean) -> Unit) {
        questions.addLast(what to answered)
        if (questions.size == 1) askNow(what)
    }

    /** The person pressed the button that shares the screen. The core hears of a yes. */
    private fun askForScreen() {
        if (askingForScreen || Sound.call == null) return
        askingForScreen = true
        screen.launch(Screen.question())
    }

    private fun askNow(what: String) {
        permission.launch(what)
    }

    fun trouble(what: String?) {
        if (what == null) {
            notice?.let(root::removeView)
            notice = null
            return
        }
        tell("Relay's interface did not appear.", "Load again") { dropPage(); load() }
    }

    fun choose(types: Array<String>, done: (Uri?) -> Unit) {
        chosen?.invoke(null)
        chosen = done
        chooser.launch(types)
    }

    /** Relay's own words when there is no page to say them. */
    private fun tell(text: String, action: String, act: () -> Unit) {
        notice?.let(root::removeView)
        val space = (24 * resources.displayMetrics.density).toInt()
        notice = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(space, space, space, space)
            setBackgroundColor(getColor(R.color.background))
            addView(TextView(context).apply {
                this.text = text
                textSize = 17f
                gravity = Gravity.CENTER
                setPadding(0, 0, 0, space)
            })
            addView(Button(context).apply {
                this.text = action
                setOnClickListener { act() }
            }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
        }.also { root.addView(it, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT)) }
    }

    private inner class Chrome : WebChromeClient() {
        override fun onShowFileChooser(view: WebView, result: ValueCallback<Array<Uri>>, params: FileChooserParams): Boolean {
            attached?.onReceiveValue(null)
            attached = result
            return try {
                attachments.launch(params.createIntent().putExtra(Intent.EXTRA_ALLOW_MULTIPLE, params.mode == FileChooserParams.MODE_OPEN_MULTIPLE))
                true
            } catch (_: android.content.ActivityNotFoundException) {
                attached = null
                false
            }
        }
    }

    companion object {
        const val NAME = "name"
        const val ADDRESS = "address"

        /** Other apps can start this window too: only a chat inside Relay. */
        private val CHAT = Regex("/channels/@?[A-Za-z0-9]{1,24}(/[0-9]{1,24}){0,2}/?")
        private const val SURROUND = "surround "
    }
}
