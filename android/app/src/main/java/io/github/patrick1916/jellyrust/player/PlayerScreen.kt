package io.github.patrick1916.jellyrust.player

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.material3.ripple
import io.github.patrick1916.jellyrust.ui.components.JrButton
import io.github.patrick1916.jellyrust.ui.components.JrSecondaryButton
import io.github.patrick1916.jellyrust.ui.components.JrIconButton
import io.github.patrick1916.jellyrust.ui.components.CursorColor
import io.github.patrick1916.jellyrust.ui.components.OnCursorColor
import io.github.patrick1916.jellyrust.ui.components.requestFocusSoon
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.platform.LocalFocusManager
import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.foundation.focusGroup
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.graphics.drawable.toBitmap
import coil3.SingletonImageLoader
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import coil3.request.allowHardware
import coil3.toBitmap
import io.github.patrick1916.jellyrust.R
import io.github.patrick1916.jellyrust.api.ticksToSeconds
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.ui.JrColors
import io.github.patrick1916.jellyrust.ui.components.JrIcon
import io.github.patrick1916.jellyrust.ui.components.focusRing
import io.github.patrick1916.jellyrust.ui.components.thumbUrl
import io.github.patrick1916.jellyrust.ui.formatClock
import io.github.patrick1916.jellyrust.ui.languageName
import kotlinx.coroutines.delay
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.util.Locale

/** Sichtbarkeit der Bedienelemente; wird auch von Tasten in der Activity gesteuert. */
class PlayerUiState {
    var controlsVisible by mutableStateOf(true)
    var menu by mutableStateOf<Menu?>(null)
    val menuOpen get() = menu != null
    var lastInteraction by mutableStateOf(System.currentTimeMillis())
        private set
    var seekHint by mutableStateOf<Pair<Int, Long>?>(null)
        private set

    fun poke() {
        lastInteraction = System.currentTimeMillis()
    }

    fun show() {
        controlsVisible = true
        poke()
    }

    fun hide() {
        controlsVisible = false
    }

    fun toggle() {
        if (controlsVisible) hide() else show()
    }

    fun showSeekHint(seconds: Int) {
        val prev = seekHint
        val sum = if (prev != null && System.currentTimeMillis() - prev.second < 1200) prev.first + seconds else seconds
        seekHint = sum to System.currentTimeMillis()
    }

    fun clearSeekHint() {
        seekHint = null
    }
}

enum class Menu { Audio, Subtitles, Speed, Info }

private val speeds = listOf(0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0)

