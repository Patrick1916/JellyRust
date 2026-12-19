package io.github.patrick1916.jellyrust.player

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.patrick1916.jellyrust.api.Item
import io.github.patrick1916.jellyrust.api.Jellyfin
import io.github.patrick1916.jellyrust.api.MediaSegment
import io.github.patrick1916.jellyrust.api.MediaSource
import io.github.patrick1916.jellyrust.api.TrickplayInfo
import io.github.patrick1916.jellyrust.api.secondsToTicks
import io.github.patrick1916.jellyrust.api.ticksToSeconds
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.data.Settings
import io.github.patrick1916.jellyrust.ui.components.Refresh
import io.github.patrick1916.jellyrust.ui.components.userMessage
import io.github.patrick1916.jellyrust.ui.episodeCode
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** Trickplay-Vorschaubilder einer Medienquelle. */
data class Trickplay(val itemId: String, val sourceId: String, val width: Int, val info: TrickplayInfo)

/** Laufende Wiedergabe eines Titels. */
data class Playing(
    val item: Item,
    val source: MediaSource,
    val playSessionId: String?,
    val playMethod: String,
    val segments: List<MediaSegment>,
    val trickplay: Trickplay?,
    val next: Item?,
)

/**
 * Ablauf der Wiedergabe: PlaybackInfo holen, Stream an mpv geben,
 * Fortschritt an Jellyfin melden, Intro/Abspann erkennen und die nächste
 * Folge starten.
 */
