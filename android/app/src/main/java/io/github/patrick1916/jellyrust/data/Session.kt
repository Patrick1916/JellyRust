package io.github.patrick1916.jellyrust.data

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.patrick1916.jellyrust.BuildConfig
import io.github.patrick1916.jellyrust.api.ClientInfo
import io.github.patrick1916.jellyrust.api.Jellyfin

/** Hält die aktuelle Verbindung zum Server für die ganze App. */
object Session {
    /** Für Arbeiten, die eine Seite überdauern (z. B. Stopp-Meldung an den Server). */
    val appScope = kotlinx.coroutines.CoroutineScope(kotlinx.coroutines.SupervisorJob() + kotlinx.coroutines.Dispatchers.Main)

    lateinit var settings: Settings
        private set

    /** null = nicht angemeldet. */
    var api by mutableStateOf<Jellyfin?>(null)
        private set

    var login by mutableStateOf<SavedLogin?>(null)
        private set

    fun init(context: Context) {
        if (::settings.isInitialized) return
        io.github.patrick1916.jellyrust.api.TrustedCerts.init(context)
        settings = Settings(context.applicationContext)
        settings.login?.let { activate(it) }
    }

    fun clientInfo(): ClientInfo = ClientInfo(
        client = "JellyRust Android",
        device = settings.deviceName,
        deviceId = settings.deviceId,
        version = BuildConfig.VERSION_NAME,
    )

    fun newClient(server: String): Jellyfin = Jellyfin(server, clientInfo())

    fun activate(l: SavedLogin) {
        settings.login = l
        login = l
        api = Jellyfin(l.server, clientInfo(), l.token, l.userId)
    }

    fun requireApi(): Jellyfin = api ?: error("Nicht angemeldet")

    fun signOut() {
        settings.login = null
        login = null
        api = null
    }
}
