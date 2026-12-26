package io.github.thebengine.relay

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.PixelFormat
import android.graphics.Point
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioPlaybackCaptureConfiguration
import android.media.AudioRecord
import android.media.Image
import android.media.ImageReader
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.Process
import android.os.SystemClock
import android.util.Log
import android.util.Size
import android.view.Display
import androidx.annotation.RequiresApi
import org.json.JSONObject
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.math.max
import kotlin.math.min

/**
 * The phone's screen, or one app, in a call. Android asks the person each time and
 * gives one share for each answer. It is kept until the call no longer wants it;
 * the core may take pictures of it several times, as after a lost connection.
 */
@SuppressLint("StaticFieldLeak") // Holds the application, not a window.
object Screen {
    private lateinit var app: Context
    private lateinit var manager: MediaProjectionManager
    private lateinit var displays: DisplayManager

    @Volatile
    private var share: Share? = null

    @Volatile
    private var beginning = false

    /** Android wants to see it in the notification of the call before it begins. */
    val on get() = beginning || share != null

    fun attach(application: Context) {
        app = application
        manager = app.getSystemService(MediaProjectionManager::class.java)
        displays = app.getSystemService(DisplayManager::class.java)
    }

    /** Android's own question: the whole screen or one app. */
    fun question(): Intent = manager.createScreenCaptureIntent()

    /** What the person answered. On the main thread, while Relay is still seen. */
    fun answered(code: Int, data: Intent?) {
        if (code != Activity.RESULT_OK || data == null || Sound.call == null) return
        // Android ends the one before when it gives a new one.
        val before = share
        share = null
        before?.free()
        beginning = true
        try {
            CallService.running?.show()
            share = Share(manager.getMediaProjection(code, data)!!)
            Core.happened("screen", true)
        } catch (error: Exception) {
            Log.e(Core.TAG, "Android did not share the screen", error)
            if (before != null) Core.happened("screen.ended", true)
            Core.happened("screen.failed", "Android did not let Relay share the screen. Try again.")
        } finally {
            beginning = false
        }
    }

    /** The core begins to take pictures. */
    fun open(wanted: JSONObject): String? {
        val share = share ?: return null
        val began = CompletableFuture<Size>()
        share.handler.post {
            try {
                began.complete(share.begin(wanted))
            } catch (error: Exception) {
                began.completeExceptionally(error)
            }
        }
        val answer = JSONObject()
        try {
            val size = began.get(10, TimeUnit.SECONDS)
            answer.put("format", "${size.width}×${size.height} · ${wanted.getInt("fps")} fps")
        } catch (error: Exception) {
            Log.e(Core.TAG, "no pictures of the screen", error)
            answer.put("problem", "Relay got no pictures of the phone's screen. Share it again.")
        }
        return answer.toString()
    }

    /** No more pictures for this one; another may already have begun. */
    fun close(capture: Int) {
        share?.let { it.handler.post { it.rest(capture) } }
    }

    fun sound(on: Boolean) {
        if (Build.VERSION.SDK_INT >= 29) share?.let { it.handler.post { it.sound(on) } }
    }

    /** The call no longer wants the screen. */
    fun end() {
        share?.let(::over)
    }

    @Synchronized
    private fun over(ended: Share): Boolean {
        if (share !== ended) return false
        share = null
        ended.free()
        CallService.running?.let { service -> Handler(app.mainLooper).post(service::show) }
        return true
    }

    /** Everything in it happens on its own thread. */
    private class Share(private val projection: MediaProjection) {
        private val thread = HandlerThread("relay-screen").apply { start() }
        val handler = Handler(thread.looper)
        private var gone = false
        private var capture = 0
        private var long = 0
        private var short = 0
        private var interval = 0L

        /** What is shared: the screen as it is held now, or the app's part of it. */
        private var content = whole()
        private var size: Size? = null
        private var display: VirtualDisplay? = null
        private var reader: ImageReader? = null

        /** The newest picture, until its time comes. */
        private var newest: Image? = null
        private var planned = false
        private var next = 0L
        private var record: AudioRecord? = null

        private val told = object : MediaProjection.Callback() {
            override fun onStop() {
                // From Android's own sign, or with the lock of the phone.
                if (over(this@Share)) Core.happened("screen.ended", true)
            }

            // From Android 14 on, also when the phone is turned.
            override fun onCapturedContentResize(width: Int, height: Int) = changed(Size(width, height))
        }
        private val turned = object : DisplayManager.DisplayListener {
            override fun onDisplayAdded(id: Int) {}
            override fun onDisplayRemoved(id: Int) {}
            override fun onDisplayChanged(id: Int) {
                if (id == Display.DEFAULT_DISPLAY) changed(whole())
            }
        }

        init {
            projection.registerCallback(told, handler)
            if (Build.VERSION.SDK_INT < 34) displays.registerDisplayListener(turned, handler)
        }