@Composable
fun PlayerScreen(c: PlayerController, ui: PlayerUiState, inPip: Boolean, onBack: () -> Unit) {
    val p = c.player

    // „Zurück“ schließt immer das oberste Element: Menü, Karte „Nächste Folge“,
    // Bedienelemente. Erst danach (oder beim Laden und bei Fehlern) endet der Player.
    val nextUp = c.showNextUp()
    BackHandler(enabled = !inPip && c.error == null && (ui.menuOpen || nextUp || (ui.controlsVisible && !c.loading))) {
        when {
            ui.menuOpen -> ui.menu = null
            nextUp -> c.dismissNext()
            else -> ui.hide()
        }
    }

    // Bedienelemente nach 4 Sekunden ohne Eingabe ausblenden (nur während der Wiedergabe).
    LaunchedEffect(ui.controlsVisible, ui.lastInteraction, p.paused, ui.menu) {
        if (ui.controlsVisible && !p.paused && ui.menu == null) {
            delay(4000)
            ui.hide()
        }
    }
    LaunchedEffect(ui.seekHint) {
        if (ui.seekHint != null) {
            delay(1200)
            ui.clearSeekHint()
        }
    }

    Box(Modifier.fillMaxSize().background(Color.Black)) {
        VideoSurface(p)

        // Gesten: Tippen blendet ein/aus, Doppeltippen links/rechts spult.
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val widthPx = constraints.maxWidth.toFloat()
            Box(
                Modifier.fillMaxSize().pointerInput(Unit) {
                    detectTapGestures(
                        onTap = { ui.toggle() },
                        onDoubleTap = { o ->
                            val s = Session.settings
                            when {
                                o.x < widthPx / 3 -> { p.seekBy(-s.seekBackSeconds.toDouble()); ui.showSeekHint(-s.seekBackSeconds) }
                                o.x > widthPx * 2 / 3 -> { p.seekBy(s.seekForwardSeconds.toDouble()); ui.showSeekHint(s.seekForwardSeconds) }
                                else -> p.togglePause()
                            }
                        },
                    )
                },
            )
        }

        if ((p.buffering || c.loading) && c.error == null) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator(color = Color.White, modifier = Modifier.size(if (inPip) 24.dp else 48.dp))
            }
        }

        if (inPip) return@Box

        ui.seekHint?.let { (s, _) ->
            Box(Modifier.fillMaxSize(), contentAlignment = if (s < 0) Alignment.CenterStart else Alignment.CenterEnd) {
                Text(
                    (if (s > 0) "+" else "−") + "${kotlin.math.abs(s)} s",
                    Modifier.padding(horizontal = 64.dp).clip(RoundedCornerShape(24.dp)).background(Color(0x99000000)).padding(horizontal = 18.dp, vertical = 10.dp),
                    color = Color.White, fontSize = 20.sp, fontWeight = FontWeight.SemiBold,
                )
            }
        }

        AnimatedVisibility(ui.controlsVisible && c.error == null, enter = fadeIn(), exit = fadeOut()) {
            Controls(c, ui, onBack)
        }

        // Intro/Abspann überspringen und nächste Folge, auch ohne Bedienelemente.
        SkipAndNext(c, ui)

        ui.menu?.let { MenuPanel(it, c, ui) }

        c.error?.let { msg ->
            Box(Modifier.fillMaxSize().background(Color(0xCC000000)), contentAlignment = Alignment.Center) {
                Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(16.dp), modifier = Modifier.padding(32.dp)) {
                    Text(msg, color = Color.White)
                    val focus = remember { FocusRequester() }
                    JrButton(onClick = onBack, modifier = Modifier.focusRequester(focus)) { Text("Schließen") }
                    LaunchedEffect(Unit) { focus.requestFocusSoon() }
                }
            }
        }
    }
}

@Composable
private fun VideoSurface(p: MpvPlayer) {
    AndroidView(
        factory = { ctx ->
            SurfaceView(ctx).apply {
                holder.addCallback(object : SurfaceHolder.Callback {
                    override fun surfaceCreated(holder: SurfaceHolder) = p.attachSurface(holder.surface)
                    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = p.surfaceSize(width, height)
                    override fun surfaceDestroyed(holder: SurfaceHolder) = p.detachSurface()
                })
            }
        },
        modifier = Modifier.fillMaxSize(),
    )
}

