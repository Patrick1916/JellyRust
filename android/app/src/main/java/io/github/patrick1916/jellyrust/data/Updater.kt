package io.github.patrick1916.jellyrust.data

import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.patrick1916.jellyrust.BuildConfig
import io.github.patrick1916.jellyrust.api.Jellyfin
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.Request

/** Neue Version auf GitHub. */
data class UpdateInfo(val version: String, val apkUrl: String, val pageUrl: String)

/**
 * Fragt die neueste Veröffentlichung auf GitHub ab. Installiert wird über den
 * Browser bzw. den Paketinstaller von Android; die App lädt nichts selbst.
 */
object Updater {
    private const val API = "https://api.github.com/repos/Patrick1916/JellyRust/releases/latest"

    var available by mutableStateOf<UpdateInfo?>(null)
        private set
    var dismissed by mutableStateOf(false)

    /** "0.13.0" > "0.12.4" */
    fun isNewer(remote: String, local: String): Boolean {
        fun parts(v: String) = v.trimStart('v').split('.', '-').mapNotNull { it.toIntOrNull() }
        val a = parts(remote)
        val b = parts(local)
        for (i in 0 until maxOf(a.size, b.size)) {
            val x = a.getOrElse(i) { 0 }
            val y = b.getOrElse(i) { 0 }
            if (x != y) return x > y
        }
        return false
    }

    /** Passende APK zum Prozessor des Geräts, sonst die universelle. */
    fun pickAsset(names: List<String>, abis: List<String> = Build.SUPPORTED_ABIS.toList()): String? {
        val apks = names.filter { it.endsWith(".apk") }
        val suffix = mapOf("arm64-v8a" to "arm64", "armeabi-v7a" to "armv7", "x86_64" to "x86_64")
        for (abi in abis) {
            val s = suffix[abi] ?: continue
            apks.firstOrNull { it.endsWith("-android-$s.apk") }?.let { return it }
        }
        return apks.firstOrNull { it.endsWith("-android.apk") } ?: apks.firstOrNull()
    }

    suspend fun check(): UpdateInfo? = withContext(Dispatchers.IO) {
        val req = Request.Builder().url(API).header("Accept", "application/vnd.github+json").build()
        val text = Jellyfin.defaultHttp.newCall(req).execute().use { if (it.isSuccessful) it.body.string() else null }
            ?: return@withContext null
        val json = Json.parseToJsonElement(text).jsonObject
        val tag = json["tag_name"]?.jsonPrimitive?.content ?: return@withContext null
        val version = tag.trimStart('v')
        if (!isNewer(version, BuildConfig.VERSION_NAME)) return@withContext null
        val assets = json["assets"]?.jsonArray?.map { it.jsonObject } ?: emptyList()
        val name = pickAsset(assets.mapNotNull { (it as JsonObject)["name"]?.jsonPrimitive?.content }) ?: return@withContext null
        val url = assets.first { it["name"]?.jsonPrimitive?.content == name }["browser_download_url"]?.jsonPrimitive?.content
            ?: return@withContext null
        UpdateInfo(version, url, json["html_url"]?.jsonPrimitive?.content ?: url)
    }.also { available = it }
}
