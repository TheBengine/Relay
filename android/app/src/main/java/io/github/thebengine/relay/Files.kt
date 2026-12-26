package io.github.thebengine.relay

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.FileObserver
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.util.Log
import android.webkit.MimeTypeMap
import android.widget.Toast
import org.json.JSONObject
import java.io.File
import java.util.concurrent.SynchronousQueue
import java.util.concurrent.TimeUnit

/** Files between Relay's core, which knows paths, and the phone, which does not give any. */
object Files {
    private val main = Handler(Looper.getMainLooper())

    /** Lets the person choose a file and gives the path of a copy. */
    fun pick(wanted: JSONObject): String? {
        val extensions = wanted.optJSONArray("extensions")
        val types = (0 until (extensions?.length() ?: 0))
            .map { MimeTypeMap.getSingleton().getMimeTypeFromExtension(extensions!!.getString(it)) ?: "*/*" }
            .ifEmpty { listOf("*/*") }
        val answer = SynchronousQueue<List<File>>()
        main.post {
            val window = Phone.window
            // The window's thread never waits: a copy can take long.
            val give = { files: List<File> -> Thread { answer.offer(files, 1, TimeUnit.MINUTES) }.start() }
            if (window == null) give(emptyList()) else window.choose(types.toTypedArray()) { uri ->
                Thread { answer.offer(listOfNotNull(uri?.let { copy(window.applicationContext, it) }), 1, TimeUnit.MINUTES) }.start()
            }
        }
        return answer.poll(10, TimeUnit.MINUTES)?.firstOrNull()?.path
    }

    private fun copy(context: Context, uri: Uri): File? = try {
        val name = context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "file"
        val folder = File(context.cacheDir, "picked/${System.nanoTime()}").apply { mkdirs() }
        // The name comes from another app.
        File(folder, File(name).name).also { file ->
            context.contentResolver.openInputStream(uri)!!.use { from -> file.outputStream().use(from::copyTo) }
        }
    } catch (error: Exception) {
        Log.e(Core.TAG, "the chosen file could not be read", error)
        null
    }

    private var saves: FileObserver? = null

    /** A path to write to. What is written there goes to the phone's downloads. */
    @Synchronized
    fun save(context: Context, name: String): String {
        val folder = File(context.cacheDir, "saved").apply { mkdirs() }
        if (saves == null) {
            @Suppress("DEPRECATION") // The new constructor needs Android 10.
            saves = object : FileObserver(folder.path, CLOSE_WRITE or MOVED_TO) {
                override fun onEvent(event: Int, path: String?) {
                    val file = File(folder, path ?: return)
                    if (file.name in expected && file.exists()) publish(context, file)
                }
            }.apply { startWatching() }
        }
        val plain = File(name).name.ifBlank { "file" }
        expected.add(plain)
        return File(folder, plain).path
    }

    private val expected = java.util.concurrent.ConcurrentHashMap.newKeySet<String>()

    private fun publish(context: Context, file: File) {
        val told = try {
            val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase())
                ?: "application/octet-stream"
            if (Build.VERSION.SDK_INT >= 29) {
                val resolver = context.contentResolver
                val entry = ContentValues().apply {
                    put(MediaStore.MediaColumns.DISPLAY_NAME, file.name)
                    put(MediaStore.MediaColumns.MIME_TYPE, type)
                    put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
                    put(MediaStore.MediaColumns.IS_PENDING, 1)
                }
                val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, entry)!!
                resolver.openOutputStream(uri)!!.use { to -> file.inputStream().use { it.copyTo(to) } }
                resolver.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
                "Saved in Downloads"
            } else {
                // Older phones need a permission for the shared folder; the app's own needs none.
                val to = File(context.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS), file.name)
                file.copyTo(to, overwrite = true)
                "Saved in ${to.parent}"
            }
        } catch (error: Exception) {
            Log.e(Core.TAG, "a file was not saved", error)
            "The file could not be saved"
        }
        expected.remove(file.name)
        file.delete()
        main.post { Toast.makeText(context, told, Toast.LENGTH_LONG).show() }
    }
}
