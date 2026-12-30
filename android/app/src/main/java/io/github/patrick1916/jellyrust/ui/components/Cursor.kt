package io.github.patrick1916.jellyrust.ui.components

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.patrick1916.jellyrust.R
import io.github.patrick1916.jellyrust.ui.JrColors

/*
 * Der „Cursor“ der Fernbedienung.
 *
 * Eine Regel für die ganze App: Weiß gefüllt (Knöpfe, Menüs) oder weiß umrandet
 * (Bilder, Zeilen) heißt „hier stehst du“. Lila heißt „ist aktiv/ausgewählt“ und nie
 * „hier stehst du“. Mit dem Finger bedient bekommt nichts den Fokus, am Handy ändert
 * sich deshalb nichts.
 */
val CursorColor = Color.White
val OnCursorColor = JrColors.bg

/** Element unter dem Cursor etwas größer zeigen. */
fun Modifier.cursorScale(focused: Boolean, to: Float = 1.06f): Modifier = composed {
    val s by animateFloatAsState(if (focused) to else 1f, label = "cursor")
    graphicsLayer { scaleX = s; scaleY = s }
}

@Composable
fun JrButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    containerColor: Color = JrColors.accent,
    contentColor: Color = Color.White,
    contentPadding: PaddingValues = ButtonDefaults.ContentPadding,
    content: @Composable RowScope.() -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    Button(
        onClick = onClick,
        modifier = modifier.cursorScale(focused),
        enabled = enabled,
        colors = ButtonDefaults.buttonColors(
            containerColor = if (focused) CursorColor else containerColor,
            contentColor = if (focused) OnCursorColor else contentColor,
        ),
        contentPadding = contentPadding,
        interactionSource = source,
        content = content,
    )
}

/** Nebenaktion: ruhige graue Fläche. */
@Composable
fun JrSecondaryButton(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable RowScope.() -> Unit) =
    JrButton(onClick, modifier, enabled, JrColors.surface2, JrColors.text, content = content)

/** Knopf ohne Fläche, etwa in Dialogen. */
@Composable
fun JrTextButton(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable RowScope.() -> Unit) =
    JrButton(onClick, modifier, enabled, Color.Transparent, JrColors.accentHover, ButtonDefaults.TextButtonContentPadding, content)

@Composable
fun JrIconButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    containerColor: Color = Color.Transparent,
    contentColor: Color = JrColors.text,
    content: @Composable () -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    IconButton(
        onClick = onClick,
        modifier = modifier.cursorScale(focused, 1.1f),
        colors = IconButtonDefaults.iconButtonColors(
            containerColor = if (focused) CursorColor else containerColor,
            contentColor = if (focused) OnCursorColor else contentColor,
        ),
        interactionSource = source,
        content = content,
    )
}

/** Umschalter oder Auswahl; aktiv ist lila, unter dem Cursor weiß. */
@Composable
fun JrChip(label: String, onClick: () -> Unit, modifier: Modifier = Modifier, selected: Boolean = false, icon: Int? = null) {
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    val fg = when {
        focused -> OnCursorColor
        selected -> Color.White
        else -> JrColors.text
    }
    val shape = RoundedCornerShape(20.dp)
    Row(
        modifier.cursorScale(focused).clip(shape)
            .background(if (focused) CursorColor else if (selected) JrColors.accent else JrColors.surface2)
            .clickable(interactionSource = source, indication = androidx.compose.material3.ripple(), onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) JrIcon(icon, null, tint = fg, size = 18.dp)
        Text(label, color = fg, fontWeight = if (selected || focused) FontWeight.SemiBold else FontWeight.Normal)
    }
}

/** Eintrag in einem Aufklappmenü. */
@Composable
fun JrMenuItem(label: String, selected: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    DropdownMenuItem(
        text = { Text(label, fontWeight = if (focused || selected) FontWeight.SemiBold else FontWeight.Normal) },
        onClick = onClick,
        modifier = modifier.background(if (focused) CursorColor else Color.Transparent),
        trailingIcon = { if (selected) JrIcon(R.drawable.ic_check, "Ausgewählt", size = 18.dp) },
        colors = MenuDefaults.itemColors(
            textColor = if (focused) OnCursorColor else JrColors.text,
            trailingIconColor = if (focused) OnCursorColor else JrColors.accentHover,
        ),
        interactionSource = source,
    )
}

/**
 * Merkt sich je Seite, wo der Cursor stand. Beim Öffnen steht er auf dem
 * wichtigsten Element, nach „Zurück“ wieder an der alten Stelle.
 */
@Stable
class PageFocus(last: String? = null) {
    var last by mutableStateOf(last)
    private val targets = LinkedHashMap<String, FocusRequester>()
    private val initial = LinkedHashSet<String>()

    val hasTargets get() = targets.isNotEmpty()

    fun register(key: String, requester: FocusRequester, isInitial: Boolean) {
        targets[key] = requester
        if (isInitial) initial += key
    }

    fun unregister(key: String, requester: FocusRequester) {
        if (targets[key] !== requester) return
        targets -= key
        initial -= key
    }

    /**
     * Cursor setzen. Fehlt das gemerkte Element (etwa weil die Folge inzwischen gesehen
     * ist), nach ein paar Versuchen das Startelement nehmen, zuletzt irgendeines.
     */
    fun restore(attempt: Int): Boolean {
        val key = when {
            last in targets -> last
            last == null || attempt >= 6 -> initial.firstOrNull() ?: if (attempt >= 12) targets.keys.first() else null
            else -> null
        } ?: return false
        return runCatching { targets.getValue(key).requestFocus() }.getOrDefault(false)
    }

    companion object {
        val Saver = Saver<PageFocus, String>(save = { it.last ?: "" }, restore = { PageFocus(it.ifEmpty { null }) })
    }
}

val LocalPageFocus = compositionLocalOf<PageFocus?> { null }

/** Element, auf das der Cursor zurückkehren kann; [initial]: hier steht er beim Öffnen der Seite. */
fun Modifier.pageFocus(key: String, initial: Boolean = false): Modifier = composed {
    val page = LocalPageFocus.current ?: return@composed this
    val requester = remember { FocusRequester() }
    DisposableEffect(page, key, initial) {
        page.register(key, requester, initial)
        onDispose { page.unregister(key, requester) }
    }
    focusRequester(requester).onFocusChanged { if (it.hasFocus) page.last = key }
}

/** Hält das Element unter dem Cursor vom Rand weg, damit man sieht, was daneben kommt. */
class MarginBringIntoView(private val marginPx: Float) : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float {
        val m = marginPx.coerceAtMost(((containerSize - size) / 2).coerceAtLeast(0f))
        return when {
            offset < m -> offset - m
            offset + size > containerSize - m -> offset + size - containerSize + m
            else -> 0f
        }
    }
}

/** Hält den Cursor an derselben Stelle; stattdessen wandert der Inhalt. */
class PinnedBringIntoView(private val startPx: Float) : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float = offset - startPx
}
