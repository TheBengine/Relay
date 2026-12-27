package io.github.thebengine.relay

import android.annotation.SuppressLint
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.content.IntentCompat
import org.json.JSONObject
import java.io.File
import java.util.concurrent.CompletableFuture

/**
 * Gives Android a new version of Relay that the core downloaded and checked.
 * Android takes it only with the signature of the Relay that is installed.
 */
object Installer {
    private const val TAG = "updated"
    private const val INSTALLING = "installing"
    private const val SESSION = "session"

    private class Running(val session: Int, val answer: CompletableFuture<JSONObject> = CompletableFuture())

    private var running: Running? = null

    /** Waits for Android and the person. When it works, this process ends first. */
    fun install(app: Context, wanted: JSONObject): JSONObject {
        if (!app.packageManager.canRequestPackageInstalls()) {
            val ask = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${app.packageName}"))
            app.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            return problem("Allow Relay to install its updates in Android's settings. Then press Install update again.")
        }
        val installer = app.packageManager.packageInstaller
        // Left over from a question nobody answered.
        installer.mySessions.forEach { runCatching { installer.abandonSession(it.sessionId) } }
        val about = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
            setAppPackageName(app.packageName)
            setSize(wanted.getLong("bytes"))
            // The person has already pressed Install update.
            if (Build.VERSION.SDK_INT >= 31) setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        }
        val now = Running(installer.createSession(about))
        synchronized(this) { running.also { running = now } }?.answer?.complete(JSONObject())
        try {
            installer.openSession(now.session).use { session ->
                File(wanted.getString("path")).inputStream().use { from ->
                    session.openWrite("relay", 0, wanted.getLong("bytes")).use { to ->
                        from.copyTo(to, 1 shl 20)
                        session.fsync(to)
                    }
                }
                remember(app, true)
                session.commit(answers(app, now.session).intentSender)
            }
        } catch (error: Exception) {
            Log.e(Core.TAG, "the update was not handed over", error)
            remember(app, false)
            runCatching { installer.abandonSession(now.session) }
            return problem("Android did not take the update. Check that the phone has free space, then try again.")
        }
        return now.answer.get()
    }

    @SuppressLint("MutableImplicitPendingIntent") // It names its receiver; Android writes the answer into it.
    private fun answers(app: Context, session: Int): PendingIntent {
        val changeable = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
        val intent = Intent(app, Answer::class.java).putExtra(SESSION, session)
        return PendingIntent.getBroadcast(app, session, intent, PendingIntent.FLAG_UPDATE_CURRENT or changeable)
    }

    class Answer : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
            if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                val question = IntentCompat.getParcelableExtra(intent, Intent.EXTRA_INTENT, Intent::class.java) ?: return
                return context.startActivity(question.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            }
            val session = intent.getIntExtra(SESSION, 0)
            val now = synchronized(Installer) { running?.takeIf { it.session == session } } ?: return
            if (status != PackageInstaller.STATUS_SUCCESS) {
                Log.e(Core.TAG, "not installed: $status ${intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}")
                remember(context, false)
            }
            now.answer.complete(
                when (status) {
                    PackageInstaller.STATUS_SUCCESS, PackageInstaller.STATUS_FAILURE_ABORTED -> JSONObject()
                    PackageInstaller.STATUS_FAILURE_STORAGE ->
                        problem("There isn't enough free space on this phone for the update. Free up some space, then try again.")
                    PackageInstaller.STATUS_FAILURE_BLOCKED -> problem("This phone does not allow Relay to be updated.")
                    else -> problem("Android could not install the update. Try again.")
                },
            )
        }
    }

    private fun problem(text: String) = JSONObject().put("problem", text)

    // Written at once: the process may end the next moment.
    @SuppressLint("ApplySharedPref")
    private fun remember(context: Context, yes: Boolean) {
        context.getSharedPreferences("relay", Context.MODE_PRIVATE).edit().putBoolean(INSTALLING, yes).commit()
    }

    /** Android closed Relay to replace it, and does not let it open its window again. */
    fun updated(context: Context) {
        if (!context.getSharedPreferences("relay", Context.MODE_PRIVATE).getBoolean(INSTALLING, false)) return
        remember(context, false)
        val open = PendingIntent.getActivity(
            context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val told = NotificationCompat.Builder(context, RelayApplication.MESSAGES)
            .setSmallIcon(R.drawable.notification)
            .setColor(context.getColor(R.color.accent))
            .setContentTitle("Relay was updated")
            .setContentText("Tap to open version ${BuildConfig.VERSION_NAME}.")
            .setAutoCancel(true)
            .setContentIntent(open)
            .build()
        context.getSystemService(NotificationManager::class.java).notify(TAG, 1, told)
    }

    fun seen(context: Context) = context.getSystemService(NotificationManager::class.java).cancel(TAG, 1)
}
