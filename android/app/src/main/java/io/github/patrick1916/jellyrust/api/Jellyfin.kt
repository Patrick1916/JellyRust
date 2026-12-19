package io.github.patrick1916.jellyrust.api

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNamingStrategy
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import okhttp3.Call
import okhttp3.Callback
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import java.io.IOException
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

/** Jellyfin schreibt Felder in PascalCase ("RunTimeTicks"). */
@OptIn(ExperimentalSerializationApi::class)
private object PascalCase : JsonNamingStrategy {
    override fun serialNameForJson(
        descriptor: kotlinx.serialization.descriptors.SerialDescriptor,
        elementIndex: Int,
        serialName: String,
    ): String = serialName.replaceFirstChar { it.uppercaseChar() }
}

@OptIn(ExperimentalSerializationApi::class)
val JellyfinJson = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
    coerceInputValues = true
    namingStrategy = PascalCase
}

class ApiException(val status: Int, message: String, cause: Throwable? = null) : IOException(message, cause)

/** Verständliche Meldung samt Ursache, damit Verbindungsprobleme eingrenzbar sind. */
fun connectionMessage(e: IOException): String {
    var root: Throwable = e
    while (root.cause != null && root.cause !== root) root = root.cause!!
    val detail = "${root.javaClass.simpleName}: ${root.message ?: ""}".trim().trimEnd(':')
    return when {
        e is javax.net.ssl.SSLException || TrustedCerts.isCertificateProblem(e) ->
            "Dem Zertifikat des Servers wird nicht vertraut. ($detail)"
        e is java.net.UnknownHostException ->
            "Servername nicht gefunden. Adresse prüfen. ($detail)"
        e is java.net.SocketTimeoutException || e is java.net.ConnectException ->
            "Server antwortet nicht. Adresse, Port (meist 8096) und Netzwerk prüfen. ($detail)"
        else -> "Server nicht erreichbar. Adresse und Netzwerk prüfen. ($detail)"
    }
}

/** Angaben zum Gerät für den Authorization-Header. */
data class ClientInfo(
    val client: String,
    val device: String,
    val deviceId: String,
    val version: String,
)

/**
 * Schlanker Client für Jellyfin 12. Entspricht in den genutzten Endpunkten
 * crates/jf-api der Desktop-App und tizen/src/api.ts der TV-App.
 */
