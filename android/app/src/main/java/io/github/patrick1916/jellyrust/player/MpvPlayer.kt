package io.github.patrick1916.jellyrust.player

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Surface
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.jdtech.mpv.MPVLib
import dev.jdtech.mpv.MPVLib.MpvFormat
import io.github.patrick1916.jellyrust.data.Settings
import io.github.patrick1916.jellyrust.data.SubtitleMode
import java.util.Locale

/** Eine Ton- oder Untertitelspur, wie mpv sie sieht. */
data class Track(
    val id: Int,
    val type: String,
    val title: String?,
    val lang: String?,
    val codec: String?,
    val channels: Int?,
    val isDefault: Boolean,
    val isForced: Boolean,
    val isExternal: Boolean,
    val selected: Boolean,
)

/**
 * Hülle um libmpv: Optionen, Oberfläche (Surface) und beobachtete
 * Eigenschaften als Compose-Zustand. mpv dekodiert per MediaCodec in
 * Hardware und fällt für alles andere (z. B. DTS, TrueHD, ASS-Untertitel,
 * exotische Videoformate) auf FFmpeg zurück.
 */
class MpvPlayer(
    context: Context,
    private val settings: Settings,
    backend: ((Context) -> MpvBackend)? = null,
) : MPVLib.EventObserver {
    private val main = Handler(Looper.getMainLooper())
    private val mpv: MpvBackend = backend?.invoke(context) ?: LibMpvBackend(context)

    var position by mutableDoubleStateOf(0.0)
        private set
    var duration by mutableDoubleStateOf(0.0)
        private set
    var paused by mutableStateOf(false)
        private set
    var buffering by mutableStateOf(true)
        private set
    var cacheAhead by mutableDoubleStateOf(0.0)
        private set
    var speed by mutableDoubleStateOf(1.0)
        private set
    var tracks by mutableStateOf<List<Track>>(emptyList())
        private set
    var videoInfo by mutableStateOf<String?>(null)
        private set
    var hwdecActive by mutableStateOf<String?>(null)
        private set
    var videoAspect by mutableDoubleStateOf(16.0 / 9.0)
        private set

    /** Wird nach dem Laden einer Datei aufgerufen. */
    var onFileLoaded: (() -> Unit)? = null

    /** Ende der Datei: true = regulär zu Ende, false = Fehler/Abbruch. */
    var onEndFile: ((Boolean) -> Unit)? = null

    private var surfaceAttached = false
    private val hwEnabled = settings.hardwareDecoding
    private var destroyed = false

    init {
        val o = { k: String, v: String ->
            val r = mpv.setOptionString(k, v)
            if (r < 0) Log.w(TAG, "mpv-Option $k=$v abgelehnt ($r)")
        }
        o("config", "no")
        o("profile", "fast")
        o("vo", "gpu")
        o("gpu-context", "android")
        o("opengl-es", "yes")
        if (hwEnabled) {
            o("hwdec", HWDEC_DIRECT)
            o("hwdec-codecs", "h264,hevc,mpeg4,mpeg2video,vp8,vp9,av1")
        } else {
            o("hwdec", "no")
        }
        o("ao", "audiotrack,opensles")
        if (settings.audioPassthrough) o("audio-spdif", "ac3,eac3,dts,dts-hd,truehd")
        // mpv lädt nur vom eigenen Jellyfin-Server, dessen Zertifikat die App
        // schon über Android geprüft hat; FFmpeg kennt hier keinen CA-Speicher.
        o("tls-verify", "no")
        o("cache", "yes")
        o("demuxer-max-bytes", "96MiB")
        o("demuxer-max-back-bytes", "32MiB")
        o("cache-pause-initial", "yes")
        o("keep-open", "no")
        o("idle", "yes")
        o("force-window", "no")
        o("input-default-bindings", "no")
        o("ytdl", "no")
        o("save-position-on-quit", "no")
        o("sub-auto", "no")
        // Untertitel (auch ASS/SSA) mit den Schriften des Systems.
        o("sub-fonts-dir", "/system/fonts")
        o("osd-fonts-dir", "/system/fonts")
        o("sub-font", "Roboto")
        o("sub-scale", String.format(Locale.ROOT, "%.2f", settings.subtitleScale / 100.0))
        o("sub-scale-with-window", "yes")
        o("sub-use-margins", "no")
        o("alang", settings.audioLanguages)
        o("slang", settings.subtitleLanguages)
        when (settings.subtitleMode) {
            SubtitleMode.Off -> o("sid", "no")
            SubtitleMode.Auto -> o("subs-with-matching-audio", "forced")
            SubtitleMode.Always -> o("subs-with-matching-audio", "yes")
        }
        o("audio-client-name", "JellyRust")
        mpv.init()

        mpv.addObserver(this)
        mpv.observeProperty("time-pos", MpvFormat.MPV_FORMAT_DOUBLE)
        mpv.observeProperty("duration", MpvFormat.MPV_FORMAT_DOUBLE)
        mpv.observeProperty("pause", MpvFormat.MPV_FORMAT_FLAG)
        mpv.observeProperty("paused-for-cache", MpvFormat.MPV_FORMAT_FLAG)
        mpv.observeProperty("seeking", MpvFormat.MPV_FORMAT_FLAG)
        mpv.observeProperty("demuxer-cache-time", MpvFormat.MPV_FORMAT_DOUBLE)
        mpv.observeProperty("speed", MpvFormat.MPV_FORMAT_DOUBLE)
        mpv.observeProperty("track-list", MpvFormat.MPV_FORMAT_NONE)
        mpv.observeProperty("aid", MpvFormat.MPV_FORMAT_NONE)
        mpv.observeProperty("sid", MpvFormat.MPV_FORMAT_NONE)
        mpv.observeProperty("hwdec-current", MpvFormat.MPV_FORMAT_STRING)
        mpv.observeProperty("video-params/aspect", MpvFormat.MPV_FORMAT_DOUBLE)
    }

    // ---- Oberfläche ----

    fun attachSurface(surface: Surface) {
        if (destroyed) return
        mpv.attachSurface(surface)
        mpv.setOptionString("force-window", "yes")
        mpv.setPropertyString("vo", "gpu")
        surfaceAttached = true
    }

    fun surfaceSize(width: Int, height: Int) {
        if (destroyed) return
        mpv.setPropertyString("android-surface-size", "${width}x$height")
    }

    fun detachSurface() {
        if (destroyed || !surfaceAttached) return
        mpv.setPropertyString("vo", "null")
        mpv.setOptionString("force-window", "no")
        mpv.detachSurface()
        surfaceAttached = false
    }

    // ---- Steuerung ----

    fun load(url: String, startSeconds: Double, videoHeight: Int? = null) {
        buffering = true
        position = startSeconds
        if (hwEnabled) mpv.setPropertyString("hwdec", hwdecFor(videoHeight))
        mpv.setPropertyString("start", if (startSeconds > 0) String.format(Locale.ROOT, "%.3f", startSeconds) else "none")
        mpv.command(arrayOf("loadfile", url, "replace"))
        mpv.setPropertyBoolean("pause", false)
    }

    fun addSubtitle(url: String, title: String?, lang: String?) {
        mpv.command(arrayOf("sub-add", url, "auto", title ?: "Extern", lang ?: ""))
    }

    fun pause(p: Boolean) = mpv.setPropertyBoolean("pause", p)
    fun togglePause() = pause(!paused)

    fun seekTo(seconds: Double) {
        val target = if (duration > 0) seconds.coerceIn(0.0, duration - 1) else seconds.coerceAtLeast(0.0)
        position = target
        mpv.command(arrayOf("seek", String.format(Locale.ROOT, "%.3f", target), "absolute"))
    }

    fun seekBy(delta: Double) = seekTo(position + delta)

    fun changeSpeed(s: Double) = mpv.setPropertyDouble("speed", s)

    fun selectAudio(id: Int) = mpv.setPropertyInt("aid", id)

    fun selectSubtitle(id: Int?) {
        if (id == null) mpv.setPropertyString("sid", "no") else mpv.setPropertyInt("sid", id)
    }

    fun stop() {
        if (!destroyed) mpv.command(arrayOf("stop"))
    }

    fun destroy() {
        if (destroyed) return
        destroyed = true
        mpv.removeObserver(this)
        runCatching { if (surfaceAttached) mpv.detachSurface() }
        mpv.destroy()
    }

    private fun readTracks(): List<Track> {
        val n = mpv.getPropertyInt("track-list/count") ?: return emptyList()
        return (0 until n).mapNotNull { i ->
            val p = "track-list/$i"
            val type = mpv.getPropertyString("$p/type") ?: return@mapNotNull null
            if (type != "audio" && type != "sub") return@mapNotNull null
            Track(
                id = mpv.getPropertyInt("$p/id") ?: return@mapNotNull null,
                type = type,
                title = mpv.getPropertyString("$p/title"),
                lang = mpv.getPropertyString("$p/lang"),
                codec = mpv.getPropertyString("$p/codec"),
                channels = mpv.getPropertyInt("$p/demux-channel-count"),
                isDefault = mpv.getPropertyBoolean("$p/default") ?: false,
                isForced = mpv.getPropertyBoolean("$p/forced") ?: false,
                isExternal = mpv.getPropertyBoolean("$p/external") ?: false,
                selected = mpv.getPropertyBoolean("$p/selected") ?: false,
            )
        }
    }

    private fun readVideoInfo(): String? {
        val codec = mpv.getPropertyString("video-codec") ?: return null
        val w = mpv.getPropertyInt("video-params/w")
        val h = mpv.getPropertyInt("video-params/h")
        val hw = mpv.getPropertyString("hwdec-current")?.takeIf { it != "no" && it.isNotBlank() }
        val size = if (w != null && h != null) "${w}×$h" else null
        return listOfNotNull(codec, size, if (hw != null) "Hardware ($hw)" else "Software").joinToString(" · ")
    }

    // ---- Ereignisse von mpv (eigener Thread) ----

    override fun eventProperty(property: String) {
        when (property) {
            "track-list", "aid", "sid" -> {
                val t = readTracks()
                main.post { tracks = t }
            }
        }
    }

    override fun eventProperty(property: String, value: Boolean) {
        main.post {
            when (property) {
                "pause" -> paused = value
                "paused-for-cache" -> buffering = value
                "seeking" -> if (!value) buffering = false
            }
        }
    }

    override fun eventProperty(property: String, value: Long) {}

    override fun eventProperty(property: String, value: Double) {
        main.post {
            when (property) {
                "time-pos" -> {
                    position = value
                    if (buffering && value > 0) buffering = mpv.getPropertyBoolean("paused-for-cache") ?: false
                }
                "duration" -> duration = value
                "demuxer-cache-time" -> cacheAhead = value
                "speed" -> speed = value
                "video-params/aspect" -> if (value > 0) videoAspect = value
            }
        }
    }

    override fun eventProperty(property: String, value: String) {
        if (property == "hwdec-current") {
            val info = readVideoInfo()
            main.post {
                hwdecActive = value
                videoInfo = info
            }
        }
    }

    override fun event(eventId: Int) {
        when (eventId) {
            MPVLib.MpvEvent.MPV_EVENT_FILE_LOADED -> {
                val t = readTracks()
                main.post {
                    tracks = t
                    onFileLoaded?.invoke()
                }
            }
            MPVLib.MpvEvent.MPV_EVENT_PLAYBACK_RESTART -> main.post { buffering = false }
            MPVLib.MpvEvent.MPV_EVENT_VIDEO_RECONFIG -> {
                // Höhe war vorher unbekannt (z. B. Transkodierung): jetzt korrigieren.
                if (hwEnabled && mpv.getPropertyString("hwdec-current") == "mediacodec") {
                    val h = mpv.getPropertyInt("video-params/h")
                    if (hwdecFor(h) == HWDEC_COPY) mpv.setPropertyString("hwdec", HWDEC_COPY)
                }
                val info = readVideoInfo()
                main.post { videoInfo = info }
            }
        }
    }

    override fun eventEndFile(reason: Int, error: Int) {
        main.post {
            when (reason) {
                MPVLib.MpvEndFileReason.MPV_END_FILE_REASON_EOF -> onEndFile?.invoke(true)
                MPVLib.MpvEndFileReason.MPV_END_FILE_REASON_ERROR -> {
                    Log.w(TAG, "mpv: Wiedergabefehler $error")
                    onEndFile?.invoke(false)
                }
            }
        }
    }

    companion object {
        private const val TAG = "JellyRust"
        const val HWDEC_DIRECT = "mediacodec,mediacodec-copy"
        const val HWDEC_COPY = "mediacodec-copy,mediacodec"

        /**
         * Die direkte Ausgabe (mediacodec über AImageReader) übernimmt den
         * Zuschnitt des Decoders nicht: Der Decoder legt Bilder in Puffern ab,
         * deren Höhe auf 16 oder 32 Zeilen aufgerundet ist (1080 -> 1088), und
         * mpv zeigt diese leeren Zeilen als grünen Balken am unteren Rand (vor
         * allem auf Fire TV). Bei solchen Höhen nehmen wir den Kopier-Pfad, der
         * den Zuschnitt beachtet. 4K bleibt auf dem schnellen Pfad, weil das
         * Kopieren dort schwache Geräte überfordert.
         */
        fun hwdecFor(height: Int?): String = when {
            height == null || height <= 0 -> HWDEC_DIRECT
            height % 16 != 0 -> HWDEC_COPY
            height % 32 != 0 && height <= 1440 -> HWDEC_COPY
            else -> HWDEC_DIRECT
        }
    }
}

