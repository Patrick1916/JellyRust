package io.github.patrick1916.jellyrust.ui

import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.patrick1916.jellyrust.ui.components.CursorColor
import io.github.patrick1916.jellyrust.ui.components.JrIcon
import io.github.patrick1916.jellyrust.ui.components.MarginBringIntoView
import io.github.patrick1916.jellyrust.ui.components.OnCursorColor
import io.github.patrick1916.jellyrust.ui.components.PageFocus
import kotlinx.coroutines.delay

/** Eintrag im Menü links. */
class TvMenuEntry(val label: String, val icon: Int, val selected: Boolean, val onClick: () -> Unit)

private val menuClosed = 72.dp
private val menuOpen = 240.dp

/**
 * Rahmen der App am Fernseher: links ein Menü, das nur aufklappt, solange der Cursor
 * darin steht (der Inhalt wird dann dunkler), rechts die Seite.
 *
 * Der Rahmen sorgt dafür, dass immer genau ein Element den Cursor hat: Nach jedem
 * Seitenwechsel und wenn das Element unter dem Cursor verschwindet, setzt er ihn neu.
 *
 * @param pageId wechselt mit jeder Seite
 * @param page Cursor-Gedächtnis der aktuellen Seite, sobald sie angezeigt wird
 */
@Composable
fun TvShell(
    pageId: String?,
    page: () -> PageFocus?,
    isHome: Boolean,
    top: List<TvMenuEntry>,
    libraries: List<TvMenuEntry>,
    bottom: TvMenuEntry,
    content: @Composable () -> Unit,
) {
    var menuFocused by remember { mutableStateOf(false) }
    var contentFocused by remember { mutableStateOf(false) }
    // Der Cursor soll in den Inhalt, sobald dort etwas geladen ist.
    var wantContent by remember { mutableStateOf(true) }
    val selectedFocus = remember { FocusRequester() }

    LaunchedEffect(pageId) { wantContent = true }
    LaunchedEffect(pageId, menuFocused, contentFocused, wantContent) {
        if (!wantContent && (menuFocused || contentFocused)) return@LaunchedEffect
        var attempt = 0
        var waited = 0
        while (true) {
            val p = page()
            if (p != null && p.hasTargets) {
                if (p.restore(attempt++)) {
                    wantContent = false
                    return@LaunchedEffect
                }
            } else if (++waited == 40 && !menuFocused) {
                // Leere oder langsame Seite: Cursor solange im Menü zeigen statt nirgends.
                runCatching { selectedFocus.requestFocus() }
            }
            delay(50)
        }
    }

    // Startseite: erst ein zweites „Zurück“ beendet die App.
    val activity = LocalActivity.current
    var lastBack by remember { mutableLongStateOf(0L) }
    BackHandler(enabled = isHome) {
        val now = android.os.SystemClock.uptimeMillis()
        if (lastBack != 0L && now - lastBack < 3000) {
            activity?.finish()
        } else {
            lastBack = now
            activity?.let { Toast.makeText(it, "Zum Beenden noch einmal „Zurück“ drücken", Toast.LENGTH_SHORT).show() }
        }
    }

    val margin = with(LocalDensity.current) { 110.dp.toPx() }
    val spec = remember(margin) { MarginBringIntoView(margin) }

    Box(Modifier.fillMaxSize()) {
        Box(
            Modifier.fillMaxSize().padding(start = menuClosed)
                .onFocusChanged { contentFocused = it.hasFocus }
                // Nur Links führt ins Menü. Am unteren Ende einer Seite bleibt der Cursor stehen.
                .focusProperties { onExit = { if (requestedFocusDirection.isVerticalOrRight()) cancelFocusChange() } }
                .focusGroup(),
        ) {
            CompositionLocalProvider(LocalBringIntoViewSpec provides spec) { content() }
        }

        val dim by animateFloatAsState(if (menuFocused) 0.65f else 0f, label = "dim")
        if (dim > 0f) Box(Modifier.fillMaxSize().alpha(dim).background(Color.Black))

        // „Zurück“ und Rechts schließen das Menü und führen an die alte Stelle im Inhalt.
        BackHandler(enabled = menuFocused) { wantContent = true }
        val width by animateDpAsState(if (menuFocused) menuOpen else menuClosed, label = "menu")
        Column(
            Modifier.fillMaxHeight().width(width).background(JrColors.sidebar)
                .onFocusChanged { menuFocused = it.hasFocus }
                .onPreviewKeyEvent { e ->
                    if (e.key != Key.DirectionRight) return@onPreviewKeyEvent false
                    if (e.type == KeyEventType.KeyDown) wantContent = true
                    true
                }
                .focusProperties {
                    onEnter = { selectedFocus.requestFocus() }
                    onExit = { if (requestedFocusDirection.isVerticalOrRight()) cancelFocusChange() }
                }
                .focusGroup()
                .padding(vertical = 20.dp, horizontal = 10.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            @Composable
            fun Entry(e: TvMenuEntry) = MenuRow(
                e, menuFocused,
                if (e.selected) Modifier.focusRequester(selectedFocus) else Modifier,
                // Wer im Menü weitergeht, soll dort bleiben, auch wenn die Seite gerade fertig lädt.
                onFocus = { if (!e.selected) wantContent = false },
                onClick = { e.onClick(); wantContent = true },
            )
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                top.forEach { Entry(it) }
                if (libraries.isNotEmpty()) {
                    HorizontalDivider(Modifier.padding(horizontal = 8.dp, vertical = 6.dp), color = JrColors.surface2)
                    libraries.forEach { Entry(it) }
                }
            }
            Entry(bottom)
        }
    }
}

private fun FocusDirection.isVerticalOrRight() =
    this == FocusDirection.Up || this == FocusDirection.Down || this == FocusDirection.Right

@Composable
private fun MenuRow(e: TvMenuEntry, open: Boolean, modifier: Modifier, onFocus: () -> Unit, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    val fg = when {
        focused -> OnCursorColor
        e.selected -> JrColors.accentHover
        else -> JrColors.muted
    }
    Row(
        modifier.fillMaxWidth().height(44.dp)
            .onFocusChanged { if (it.isFocused) onFocus() }
            .clip(RoundedCornerShape(10.dp))
            .background(if (focused) CursorColor else if (e.selected) JrColors.accentSoft else Color.Transparent)
            .clickable(interactionSource = source, indication = null, onClick = onClick)
            .padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        JrIcon(e.icon, if (open) null else e.label, tint = fg)
        if (open) {
            Spacer(Modifier.width(14.dp))
            Text(
                e.label, color = if (focused) OnCursorColor else if (e.selected) Color.White else JrColors.text,
                fontWeight = if (focused || e.selected) FontWeight.SemiBold else FontWeight.Normal,
                maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