class Jellyfin(
    val server: String,
    private val info: ClientInfo,
    var token: String = "",
    var userId: String = "",
    private val http: OkHttpClient = defaultHttp,
) {
    companion object {
        val defaultHttp: OkHttpClient = OkHttpClient.Builder()
            .sslSocketFactory(TrustedCerts.sslContext().socketFactory, TrustedCerts.trustManager)
            .hostnameVerifier(TrustedCerts.hostnameVerifier)
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(30, TimeUnit.SECONDS)
            .build()

        private const val LIST_FIELDS = "PrimaryImageAspectRatio,Overview,Genres"
        private const val IMAGE_TYPES = "Primary,Backdrop,Thumb,Logo"
        private val JSON_TYPE = "application/json".toMediaType()

        /** "jelly.local:8096" -> "http://jelly.local:8096", ohne Schrägstrich am Ende. */
        /** Dieselbe Adresse mit Port 8096, falls keiner angegeben war; sonst null. */
        fun withDefaultPort(url: String): String? {
            val u = url.toHttpUrlOrNull() ?: return null
            if (u.port != HttpUrl.defaultPort(u.scheme)) return null
            val path = u.encodedPath.trimEnd('/')
            return "http://${u.host}:8096$path"
        }

        fun normalizeServerUrl(input: String): String {
            var s = input.trim()
            require(s.isNotEmpty()) { "Bitte eine Serveradresse eingeben." }
            if (!Regex("^https?://", RegexOption.IGNORE_CASE).containsMatchIn(s)) s = "http://$s"
            val u = try {
                s.toHttpUrl()
            } catch (e: IllegalArgumentException) {
                throw IllegalArgumentException("Die Serveradresse ist ungültig.")
            }
            var path = u.encodedPath.trimEnd('/')
            // Wer die Adresse aus dem Browser kopiert, bringt oft /web/ mit.
            path = path.replace(Regex("/web(/index\\.html)?$", RegexOption.IGNORE_CASE), "")
            val port = if (u.port == HttpUrl.defaultPort(u.scheme)) "" else ":${u.port}"
            return "${u.scheme}://${u.host}$port$path"
        }

        fun authHeader(info: ClientInfo, token: String?): String {
            fun esc(v: String) = v.replace("\"", "'")
            val sb = StringBuilder()
            sb.append("MediaBrowser Client=\"${esc(info.client)}\", Device=\"${esc(info.device)}\", ")
            sb.append("DeviceId=\"${esc(info.deviceId)}\", Version=\"${esc(info.version)}\"")
            if (!token.isNullOrEmpty()) sb.append(", Token=\"${esc(token)}\"")
            return sb.toString()
        }
    }

    fun authHeader(): String = authHeader(info, token)

    fun url(path: String, query: Map<String, Any?> = emptyMap()): String {
        val b = (server + path).toHttpUrl().newBuilder()
        for ((k, v) in query) {
            if (v == null) continue
            val s = v.toString()
            if (s.isEmpty()) continue
            b.addQueryParameter(k, s)
        }
        return b.build().toString()
    }

    private suspend fun execute(req: Request): Response = suspendCancellableCoroutine { cont ->
        val call = http.newCall(req)
        cont.invokeOnCancellation { call.cancel() }
        call.enqueue(object : Callback {
            override fun onFailure(call: Call, e: IOException) {
                if (cont.isActive) cont.resumeWithException(ApiException(0, connectionMessage(e), e))
            }

            override fun onResponse(call: Call, response: Response) {
                cont.resume(response)
            }
        })
    }

    private suspend fun raw(
        method: String,
        path: String,
        query: Map<String, Any?> = emptyMap(),
        body: JsonElement? = null,
    ): String {
        val reqBody = when {
            body != null -> body.toString().toRequestBody(JSON_TYPE)
            method == "POST" -> "{}".toRequestBody(JSON_TYPE)
            else -> null
        }
        val req = Request.Builder()
            .url(url(path, query))
            .header("Authorization", authHeader())
            .header("Accept", "application/json")
            .method(method, reqBody)
            .build()
        val resp = execute(req)
        return withContext(Dispatchers.IO) {
            resp.use {
                if (!it.isSuccessful) {
                    if (it.code == 401) throw ApiException(401, "Anmeldung abgelaufen oder falsch.")
                    throw ApiException(it.code, "Server meldet Fehler ${it.code}.")
                }
                it.body.string()
            }
        }
    }

    private suspend inline fun <reified T> get(path: String, query: Map<String, Any?> = emptyMap()): T =
        decode(raw("GET", path, query))

    private suspend inline fun <reified T> post(
        path: String,
        body: JsonElement? = null,
        query: Map<String, Any?> = emptyMap(),
    ): T = decode(raw("POST", path, query, body))

    private suspend fun send(method: String, path: String, query: Map<String, Any?> = emptyMap(), body: JsonElement? = null) {
        raw(method, path, query, body)
    }

    private inline fun <reified T> decode(text: String): T {
        if (T::class == Unit::class) return Unit as T
        return withDecodeError { JellyfinJson.decodeFromString<T>(text.ifEmpty { "null" }) }
    }

    private inline fun <T> withDecodeError(block: () -> T): T = try {
        block()
    } catch (e: kotlinx.serialization.SerializationException) {
        throw ApiException(0, "Antwort des Servers nicht lesbar: ${e.message}")
    } catch (e: IllegalArgumentException) {
        throw ApiException(0, "Antwort des Servers nicht lesbar: ${e.message}")
    }

    // ---- Anmeldung ----

    suspend fun publicInfo(): PublicSystemInfo = get("/System/Info/Public")

    suspend fun authenticate(username: String, password: String): AuthResult {
        val r: AuthResult = post("/Users/AuthenticateByName", buildJsonObject {
            put("Username", username)
            put("Pw", password)
        })
        token = r.accessToken
        userId = r.user.id
        return r
    }

    suspend fun quickConnectEnabled(): Boolean = try {
        get<Boolean>("/QuickConnect/Enabled")
    } catch (e: ApiException) {
        false
    }

    suspend fun quickConnectInitiate(): QuickConnectState = post("/QuickConnect/Initiate")

    suspend fun quickConnectStatus(secret: String): QuickConnectState =
        get("/QuickConnect/Connect", mapOf("secret" to secret))

    suspend fun authenticateQuickConnect(secret: String): AuthResult {
        val r: AuthResult = post("/Users/AuthenticateWithQuickConnect", buildJsonObject { put("Secret", secret) })
        token = r.accessToken
        userId = r.user.id
        return r
    }

    suspend fun logout() = send("POST", "/Sessions/Logout")

    suspend fun currentUser(): User = get("/Users/Me")

    /** Benutzereinstellungen (gelten auf allen Geräten), roh als JSON. */
    suspend fun userConfiguration(): JsonObject {
        val me: JsonObject = JellyfinJson.parseToJsonElement(raw("GET", "/Users/Me")).jsonObject
        return me["Configuration"]?.jsonObject ?: JsonObject(emptyMap())
    }

    suspend fun nextEpisodeAutoPlay(): Boolean =
        (userConfiguration()["EnableNextEpisodeAutoPlay"] as? JsonPrimitive)?.boolean ?: true

    suspend fun setNextEpisodeAutoPlay(enabled: Boolean) {
        val cfg = userConfiguration().toMutableMap()
        cfg["EnableNextEpisodeAutoPlay"] = JsonPrimitive(enabled)
        send("POST", "/Users/Configuration", mapOf("userId" to userId), JsonObject(cfg))
    }

    // ---- Bibliothek ----

    suspend fun views(): ItemsResult = get("/UserViews", mapOf("userId" to userId))

    suspend fun items(query: Map<String, Any?>): ItemsResult = get(
        "/Items",
        mapOf(
            "userId" to userId,
            "enableImageTypes" to IMAGE_TYPES,
            "imageTypeLimit" to 1,
            "fields" to LIST_FIELDS,
        ) + query,
    )

    suspend fun item(id: String): Item = get(
        "/Items/$id",
        mapOf("userId" to userId),
    )

    suspend fun resume(limit: Int = 20): ItemsResult = get(
        "/UserItems/Resume",
        mapOf(
            "userId" to userId, "limit" to limit, "mediaTypes" to "Video",
            "fields" to LIST_FIELDS, "enableImageTypes" to IMAGE_TYPES, "imageTypeLimit" to 1,
        ),
    )

    suspend fun nextUp(limit: Int = 20, seriesId: String? = null, resumable: Boolean = false): ItemsResult = get(
        "/Shows/NextUp",
        mapOf(
            "userId" to userId, "limit" to limit, "seriesId" to seriesId,
            "fields" to LIST_FIELDS, "enableImageTypes" to IMAGE_TYPES, "imageTypeLimit" to 1,
            "enableResumable" to resumable,
        ),
    )

    suspend fun latest(parentId: String, limit: Int = 24): List<Item> = get(
        "/Items/Latest",
        mapOf(
            "userId" to userId, "parentId" to parentId, "limit" to limit,
            "fields" to LIST_FIELDS, "enableImageTypes" to IMAGE_TYPES, "imageTypeLimit" to 1,
        ),
    )

    suspend fun seasons(seriesId: String): ItemsResult =
        get("/Shows/$seriesId/Seasons", mapOf("userId" to userId, "fields" to "ChildCount"))

    suspend fun episodes(seriesId: String, seasonId: String? = null, startItemId: String? = null, limit: Int? = null): ItemsResult = get(
        "/Shows/$seriesId/Episodes",
        mapOf(
            "userId" to userId, "seasonId" to seasonId, "startItemId" to startItemId, "limit" to limit,
            "fields" to "Overview,PrimaryImageAspectRatio", "enableImageTypes" to "Primary,Thumb", "imageTypeLimit" to 1,
        ),
    )

    suspend fun similar(id: String, limit: Int = 16): ItemsResult =
        get("/Items/$id/Similar", mapOf("userId" to userId, "limit" to limit, "fields" to LIST_FIELDS))

    suspend fun search(term: String, limit: Int = 40): ItemsResult = items(
        mapOf(
            "searchTerm" to term, "includeItemTypes" to "Movie,Series,Episode,BoxSet",
            "recursive" to true, "limit" to limit,
        ),
    )

    suspend fun searchPeople(term: String, limit: Int = 20): ItemsResult =
        get("/Persons", mapOf("userId" to userId, "searchTerm" to term, "limit" to limit, "enableImageTypes" to "Primary"))

    suspend fun setFavorite(id: String, favorite: Boolean): UserData =
        decode(raw(if (favorite) "POST" else "DELETE", "/UserFavoriteItems/$id", mapOf("userId" to userId)))

    suspend fun setPlayed(id: String, played: Boolean): UserData =
        decode(raw(if (played) "POST" else "DELETE", "/UserPlayedItems/$id", mapOf("userId" to userId)))

    // ---- Bilder (ohne Anmeldung abrufbar) ----

    fun imageUrl(id: String, type: String, tag: String?, width: Int? = null, height: Int? = null): String =
        url(
            "/Items/$id/Images/$type",
            mapOf("tag" to tag, "fillWidth" to width, "fillHeight" to height, "quality" to 90),
        )

    fun userImageUrl(user: User, size: Int = 128): String? =
        user.primaryImageTag?.let {
            url("/UserImage", mapOf("userId" to user.id, "tag" to it, "fillHeight" to size, "quality" to 90))
        }

    // ---- Wiedergabe ----

    suspend fun playbackInfo(id: String, startTicks: Long?, maxBitrate: Long? = null): PlaybackInfo = post(
        "/Items/$id/PlaybackInfo",
        buildJsonObject {
            put("UserId", userId)
            if (startTicks != null) put("StartTimeTicks", startTicks)
            if (maxBitrate != null) put("MaxStreamingBitrate", maxBitrate)
            put("AutoOpenLiveStream", true)
            put("EnableDirectPlay", true)
            put("EnableDirectStream", true)
            put("EnableTranscoding", true)
            put("AllowVideoStreamCopy", true)
            put("AllowAudioStreamCopy", true)
            put("DeviceProfile", DeviceProfiles.mpv())
        },
        mapOf("userId" to userId),
    )

    /** Ganzes Element mit Kapiteln, Medienquellen und Trickplay-Daten. */
    suspend fun playbackItem(id: String): Item =
        get("/Items/$id", mapOf("userId" to userId, "fields" to "Trickplay,Chapters,MediaSources,Overview"))

    suspend fun mediaSegments(id: String): List<MediaSegment> = try {
        get<MediaSegments>("/MediaSegments/$id").items
    } catch (e: ApiException) {
        emptyList()
    }

    fun trickplayTileUrl(itemId: String, width: Int, index: Int, sourceId: String): String =
        url("/Videos/$itemId/Trickplay/$width/$index.jpg", mapOf("mediaSourceId" to sourceId, "ApiKey" to token))

    /** Direkte Datei (Direct Play) oder die HLS-Adresse des Servers. */
    fun streamUrl(itemId: String, source: MediaSource, playSessionId: String?): Pair<String, String> {
        if (source.supportsDirectPlay || source.supportsDirectStream) {
            val u = url(
                "/Videos/$itemId/stream",
                mapOf(
                    "static" to true,
                    "mediaSourceId" to source.id,
                    "tag" to source.eTag,
                    "playSessionId" to playSessionId,
                    "deviceId" to info.deviceId,
                    "ApiKey" to token,
                ),
            )
            return u to (if (source.supportsDirectPlay) "DirectPlay" else "DirectStream")
        }
        val t = source.transcodingUrl ?: throw ApiException(0, "Der Server bietet für diesen Titel keine abspielbare Quelle an.")
        var u = server + t
        if (!Regex("[?&](api_key|ApiKey)=", RegexOption.IGNORE_CASE).containsMatchIn(u)) {
            u += (if (u.contains('?')) "&" else "?") + "ApiKey=" + token
        }
        return u to "Transcode"
    }

    /** Absolute Adresse einer externen Untertitelspur. */
    fun deliveryUrl(path: String): String {
        var u = if (path.startsWith("http")) path else server + path
        if (!Regex("[?&](api_key|ApiKey)=", RegexOption.IGNORE_CASE).containsMatchIn(u)) {
            u += (if (u.contains('?')) "&" else "?") + "ApiKey=" + token
        }
        return u
    }

    suspend fun reportStart(r: JsonObject) = send("POST", "/Sessions/Playing", body = r)
    suspend fun reportProgress(r: JsonObject) = send("POST", "/Sessions/Playing/Progress", body = r)
    suspend fun reportStopped(r: JsonObject) = send("POST", "/Sessions/Playing/Stopped", body = r)

    suspend fun stopEncoding(playSessionId: String) =
        send("DELETE", "/Videos/ActiveEncodings", mapOf("deviceId" to info.deviceId, "playSessionId" to playSessionId))
}

