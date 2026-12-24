package io.github.patrick1916.jellyrust.data

import android.content.Context
import android.content.SharedPreferences
import android.os.Build
import android.content.res.Configuration
import androidx.core.content.edit
import java.util.UUID

/** Gespeicherte Anmeldung. */
data class SavedLogin(
    val server: String,
    val serverName: String,
    val userId: String,
    val userName: String,
    val token: String,
)

/** Wie Untertitel beim Start einer Wiedergabe gewählt werden. */
enum class SubtitleMode(val label: String) {
    Auto("Automatisch (Standard- und erzwungene Spuren)"),
    Always("Immer, wenn in bevorzugter Sprache vorhanden"),
    Off("Aus"),
}

/** Einstellungen dieses Geräts (nicht auf dem Server). */
class Settings(context: Context) {
    private val prefs: SharedPreferences =
        context.getSharedPreferences("jellyrust", Context.MODE_PRIVATE)

    val deviceId: String
        get() = prefs.getString("device_id", null) ?: UUID.randomUUID().toString().also {
            prefs.edit { putString("device_id", it) }
        }

    val deviceName: String = listOfNotNull(Build.MANUFACTURER?.replaceFirstChar { it.uppercase() }, Build.MODEL)
        .distinct().joinToString(" ").ifBlank { "Android" }

    var login: SavedLogin?
        get() {
            val token = prefs.getString("token", null) ?: return null
            return SavedLogin(
                server = prefs.getString("server", null) ?: return null,
                serverName = prefs.getString("server_name", "") ?: "",
                userId = prefs.getString("user_id", null) ?: return null,
                userName = prefs.getString("user_name", "") ?: "",
                token = token,
            )
        }
        set(v) = prefs.edit {
            if (v == null) {
                remove("token")
                remove("user_id")
            } else {
                putString("server", v.server)
                putString("server_name", v.serverName)
                putString("user_id", v.userId)
                putString("user_name", v.userName)
                putString("token", v.token)
            }
        }

    /** Zuletzt benutzte Serveradresse, auch nach dem Abmelden. */
    val lastServer: String? get() = prefs.getString("server", null)
    val lastUserName: String? get() = prefs.getString("user_name", null)

    var hardwareDecoding: Boolean
        get() = prefs.getBoolean("hwdec", true)
        set(v) = prefs.edit { putBoolean("hwdec", v) }

    /** Bevorzugte Tonspur-Sprachen (ISO 639, durch Komma getrennt). */
    var audioLanguages: String
        get() = prefs.getString("alang", null) ?: defaultLanguages()
        set(v) = prefs.edit { putString("alang", v) }

    var subtitleLanguages: String
        get() = prefs.getString("slang", null) ?: defaultLanguages()
        set(v) = prefs.edit { putString("slang", v) }

    var subtitleMode: SubtitleMode
        get() = runCatching { SubtitleMode.valueOf(prefs.getString("sub_mode", "")!!) }.getOrDefault(SubtitleMode.Auto)
        set(v) = prefs.edit { putString("sub_mode", v.name) }

    /** Schriftgröße der Untertitel in Prozent. */
    var subtitleScale: Int
        get() = prefs.getInt("sub_scale", 100)
        set(v) = prefs.edit { putInt("sub_scale", v) }

    /** Dolby/DTS unverändert an AV-Receiver oder Fernseher weitergeben. */
    var audioPassthrough: Boolean
        get() = prefs.getBoolean("passthrough", false)
        set(v) = prefs.edit { putBoolean("passthrough", v) }

    private val television =
        context.resources.configuration.uiMode and Configuration.UI_MODE_TYPE_MASK == Configuration.UI_MODE_TYPE_TELEVISION

    /** Beim Verlassen des Players klein weiterspielen. Am Fernseher stört das, dort ist es zunächst aus. */
    var pictureInPicture: Boolean
        get() = prefs.getBoolean("pip", !television)
        set(v) = prefs.edit { putBoolean("pip", v) }

    var autoSkipIntro: Boolean
        get() = prefs.getBoolean("auto_skip_intro", false)
        set(v) = prefs.edit { putBoolean("auto_skip_intro", v) }

    var seekForwardSeconds: Int
        get() = prefs.getInt("seek_fwd", 30)
        set(v) = prefs.edit { putInt("seek_fwd", v) }

    var seekBackSeconds: Int
        get() = prefs.getInt("seek_back", 10)
        set(v) = prefs.edit { putInt("seek_back", v) }

    var checkUpdates: Boolean
        get() = prefs.getBoolean("check_updates", true)
        set(v) = prefs.edit { putBoolean("check_updates", v) }

    private fun defaultLanguages(): String {
        val lang = java.util.Locale.getDefault().language
        return when (lang) {
            "de" -> "deu,ger,de"
            "en", "" -> "eng,en"
            else -> "$lang,eng,en"
        }
    }
}
