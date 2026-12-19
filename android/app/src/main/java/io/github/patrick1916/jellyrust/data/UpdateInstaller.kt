package io.github.patrick1916.jellyrust.data

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.patrick1916.jellyrust.api.Jellyfin
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.Request
import java.io.File

/**
 * Lädt die neue APK selbst herunter und übergibt sie dem Paketinstaller von
 * Android. So klappt das Update auch auf Fire TV und Android TV, wo es oft
 * keinen Browser gibt. Beim ersten Mal fragt Android, ob JellyRust Apps
 * installieren darf.
 */
object UpdateInstaller {
    /** Fortschritt 0..1 beim Herunterladen, null wenn nichts läuft. */
    var progress by mutableStateOf<Float?>(null)
        private set
    var message by mutableStateOf<String?>(null)

    val busy: Boolean get() = progress != null

    suspend fun install(context: Context, info: UpdateInfo) {
        if (busy) return
        val app = context.applicationContext
        message = null
        progress = 0f
        try {
            val file = download(app, info.apkUrl)
            progress = 1f
            withContext(Dispatchers.IO) { commit(app, file) }
            message = "Installation wird gestartet …"
        } catch (e: Exception) {
            message = "Update fehlgeschlagen: ${e.message ?: e.javaClass.simpleName}"
        } finally {
            progress = null
        }
    }

    private suspend fun download(context: Context, url: String): File = withContext(Dispatchers.IO) {
        val dir = File(context.cacheDir, "update").apply { mkdirs() }
        dir.listFiles()?.forEach { it.delete() }
        val file = File(dir, "jellyrust.apk")
        val req = Request.Builder().url(url).build()
        Jellyfin.defaultHttp.newBuilder().readTimeout(java.time.Duration.ofMinutes(2)).build()
            .newCall(req).execute().use { res ->
                if (!res.isSuccessful) error("Download: HTTP ${res.code}")
                val total = res.body.contentLength()
                var done = 0L
                res.body.byteStream().use { input ->
                    file.outputStream().use { out ->
                        val buf = ByteArray(64 * 1024)
                        while (true) {
                            val n = input.read(buf)
                            if (n < 0) break
                            out.write(buf, 0, n)
                            done += n
                            if (total > 0) progress = (done.toFloat() / total).coerceIn(0f, 0.99f)
                        }
                    }
                }
            }
        file
    }

    private fun commit(context: Context, file: File) {
        val installer = context.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        params.setAppPackageName(context.packageName)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        }
        val id = installer.createSession(params)
        installer.openSession(id).use { session ->
            session.openWrite("jellyrust.apk", 0, file.length()).use { out ->
                file.inputStream().use { it.copyTo(out) }
                session.fsync(out)
            }
            val intent = Intent(context, InstallResultReceiver::class.java)
            val flags = PendingIntent.FLAG_UPDATE_CURRENT or
                (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0)
            val pending = PendingIntent.getBroadcast(context, id, intent, flags)
            session.commit(pending.intentSender)
        }
    }
}

/** Antwort des Paketinstallers: Bestätigung anzeigen oder Fehler melden. */
class InstallResultReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                @Suppress("DEPRECATION")
                val confirm = if (Build.VERSION.SDK_INT >= 33) {
                    intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java)
                } else {
                    intent.getParcelableExtra(Intent.EXTRA_INTENT)
                }
                confirm?.let {
                    it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    context.startActivity(it)
                }
            }
            PackageInstaller.STATUS_SUCCESS -> UpdateInstaller.message = null
            else -> {
                val detail = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)
                UpdateInstaller.message = if (status == PackageInstaller.STATUS_FAILURE_ABORTED) {
                    "Update abgebrochen."
                } else {
                    "Update fehlgeschlagen" + (detail?.let { ": $it" } ?: ".")
                }
            }
        }
    }
}
