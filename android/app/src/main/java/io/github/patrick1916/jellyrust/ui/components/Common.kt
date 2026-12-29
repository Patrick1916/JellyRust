package io.github.patrick1916.jellyrust.ui.components

import androidx.compose.foundation.background
import androidx.annotation.DrawableRes
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.layout.layout
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.offset
import io.github.patrick1916.jellyrust.ui.JrColors
import kotlinx.coroutines.CancellationException

/** Ergebnis eines Ladevorgangs. */
sealed interface Load<out T> {
    data object Loading : Load<Nothing>
    data class Ready<T>(val value: T) : Load<T>
    data class Failed(val message: String) : Load<Nothing>
}

fun Throwable.userMessage(): String = message?.takeIf { it.isNotBlank() } ?: "Unbekannter Fehler."

/** Lädt beim ersten Anzeigen und erneut, wenn sich einer der Schlüssel ändert. */
@Composable
fun <T> rememberLoad(vararg keys: Any?, block: suspend () -> T): Load<T> {
    val state by produceState<Load<T>>(Load.Loading, *keys) {
        value = try {
            Load.Ready(block())
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            Load.Failed(e.userMessage())
        }
    }
    return state
}

@Composable
fun JrIcon(@DrawableRes id: Int, contentDescription: String?, modifier: Modifier = Modifier, tint: Color = Color.Unspecified, size: Dp = 24.dp) {
    Icon(
        painter = painterResource(id),
        contentDescription = contentDescription,
        modifier = modifier.size(size),
        tint = if (tint == Color.Unspecified) androidx.compose.material3.LocalContentColor.current else tint,
    )
}

@Composable
fun LoadingBox(modifier: Modifier = Modifier) {
    Box(modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        CircularProgressIndicator(color = JrColors.accent)
    }
}

@Composable
fun ErrorBox(message: String, modifier: Modifier = Modifier, onRetry: (() -> Unit)? = null) {
    Box(modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Text(message, color = JrColors.muted, textAlign = TextAlign.Center)
            if (onRetry != null) JrSecondaryButton(onClick = onRetry, modifier = Modifier.pageFocus("retry", initial = true)) { Text("Erneut versuchen") }
        }
    }
}

@Composable
fun EmptyHint(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        modifier = modifier.fillMaxWidth().padding(32.dp),
        color = JrColors.muted,
        textAlign = TextAlign.Center,
    )
}

/** Sichtbarer Rahmen, wenn das Element per Fernbedienung/Tastatur den Fokus hat. */
fun Modifier.focusRing(shape: Shape, width: Dp = 3.dp): Modifier = composed {
    var focused by remember { mutableStateOf(false) }
    this
        .onFocusChanged { focused = it.isFocused || it.hasFocus }
        .then(if (focused) Modifier.background(Color.White.copy(alpha = 0.14f), shape).border(width, CursorColor, shape) else Modifier)
}

/**
 * Zeile links und rechts um [extra] über ihren Platz hinausragen lassen. Mit gleich
 * großem Innenabstand bleibt der Text ausgerichtet, und der Fokusrahmen hat Luft.
 */
fun Modifier.bleed(extra: Dp): Modifier = layout { measurable, constraints ->
    val e = extra.roundToPx()
    val p = measurable.measure(constraints.offset(horizontal = 2 * e))
    layout((p.width - 2 * e).coerceAtLeast(0), p.height) { p.place(-e, 0) }
}

/** Element um [by] nach oben über das vorige schieben, ohne darunter eine Lücke zu lassen. */
fun Modifier.pullUp(by: Dp): Modifier = layout { measurable, constraints ->
    val y = by.roundToPx()
    val p = measurable.measure(constraints)
    layout(p.width, (p.height - y).coerceAtLeast(0)) { p.place(0, -y) }
}

/** Einfacher Zähler, mit dem Seiten nach einer Wiedergabe neu laden. */
object Refresh {
    var version by mutableStateOf(0)
        private set

    fun bump() {
        version++
    }
}

/** Höhe eines Titelbilds: nach Seitenverhältnis, höchstens 65 % des Bildschirms. */
@Composable
fun heroHeight(ratio: Float): Dp {
    val cfg = androidx.compose.ui.platform.LocalConfiguration.current
    val byWidth = cfg.screenWidthDp / ratio
    return minOf(byWidth, cfg.screenHeightDp * 0.65f).dp
}

/**
 * Fokus setzen, sobald das Element wirklich angeordnet ist. Direkt beim ersten
 * Zusammensetzen schlägt requestFocus oft noch fehl (z. B. in Einblendungen),
 * dann stünde auf dem Fernseher nichts im Fokus.
 */
suspend fun androidx.compose.ui.focus.FocusRequester.requestFocusSoon() {
    repeat(20) {
        androidx.compose.runtime.withFrameNanos { }
        if (runCatching { requestFocus() }.getOrDefault(false)) return
    }
}