@Composable
private fun Controls(c: PlayerController, ui: PlayerUiState, onBack: () -> Unit) {
    val p = c.player
    val s = Session.settings
    val playFocus = remember { FocusRequester() }
    LaunchedEffect(Unit) { playFocus.requestFocusSoon() }
    // Schließt sich ein Menü oder die Karte „Nächste Folge“, ginge der Fokus verloren:
    // zurück auf den Knopf des Menüs bzw. auf Abspielen.
    val menuFocus = remember { Menu.entries.associateWith { FocusRequester() } }
    var lastMenu by remember { mutableStateOf<Menu?>(null) }
    LaunchedEffect(ui.menu) {
        val closed = lastMenu
        lastMenu = ui.menu
        if (ui.menu == null && closed != null) menuFocus.getValue(closed).requestFocusSoon()
    }
    val nextUp = c.showNextUp()
    var hadNextUp by remember { mutableStateOf(false) }
    LaunchedEffect(nextUp) {
        if (hadNextUp && !nextUp && !ui.menuOpen) playFocus.requestFocusSoon()
        hadNextUp = nextUp
    }

    Box(
        Modifier.fillMaxSize().background(
            Brush.verticalGradient(0f to Color(0xAA000000), 0.25f to Color(0x22000000), 0.7f to Color(0x22000000), 1f to Color(0xCC000000)),
        ),
    ) {
        // ---- oben ----
        Row(
            Modifier.fillMaxWidth().windowInsetsPadding(WindowInsets.safeDrawing).padding(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            CtrlButton(R.drawable.ic_arrow_back, "Zurück", onClick = onBack)
            Column(Modifier.weight(1f).padding(start = 8.dp)) {
                Text(c.title, color = Color.White, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                c.subtitle?.let { Text(it, color = JrColors.muted, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis) }
            }
            CtrlButton(R.drawable.ic_audio, "Tonspur", Modifier.focusRequester(menuFocus.getValue(Menu.Audio))) { ui.menu = Menu.Audio }
            CtrlButton(R.drawable.ic_subtitles, "Untertitel", Modifier.focusRequester(menuFocus.getValue(Menu.Subtitles))) { ui.menu = Menu.Subtitles }
            Box(
                Modifier.focusRing(RoundedCornerShape(18.dp)).clip(RoundedCornerShape(18.dp))
                    .focusRequester(menuFocus.getValue(Menu.Speed)).clickable { ui.menu = Menu.Speed }.padding(horizontal = 10.dp, vertical = 8.dp),
            ) {
                Text(String.format(Locale.GERMANY, "%.2g×", p.speed).replace(",0×", "×"), color = Color.White, fontWeight = FontWeight.SemiBold)
            }
            CtrlButton(R.drawable.ic_settings, "Info", Modifier.focusRequester(menuFocus.getValue(Menu.Info))) { ui.menu = Menu.Info }
        }

        // ---- Mitte ----
        Row(
            Modifier.align(Alignment.Center),
            horizontalArrangement = Arrangement.spacedBy(40.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            CtrlButton(R.drawable.ic_replay, "${s.seekBackSeconds} Sekunden zurück", size = 40.dp) {
                p.seekBy(-s.seekBackSeconds.toDouble()); ui.poke()
            }
            JrIconButton(
                onClick = { p.togglePause(); ui.poke() },
                modifier = Modifier.size(76.dp).focusRequester(playFocus),
                containerColor = Color(0x33FFFFFF), contentColor = Color.White,
            ) {
                JrIcon(if (p.paused) R.drawable.ic_play else R.drawable.ic_pause, if (p.paused) "Abspielen" else "Pause", size = 44.dp)
            }
            CtrlButton(R.drawable.ic_forward, "${s.seekForwardSeconds} Sekunden vor", size = 40.dp) {
                p.seekBy(s.seekForwardSeconds.toDouble()); ui.poke()
            }
        }

        // ---- unten ----
        Column(
            Modifier.align(Alignment.BottomCenter).fillMaxWidth().windowInsetsPadding(WindowInsets.safeDrawing).padding(horizontal = 16.dp, vertical = 8.dp),
        ) {
            SeekBar(c, ui)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("${formatClock(p.position)} / ${formatClock(p.duration)}", color = Color.White, style = MaterialTheme.typography.bodySmall)
                Spacer(Modifier.weight(1f))
                if (p.duration > 0) {
                    val remaining = ((p.duration - p.position) / p.speed).toLong().coerceAtLeast(0)
                    val end = LocalTime.now().plusSeconds(remaining).format(DateTimeFormatter.ofPattern("HH:mm"))
                    Text("Endet um $end", color = JrColors.muted, style = MaterialTheme.typography.bodySmall)
                }
                if (c.playing?.next != null) {
                    CtrlButton(R.drawable.ic_skip_next, "Nächste Folge", size = 26.dp) { c.playNext() }
                }
            }
        }
    }
}

@Composable
private fun CtrlButton(icon: Int, label: String, modifier: Modifier = Modifier, size: androidx.compose.ui.unit.Dp = 24.dp, onClick: () -> Unit) {
    JrIconButton(onClick = onClick, modifier = modifier.size(size + 24.dp), contentColor = Color.White) {
        JrIcon(icon, label, size = size)
    }
}

@Composable
private fun SeekBar(c: PlayerController, ui: PlayerUiState) {
    val p = c.player
    val s = Session.settings
    var dragging by remember { mutableStateOf<Float?>(null) }
    val duration = p.duration.coerceAtLeast(1.0).toFloat()
    val value = dragging ?: p.position.toFloat().coerceIn(0f, duration)
    val focusManager = LocalFocusManager.current
    // Fernbedienung: Links/Rechts verschiebt eine Vorschau (mit Trickplay-Bild),
    // gesprungen wird nach kurzer Pause oder mit OK. Hoch/Runter verlässt die Leiste.
    var keyTick by remember { mutableIntStateOf(0) }
    fun commit() {
        dragging?.let { p.seekTo(it.toDouble()) }
        dragging = null
    }
    LaunchedEffect(keyTick) {
        if (keyTick > 0) {
            delay(900)
            commit()
        }
    }
    val keys = Modifier.onPreviewKeyEvent { e ->
        val handled = e.key in seekKeys
        if (e.type != KeyEventType.KeyDown) return@onPreviewKeyEvent handled && e.key != Key.DirectionCenter && e.key != Key.Enter
        when (e.key) {
            Key.DirectionLeft, Key.DirectionRight -> {
                val repeat = e.nativeKeyEvent.repeatCount
                val base = if (e.key == Key.DirectionLeft) -s.seekBackSeconds else s.seekForwardSeconds
                val factor = when {
                    repeat > 20 -> 6
                    repeat > 8 -> 3
                    else -> 1
                }
                val start = dragging ?: p.position.toFloat()
                dragging = (start + base * factor).coerceIn(0f, duration)
                keyTick++
                ui.poke()
                true
            }
            Key.DirectionUp, Key.DirectionDown -> {
                commit()
                focusManager.moveFocus(if (e.key == Key.DirectionUp) FocusDirection.Up else FocusDirection.Down)
                true
            }
            Key.DirectionCenter, Key.Enter -> {
                if (dragging != null) { commit(); true } else false
            }
            else -> false
        }
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val trick = c.playing?.trickplay
        val drag = dragging
        if (drag != null && trick != null) {
            val previewW = 200.dp
            val maxW = maxWidth
            val x = (maxW * (drag / duration)) - previewW / 2
            val clamped = x.coerceIn(0.dp, (maxW - previewW).coerceAtLeast(0.dp))
            Column(Modifier.offset(x = clamped, y = (-130).dp), horizontalAlignment = Alignment.CenterHorizontally) {
                TrickplayPreview(trick, drag.toDouble(), Modifier.width(previewW).height(112.dp))
                Text(formatClock(drag.toDouble()), color = Color.White, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 2.dp))
            }
        }
        Slider(
            value = value,
            onValueChange = { dragging = it; ui.poke() },
            onValueChangeFinished = {
                dragging?.let { p.seekTo(it.toDouble()) }
                dragging = null
            },
            valueRange = 0f..duration,
            colors = SliderDefaults.colors(
                thumbColor = Color.White,
                activeTrackColor = JrColors.accent,
                inactiveTrackColor = Color(0x55FFFFFF),
            ),
            modifier = Modifier.fillMaxWidth().then(keys).focusRing(RoundedCornerShape(12.dp)),
        )
    }
}

private val seekKeys = setOf(Key.DirectionLeft, Key.DirectionRight, Key.DirectionUp, Key.DirectionDown, Key.DirectionCenter, Key.Enter)

/** Ausschnitt aus einer Trickplay-Kachel (Raster vieler kleiner Bilder). */
@Composable
private fun TrickplayPreview(t: Trickplay, seconds: Double, modifier: Modifier) {
    val api = Session.api ?: return
    val context = LocalContext.current
    val info = t.info
    val perTile = (info.tileWidth * info.tileHeight).coerceAtLeast(1)
    val index = ((seconds * 1000) / info.interval.coerceAtLeast(1)).toInt().coerceIn(0, (info.thumbnailCount - 1).coerceAtLeast(0))
    val tile = index / perTile
    val within = index % perTile
    val cache = remember { mutableStateMapOf<Int, ImageBitmap>() }
    LaunchedEffect(tile) {
        if (cache[tile] == null) {
            val req = ImageRequest.Builder(context)
                .data(api.trickplayTileUrl(t.itemId, t.width, tile, t.sourceId))
                .allowHardware(false)
                .build()
            val result = SingletonImageLoader.get(context).execute(req)
            result.image?.toBitmap()?.asImageBitmap()?.let { cache[tile] = it }
        }
    }
    val bmp = cache[tile]
    Box(modifier.clip(RoundedCornerShape(8.dp)).background(Color.Black)) {
        if (bmp != null) {
            Canvas(Modifier.fillMaxSize()) {
                val w = info.width
                val h = info.height
                drawImage(
                    bmp,
                    srcOffset = IntOffset((within % info.tileWidth) * w, (within / info.tileWidth) * h),
                    srcSize = IntSize(w, h),
                    dstSize = IntSize(size.width.toInt(), size.height.toInt()),
                )
            }
        }
    }
}

@Composable
private fun SkipAndNext(c: PlayerController, ui: PlayerUiState) {
    val p = c.player
    // Neu berechnen, wenn sich die Position ändert.
    val pos = p.position
    val intro = c.introSegment(pos)
    val credits = c.creditsSegment(pos)
    val next = c.playing?.next
    val showNext = next != null && c.showNextUp()
    Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing).padding(bottom = if (ui.controlsVisible) 96.dp else 24.dp, end = 24.dp), contentAlignment = Alignment.BottomEnd) {
        when {
            showNext && next != null -> NextUpCard(c, ui, next)
            intro != null -> SkipButton(if (intro.type == "Recap") "Rückblick überspringen" else "Intro überspringen") { c.skipSegment(intro) }
            credits != null -> SkipButton("Abspann überspringen") { c.skipSegment(credits) }
        }
    }
}