        @Suppress("DEPRECATION") // The newer one is about a window.
        private fun whole(): Size {
            val corner = Point()
            displays.getDisplay(Display.DEFAULT_DISPLAY).getRealSize(corner)
            return Size(corner.x, corner.y)
        }

        fun begin(wanted: JSONObject): Size {
            check(!gone) { "the share is over" }
            capture = wanted.getInt("capture")
            long = wanted.getInt("long")
            short = wanted.getInt("short")
            interval = 1000L / wanted.getInt("fps")
            size = null
            return fit()
        }

        /** The phone was turned, folded, or the shared app got another size. */
        private fun changed(now: Size) {
            if (gone || now.width < 2 || now.height < 2) return
            content = now
            if (size == null) return
            try {
                fit()
            } catch (error: Exception) {
                Log.e(Core.TAG, "the shared screen did not follow a new size", error)
            }
        }

        /** Android makes the pictures as large as they are sent, whichever way the phone is held. */
        private fun fit(): Size {
            val scale = min(
                1.0,
                min(long.toDouble() / max(content.width, content.height), short.toDouble() / min(content.width, content.height)),
            )
            val fitting = Size(max(2, (content.width * scale).toInt() and 1.inv()), max(2, (content.height * scale).toInt() and 1.inv()))
            if (fitting == size) return fitting
            val fresh = ImageReader.newInstance(fitting.width, fitting.height, PixelFormat.RGBA_8888, 4)
            fresh.setOnImageAvailableListener(::came, handler)
            val density = app.resources.displayMetrics.densityDpi
            val shown = display
            if (shown == null) {
                // One for each answer of the person; Android 14 allows no second.
                display = projection.createVirtualDisplay(
                    "Relay", fitting.width, fitting.height, density,
                    DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, fresh.surface, null, handler,
                ) ?: throw IllegalStateException("Android gave no display")
            } else {
                shown.resize(fitting.width, fitting.height, density)
                shown.surface = fresh.surface
            }
            forget()
            reader = fresh
            size = fitting
            return fitting
        }

        private fun forget() {
            newest?.close()
            newest = null
            reader?.close()
            reader = null
        }

        /** Always taken at once, so that Android has room for the next: it may be the last for long. */
        private fun came(from: ImageReader) {
            if (from !== reader) return
            val picture = from.acquireLatestImage() ?: return
            newest?.close()
            newest = picture
            if (planned) return
            planned = true
            handler.postAtTime(::hand, max(next, SystemClock.uptimeMillis()))
        }

        private fun hand() {
            planned = false
            val picture = newest ?: return
            newest = null
            next = SystemClock.uptimeMillis() + interval
            picture.use {
                val pixels = it.planes[0]
                Core.screen(capture, pixels.buffer, pixels.rowStride, it.width, it.height)
            }
        }

        fun rest(which: Int) {
            if (which != capture || size == null) return
            display?.surface = null
            forget()
            size = null
        }

        /**
         * What the shared apps play. Never a call, nor Relay itself: the others would
         * hear themselves. Apps may refuse, and then only their picture is shared.
         */
        @RequiresApi(29)
        @SuppressLint("MissingPermission") // `mayRecord` looked.
        fun sound(on: Boolean) {
            record?.let { runCatching { it.stop() } }
            record = null
            if (!on || gone || !Sound.mayRecord()) return
            try {
                val what = AudioPlaybackCaptureConfiguration.Builder(projection)
                    .addMatchingUsage(AudioAttributes.USAGE_MEDIA)
                    .addMatchingUsage(AudioAttributes.USAGE_GAME)
                    .addMatchingUsage(AudioAttributes.USAGE_UNKNOWN)
                    .excludeUid(Process.myUid())
                    .build()
                val form = AudioFormat.Builder()
                    .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .setSampleRate(48_000)
                    .setChannelMask(AudioFormat.CHANNEL_IN_STEREO)
                    .build()
                val opened = AudioRecord.Builder()
                    .setAudioFormat(form)
                    .setBufferSizeInBytes(4 * 2 * PIECE)
                    .setAudioPlaybackCaptureConfig(what)
                    .build()
                record = opened
                opened.startRecording()
                thread(name = "relay-screen-sound") {
                    Process.setThreadPriority(Process.THREAD_PRIORITY_AUDIO)
                    val piece = ShortArray(PIECE)
                    // Less than a whole piece comes only when it was stopped.
                    while (opened.read(piece, 0, PIECE) == PIECE) Core.screenSound(piece)
                    opened.release()
                }
            } catch (error: Exception) {
                Log.w(Core.TAG, "the screen is shared without its sound", error)
            }
        }

        fun free() {
            handler.post {
                if (gone) return@post
                gone = true
                if (Build.VERSION.SDK_INT >= 29) sound(false)
                if (Build.VERSION.SDK_INT < 34) displays.unregisterDisplayListener(turned)
                display?.release()
                forget()
                projection.unregisterCallback(told)
                projection.stop()
                thread.quitSafely()
            }
        }
    }

    /** 20 ms of stereo at 48 kHz (`android/screen.rs`). */
    private const val PIECE = 960 * 2
}