class PlayerController(
    private val api: Jellyfin,
    val player: MpvPlayer,
    private val settings: Settings,
    private val scope: CoroutineScope,
    private val onFinished: () -> Unit,
) {
    var playing by mutableStateOf<Playing?>(null)
        private set
    var error by mutableStateOf<String?>(null)
        private set
    var loading by mutableStateOf(true)
        private set

    /** Sekunden bis zur nächsten Folge; null = kein Countdown. */
    var countdown by mutableStateOf<Int?>(null)
        private set
    var nextDismissed by mutableStateOf(false)
        private set
    var autoplayNext = true
        private set

    private var progressJob: Job? = null
    private var countdownJob: Job? = null
    private var skippedIntro = false
    private var reportedStart = false

    init {
        player.onFileLoaded = { onLoaded() }
        player.onEndFile = { ok -> onEnded(ok) }
        scope.launch { autoplayNext = runCatching { api.nextEpisodeAutoPlay() }.getOrDefault(true) }
    }

    val title: String
        get() {
            val it = playing?.item ?: return ""
            return if (it.type == "Episode") it.seriesName ?: it.name else it.name
        }

    val subtitle: String?
        get() {
            val it = playing?.item ?: return null
            return if (it.type == "Episode") listOfNotNull(episodeCode(it), it.name).joinToString(" · ") else it.productionYear?.toString()
        }

    /** Startet einen Titel. startTicks == null: an der gespeicherten Stelle. */
    fun start(itemId: String, startTicks: Long?) {
        scope.launch {
            stopCurrent()
            loading = true
            error = null
            countdown = null
            nextDismissed = false
            skippedIntro = false
            reportedStart = false
            try {
                val item = api.playbackItem(itemId)
                val ud = item.userData
                val start = startTicks ?: if (ud != null && !ud.played) ud.playbackPositionTicks else 0L
                val info = api.playbackInfo(itemId, start.takeIf { it > 0 })
                info.errorCode?.let { throw IllegalStateException("Server lehnt die Wiedergabe ab ($it).") }
                val source = info.mediaSources.firstOrNull() ?: throw IllegalStateException("Keine Medienquelle gefunden.")
                val (url, method) = api.streamUrl(itemId, source, info.playSessionId)
                val segments = api.mediaSegments(itemId)
                val trick = item.trickplay[source.id]?.let { byWidth ->
                    // Kleinstes Format ab 240 px Breite reicht für die Vorschau.
                    val entry = byWidth.entries.sortedBy { it.key.toIntOrNull() ?: 0 }
                        .firstOrNull { (it.key.toIntOrNull() ?: 0) >= 240 } ?: byWidth.entries.firstOrNull()
                    entry?.let { Trickplay(itemId, source.id, it.key.toInt(), it.value) }
                }
                val next = if (item.type == "Episode" && item.seriesId != null) {
                    runCatching {
                        api.episodes(item.seriesId, startItemId = item.id, limit = 2).items
                            .dropWhile { it.id != item.id }.getOrNull(1)
                    }.getOrNull()
                } else null
                playing = Playing(item, source, info.playSessionId, method, segments, trick, next)
                val height = source.mediaStreams.firstOrNull { it.type == "Video" }?.height
                player.load(url, start.ticksToSeconds(), height)
                // Externe Untertitel (z. B. .srt neben der Datei) nachladen.
                if (method != "Transcode") {
                    pendingSubs = source.mediaStreams.filter { it.type == "Subtitle" && it.isExternal && it.deliveryUrl != null }
                        .map { Triple(api.deliveryUrl(it.deliveryUrl!!), it.displayTitle ?: it.title, it.language) }
                }
            } catch (e: Exception) {
                loading = false
                error = e.userMessage()
            }
        }
    }

    private var pendingSubs: List<Triple<String, String?, String?>> = emptyList()

    private fun onLoaded() {
        loading = false
        pendingSubs.forEach { (url, title, lang) -> runCatching { player.addSubtitle(url, title, lang) } }
        pendingSubs = emptyList()
        val p = playing ?: return
        if (!reportedStart) {
            reportedStart = true
            scope.launch { runCatching { api.reportStart(report(p)) } }
        }
        progressJob?.cancel()
        progressJob = scope.launch {
            var lastReport = 0L
            while (isActive) {
                delay(1000)
                tick()
                val now = System.currentTimeMillis()
                if (now - lastReport >= 10_000) {
                    lastReport = now
                    playing?.let { cur -> runCatching { api.reportProgress(report(cur)) } }
                }
            }
        }
    }

    /** Läuft jede Sekunde: Intro automatisch überspringen, Countdown starten. */
    private fun tick() {
        val p = playing ?: return
        val pos = player.position
        if (settings.autoSkipIntro && !skippedIntro) {
            introSegment(pos)?.let {
                skippedIntro = true
                player.seekTo(it.endTicks.ticksToSeconds())
            }
        }
        if (p.next != null && autoplayNext && !nextDismissed && countdown == null && showNextUp()) {
            startCountdown()
        }
    }

    fun introSegment(pos: Double = player.position): MediaSegment? =
        playing?.segments?.firstOrNull {
            (it.type == "Intro" || it.type == "Introduction" || it.type == "Recap" || it.type == "Preview") &&
                pos >= it.startTicks.ticksToSeconds() && pos < it.endTicks.ticksToSeconds() - 1
        }

    fun creditsSegment(pos: Double = player.position): MediaSegment? =
        playing?.segments?.firstOrNull {
            (it.type == "Outro" || it.type == "Credits") &&
                pos >= it.startTicks.ticksToSeconds() && pos < it.endTicks.ticksToSeconds() - 1
        }

    /** „Nächste Folge“ zeigen: im Abspann oder in den letzten 30 Sekunden. */
    fun showNextUp(): Boolean {
        val p = playing ?: return false
        if (p.next == null || nextDismissed) return false
        val d = player.duration
        if (d <= 0) return false
        return creditsSegment() != null || (d > 300 && d - player.position <= 30)
    }

    fun skipSegment(seg: MediaSegment) {
        val end = seg.endTicks.ticksToSeconds()
        if (player.duration > 0 && end >= player.duration - 2 && playing?.next != null) {
            playNext()
        } else {
            player.seekTo(end)
        }
    }

    private fun startCountdown() {
        countdownJob?.cancel()
        countdownJob = scope.launch {
            for (s in 10 downTo 1) {
                countdown = s
                delay(1000)
                if (player.paused) {
                    // Pausiert: Countdown anhalten, bis es weitergeht.
                    while (player.paused && isActive) delay(300)
                }
            }
            countdown = null
            playNext()
        }
    }

    fun dismissNext() {
        countdownJob?.cancel()
        countdown = null
        nextDismissed = true
    }

    fun playNext() {
        val next = playing?.next ?: return
        countdownJob?.cancel()
        countdown = null
        start(next.id, 0L)
    }

    private fun onEnded(ok: Boolean) {
        val p = playing
        if (!ok) {
            if (p != null) error = "Die Wiedergabe ist fehlgeschlagen. Ist das Format beschädigt oder die Verbindung weg?"
            return
        }
        if (p?.next != null && autoplayNext && !nextDismissed) {
            playNext()
        } else {
            onFinished()
        }
    }

    private fun report(p: Playing, positionSeconds: Double = player.position): JsonObject = buildJsonObject {
        put("ItemId", p.item.id)
        put("MediaSourceId", p.source.id)
        p.playSessionId?.let { put("PlaySessionId", it) }
        put("PositionTicks", positionSeconds.secondsToTicks())
        put("IsPaused", player.paused)
        put("PlayMethod", p.playMethod)
        put("CanSeek", true)
    }

    /** Meldet das Ende der aktuellen Wiedergabe an den Server. */
    private suspend fun stopCurrent() {
        progressJob?.cancel()
        countdownJob?.cancel()
        val p = playing ?: return
        val r = report(p)
        playing = null
        withContext(NonCancellable) {
            runCatching { api.reportStopped(r) }
            if (p.playMethod == "Transcode") p.playSessionId?.let { runCatching { api.stopEncoding(it) } }
        }
        Refresh.bump()
    }

    /** Beim Schließen des Players. */
    fun close() {
        // Die Activity endet gerade; die Meldung läuft im App-Bereich weiter.
        Session.appScope.launch { stopCurrent() }
    }

    fun pauseReport() {
        playing?.let { p -> scope.launch { runCatching { api.reportProgress(report(p)) } } }
    }
}