@Composable
private fun SkipButton(label: String, onClick: () -> Unit) {
    JrButton(onClick = onClick, containerColor = Color(0xCC1F222B)) {
        Text(label, fontWeight = FontWeight.SemiBold)
        JrIcon(R.drawable.ic_skip_next, null, size = 18.dp, modifier = Modifier.padding(start = 6.dp))
    }
}

@Composable
private fun NextUpCard(c: PlayerController, ui: PlayerUiState, next: io.github.patrick1916.jellyrust.api.Item) {
    val api = Session.api ?: return
    val focus = remember { FocusRequester() }
    var shown by remember(next.id) { mutableStateOf(false) }
    LaunchedEffect(next.id, ui.menuOpen, ui.controlsVisible) {
        // Beim Erscheinen und sobald nichts anderes mehr offen ist.
        if (!ui.menuOpen && (!shown || !ui.controlsVisible)) focus.requestFocusSoon()
        shown = true
    }
    Row(
        Modifier.widthIn(max = 460.dp).clip(RoundedCornerShape(12.dp)).background(Color(0xEE171920)).padding(12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        AsyncImage(
            api.thumbUrl(next, 320), null,
            Modifier.width(128.dp).height(72.dp).clip(RoundedCornerShape(8.dp)).background(JrColors.surface2),
            contentScale = androidx.compose.ui.layout.ContentScale.Crop,
        )
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(
                c.countdown?.let { "Nächste Folge in $it s" } ?: "Nächste Folge",
                color = JrColors.muted, style = MaterialTheme.typography.labelMedium,
            )
            Text(
                listOfNotNull(io.github.patrick1916.jellyrust.ui.episodeCode(next), next.name).joinToString(" · "),
                color = Color.White, maxLines = 1, overflow = TextOverflow.Ellipsis, fontWeight = FontWeight.SemiBold,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                JrButton(onClick = { c.playNext() }, modifier = Modifier.focusRequester(focus)) { Text("Abspielen") }
                JrSecondaryButton(onClick = { c.dismissNext() }) { Text("Ausblenden") }
            }
        }
    }
}