/** Geräteprofile für PlaybackInfo. */
object DeviceProfiles {
    /**
     * mpv dekodiert praktisch jedes Format selbst (Hardware über MediaCodec,
     * sonst Software über FFmpeg). Deshalb Direct Play für alles; als Rückfall
     * nur HLS mit H.264/HEVC, falls der Server z. B. wegen Bitratengrenzen
     * umwandeln muss.
     */
    fun mpv(): JsonObject = buildJsonObject {
        put("Name", "JellyRust Android mpv")
        put("MaxStreamingBitrate", 400_000_000)
        put("MaxStaticBitrate", 400_000_000)
        put("DirectPlayProfiles", JsonArray(listOf(
            buildJsonObject { put("Type", "Video") },
            buildJsonObject { put("Type", "Audio") },
        )))
        put("TranscodingProfiles", JsonArray(listOf(
            buildJsonObject {
                put("Type", "Video")
                put("Container", "ts")
                put("VideoCodec", "h264,hevc")
                put("AudioCodec", "aac,ac3,eac3,mp3,opus,flac")
                put("Protocol", "hls")
                put("Context", "Streaming")
                put("MaxAudioChannels", "8")
                put("BreakOnNonKeyFrames", true)
            },
        )))
        val subs = listOf("srt", "subrip", "ass", "ssa", "vtt", "webvtt", "pgs", "pgssub", "dvdsub", "dvbsub", "sub")
        put("SubtitleProfiles", JsonArray(subs.flatMap { f ->
            listOf("Embed", "External").map { m ->
                buildJsonObject {
                    put("Format", f)
                    put("Method", m)
                }
            }
        }))
    }
}

/** Hilfsfunktion: rohes JSON in ein Modell umwandeln. */
inline fun <reified T> JsonElement.decodeAs(): T = JellyfinJson.decodeFromJsonElement(this)