/** Die von [MpvPlayer] genutzten Aufrufe von libmpv (für Tests austauschbar). */
interface MpvBackend {
    fun setOptionString(name: String, value: String): Int
    fun init()
    fun destroy()
    fun attachSurface(surface: Surface)
    fun detachSurface()
    fun command(args: Array<String>)
    fun getPropertyInt(name: String): Int?
    fun getPropertyBoolean(name: String): Boolean?
    fun getPropertyString(name: String): String?
    fun setPropertyInt(name: String, value: Int)
    fun setPropertyDouble(name: String, value: Double)
    fun setPropertyBoolean(name: String, value: Boolean)
    fun setPropertyString(name: String, value: String)
    fun observeProperty(name: String, format: Int)
    fun addObserver(o: MPVLib.EventObserver)
    fun removeObserver(o: MPVLib.EventObserver)
}

private class LibMpvBackend(context: Context) : MpvBackend {
    private val lib: MPVLib = MPVLib.create(context.applicationContext)
        ?: throw IllegalStateException("mpv konnte nicht gestartet werden.")

    override fun setOptionString(name: String, value: String) = lib.setOptionString(name, value)
    override fun init() = lib.init()
    override fun destroy() = lib.destroy()
    override fun attachSurface(surface: Surface) = lib.attachSurface(surface)
    override fun detachSurface() = lib.detachSurface()
    override fun command(args: Array<String>) = lib.command(args)
    override fun getPropertyInt(name: String) = lib.getPropertyInt(name)
    override fun getPropertyBoolean(name: String) = lib.getPropertyBoolean(name)
    override fun getPropertyString(name: String) = lib.getPropertyString(name)
    override fun setPropertyInt(name: String, value: Int) = lib.setPropertyInt(name, value)
    override fun setPropertyDouble(name: String, value: Double) = lib.setPropertyDouble(name, value)
    override fun setPropertyBoolean(name: String, value: Boolean) = lib.setPropertyBoolean(name, value)
    override fun setPropertyString(name: String, value: String) = lib.setPropertyString(name, value)
    override fun observeProperty(name: String, format: Int) = lib.observeProperty(name, format)
    override fun addObserver(o: MPVLib.EventObserver) = lib.addObserver(o)
    override fun removeObserver(o: MPVLib.EventObserver) = lib.removeObserver(o)
}