// ---- Auswahlmenüs ----

@Composable
private fun MenuPanel(menu: Menu, c: PlayerController, ui: PlayerUiState) {
    val p = c.player
    Box(Modifier.fillMaxSize().background(Color(0x88000000)).pointerInput(Unit) { detectTapGestures { ui.menu = null } }, contentAlignment = Alignment.CenterEnd) {
        Column(
            Modifier.fillMaxHeight().widthIn(min = 280.dp, max = 380.dp).background(JrColors.surface)
                .pointerInput(Unit) { detectTapGestures { } }
                // Das Steuerkreuz bleibt im Menü, statt auf die Knöpfe dahinter zu springen.
                .focusProperties { onExit = { cancelFocusChange() } }.focusGroup()
                .windowInsetsPadding(WindowInsets.safeDrawing).padding(vertical = 12.dp),
        ) {
            Text(
                when (menu) {
                    Menu.Audio -> "Tonspur"
                    Menu.Subtitles -> "Untertitel"
                    Menu.Speed -> "Wiedergabetempo"
                    Menu.Info -> "Wiedergabe-Info"
                },
                Modifier.padding(horizontal = 20.dp, vertical = 8.dp),
                style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold,
            )
            val firstFocus = remember { FocusRequester() }
            LaunchedEffect(menu) { firstFocus.requestFocusSoon() }
            LazyColumn {
                when (menu) {
                    Menu.Audio -> {
                        val list = p.tracks.filter { it.type == "audio" }
                        if (list.isEmpty()) item { Option("Keine Tonspur", false, Modifier.focusRequester(firstFocus)) {} }
                        items(list, key = { it.id }) { t ->
                            Option(trackLabel(t), t.selected, if (t == list.first()) Modifier.focusRequester(firstFocus) else Modifier) {
                                p.selectAudio(t.id); ui.menu = null
                            }
                        }
                    }
                    Menu.Subtitles -> {
                        val list = p.tracks.filter { it.type == "sub" }
                        item { Option("Aus", list.none { it.selected }, Modifier.focusRequester(firstFocus)) { p.selectSubtitle(null); ui.menu = null } }
                        items(list, key = { it.id }) { t ->
                            Option(trackLabel(t), t.selected) { p.selectSubtitle(t.id); ui.menu = null }
                        }
                    }
                    Menu.Speed -> items(speeds) { sp ->
                        Option(
                            String.format(Locale.GERMANY, "%.2f×", sp).replace(",00×", "×").replace("0×", "×"),
                            kotlin.math.abs(p.speed - sp) < 0.01,
                            if (sp == 1.0) Modifier.focusRequester(firstFocus) else Modifier,
                        ) { p.changeSpeed(sp); ui.menu = null }
                    }
                    Menu.Info -> {
                        val pl = c.playing
                        val lines = listOfNotNull(
                            "Abspielart" to when (pl?.playMethod) {
                                "DirectPlay" -> "Direkt (ohne Umwandlung)"
                                "DirectStream" -> "Direkt-Stream"
                                "Transcode" -> "Vom Server umgewandelt"
                                else -> "–"
                            },
                            p.videoInfo?.let { "Video" to it },
                            pl?.source?.container?.let { "Container" to it },
                            p.tracks.firstOrNull { it.type == "audio" && it.selected }?.let { "Ton" to trackLabel(it) },
                            "Puffer" to "${(p.cacheAhead - p.position).coerceAtLeast(0.0).toInt()} s",
                        )
                        items(lines) { (k, v) ->
                            Column(Modifier.padding(horizontal = 20.dp, vertical = 8.dp)) {
                                Text(k, color = JrColors.muted, style = MaterialTheme.typography.labelMedium)
                                Text(v, color = Color.White)
                            }
                        }
                        item {
                            Box(Modifier.padding(20.dp)) {
                                JrSecondaryButton(onClick = { ui.menu = null }, modifier = Modifier.focusRequester(firstFocus)) { Text("Schließen") }
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun trackLabel(t: Track): String {
    val parts = mutableListOf<String>()
    languageName(t.lang)?.let { parts += it }
    t.title?.takeIf { it.isNotBlank() && !parts.contains(it) }?.let { parts += it }
    t.codec?.let { parts += it.uppercase() }
    t.channels?.let { ch -> parts += when (ch) { 1 -> "Mono"; 2 -> "Stereo"; 6 -> "5.1"; 8 -> "7.1"; else -> "${ch} Kanäle" } }
    if (t.isForced) parts += "erzwungen"
    if (t.isExternal) parts += "extern"
    return parts.joinToString(" · ").ifEmpty { "Spur ${t.id}" }
}

@Composable
private fun Option(label: String, selected: Boolean, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    val fg = if (focused) OnCursorColor else if (selected) JrColors.accentHover else Color.White
    Row(
        modifier.fillMaxWidth().padding(horizontal = 8.dp).clip(RoundedCornerShape(8.dp))
            .background(if (focused) CursorColor else Color.Transparent)
            .clickable(interactionSource = source, indication = ripple(), onClick = onClick).padding(horizontal = 12.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(24.dp)) { if (selected) JrIcon(R.drawable.ic_check, null, tint = fg, size = 20.dp) }
        Text(label, Modifier.padding(start = 8.dp), color = fg)
    }
}
