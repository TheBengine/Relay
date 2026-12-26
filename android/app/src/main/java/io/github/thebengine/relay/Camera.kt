package io.github.thebengine.relay

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.ImageFormat
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CaptureRequest
import android.hardware.display.DisplayManager
import android.media.ImageReader
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import android.util.Range
import android.util.Size
import android.view.Display
import android.view.Surface
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import kotlin.math.abs

/** The phone's cameras for a call. The core asks from a thread that may wait. */
@SuppressLint("StaticFieldLeak") // Holds the application, not a window.
object Camera {
    private class Open(val thread: HandlerThread) {
        val handler = Handler(thread.looper)
        var device: CameraDevice? = null
        var reader: ImageReader? = null

        fun close() {
            runCatching { device?.close() }
            // On its own thread, so that no picture is being read.
            handler.post {
                reader?.close()
                thread.quit()
            }
        }
    }

    private lateinit var app: Context
    private lateinit var manager: CameraManager
    private var open: Open? = null

    @Volatile
    var on = false
        private set

    fun attach(application: Context) {
        app = application
        manager = app.getSystemService(CameraManager::class.java)
    }

    private fun facing(id: String) = manager.getCameraCharacteristics(id).get(CameraCharacteristics.LENS_FACING)

    /** One camera on each side; the front one first. */
    fun list(): String {
        val all = JSONArray()
        val sides = listOf(
            CameraCharacteristics.LENS_FACING_FRONT to "Front camera",
            CameraCharacteristics.LENS_FACING_BACK to "Back camera",
            CameraCharacteristics.LENS_FACING_EXTERNAL to "Connected camera",
        )
        for ((side, name) in sides) {
            val id = manager.cameraIdList.firstOrNull { facing(it) == side } ?: continue
            all.put(JSONObject().put("id", id).put("name", name))
        }
        return all.toString()
    }

    private fun allowed(): Boolean {
        val permission = Manifest.permission.CAMERA
        if (app.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) return true
        val answer = CompletableFuture<Boolean>()
        Phone.ask(permission, answer::complete)
        return runCatching { answer.get(2, TimeUnit.MINUTES) }.getOrDefault(false)
    }

    fun open(wanted: JSONObject): String {
        val answer = JSONObject()
        return try {
            if (!allowed()) {
                answer.put("problem", "Relay may not use the camera. Allow it in the phone's settings, under Apps, Relay, Permissions.")
            } else {
                answer.put("format", start(wanted))
            }
        } catch (error: Exception) {
            Log.e(Core.TAG, "the camera did not open", error)
            close()
            answer.put("problem", "The camera did not open. Another app may be using it.")
        }.toString()
    }

    @SuppressLint("MissingPermission") // `allowed` asked.
    private fun start(wanted: JSONObject): String {
        close()
        val id = wanted.getString("id")
        val about = manager.getCameraCharacteristics(id)
        val size = size(about, wanted.getInt("width"), wanted.getInt("height"))
        val rate = rate(about, wanted.getInt("fps"))
        val opened = Open(HandlerThread("relay-camera-pictures").apply { start() })
        synchronized(this) {
            open = opened
            on = true
        }
        // Before the camera: Android may take it away from a call that does not say so.
        CallService.running?.show()
        val reader = ImageReader.newInstance(size.width, size.height, ImageFormat.YUV_420_888, 3)
        opened.reader = reader
        val front = about.get(CameraCharacteristics.LENS_FACING) == CameraCharacteristics.LENS_FACING_FRONT
        val fixed = about.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 0
        val display = app.getSystemService(DisplayManager::class.java).getDisplay(Display.DEFAULT_DISPLAY)
        reader.setOnImageAvailableListener({ from ->
            from.acquireLatestImage()?.use { picture ->
                val held = when (display.rotation) {
                    Surface.ROTATION_90 -> 90
                    Surface.ROTATION_180 -> 180
                    Surface.ROTATION_270 -> 270
                    else -> 0
                }
                val (y, u, v) = picture.planes
                Core.camera(
                    y.buffer, u.buffer, v.buffer, y.rowStride, u.rowStride, u.pixelStride,
                    picture.width, picture.height, (fixed + (if (front) held else 360 - held)) % 360,
                )
            }
        }, opened.handler)
        val ready = CompletableFuture<Unit>()
        manager.openCamera(id, object : CameraDevice.StateCallback() {
            override fun onOpened(camera: CameraDevice) {
                opened.device = camera
                try {
                    session(camera, reader, rate, opened.handler, ready)
                } catch (error: Exception) {
                    ready.completeExceptionally(error)
                }
            }

            override fun onDisconnected(camera: CameraDevice) = lost(camera, "Another app took the camera.")

            override fun onError(camera: CameraDevice, error: Int) = lost(camera, "The camera stopped (fault $error).")

            private fun lost(camera: CameraDevice, why: String) {
                camera.close()
                if (!ready.completeExceptionally(IllegalStateException(why)) && open === opened) Core.happened("camera.failed", why)
            }
        }, opened.handler)
        ready.get(10, TimeUnit.SECONDS)
        return "${size.width}×${size.height} · ${rate?.upper ?: "?"} fps"
    }

    @Suppress("DEPRECATION") // The newer call needs Android 9.
    private fun session(camera: CameraDevice, reader: ImageReader, rate: Range<Int>?, handler: Handler, ready: CompletableFuture<Unit>) {
        camera.createCaptureSession(listOf(reader.surface), object : CameraCaptureSession.StateCallback() {
            override fun onConfigured(session: CameraCaptureSession) {
                try {
                    val request = camera.createCaptureRequest(CameraDevice.TEMPLATE_RECORD).apply {
                        addTarget(reader.surface)
                        rate?.let { set(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, it) }
                    }
                    session.setRepeatingRequest(request.build(), null, handler)
                    ready.complete(Unit)
                } catch (error: Exception) {
                    ready.completeExceptionally(error)
                }
            }

            override fun onConfigureFailed(session: CameraCaptureSession) {
                ready.completeExceptionally(IllegalStateException("the camera refused its picture size"))
            }
        }, handler)
    }

    /** The size nearest to the wanted one, wide like it if there is one. */
    private fun size(about: CameraCharacteristics, width: Int, height: Int): Size {
        val all = about.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
            ?.getOutputSizes(ImageFormat.YUV_420_888).orEmpty()
            .filter { it.width * it.height <= 1920 * 1088 }
        val wide = all.filter { abs(it.width * height - it.height * width) <= it.width * height / 50 }
        return wide.ifEmpty { all }.minByOrNull { abs(it.width * it.height - width * height) }
            ?: throw IllegalStateException("the camera has no picture size for a call")
    }

    /** Down to few pictures in the dark rather than dark pictures. */
    private fun rate(about: CameraCharacteristics, fps: Int): Range<Int>? =
        about.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES).orEmpty()
            .minWithOrNull(compareBy({ abs(it.upper - fps) }, { it.lower }))

    fun close() {
        synchronized(this) {
            open.also { open = null }
        }?.close() ?: return
        on = false
        CallService.running?.show()
    }
}
