package io.github.patrick1916.jellyrust.ui.components

import android.content.res.Configuration
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onInterceptKeyBeforeSoftKeyboard
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/** Fernseher oder TV-Box (Fire TV, Android TV), bedient mit der Fernbedienung. */
@Composable
fun isTv(): Boolean =
    LocalConfiguration.current.uiMode and Configuration.UI_MODE_TYPE_MASK == Configuration.UI_MODE_TYPE_TELEVISION

/**
 * Eingabefeld, an dem man mit der Fernbedienung vorbeikommt: Auf dem Fernseher
 * bekommt zuerst nur der Rahmen den Fokus. Erst OK beginnt die Eingabe und öffnet
 * die Tastatur, „Zurück“ beendet sie. Auf Handy und Tablet ein normales Feld.
 */
@OptIn(ExperimentalComposeUiApi::class)
@Composable
fun TvTextField(
    value: String,
    onValueChange: (String) -> Unit,
    /** Was ein Bildschirmleser am Fernseher zum Rahmen ansagt. */
    description: String,
    modifier: Modifier = Modifier,
    label: @Composable (() -> Unit)? = null,
    placeholder: @Composable (() -> Unit)? = null,
    leadingIcon: @Composable (() -> Unit)? = null,
    trailingIcon: @Composable (() -> Unit)? = null,
    supportingText: @Composable (() -> Unit)? = null,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
) {
    val field = @Composable { m: Modifier ->
        OutlinedTextField(
            value = value,
            onValueChange = onValueChange,
            modifier = m,
            label = label,
            placeholder = placeholder,
            leadingIcon = leadingIcon,
            trailingIcon = trailingIcon,
            supportingText = supportingText,
            singleLine = true,
            visualTransformation = visualTransformation,
            keyboardOptions = keyboardOptions,
            keyboardActions = keyboardActions,
        )
    }
    if (!isTv()) {
        field(modifier)
        return
    }

    var editing by remember { mutableStateOf(false) }
    val frame = remember { FocusRequester() }
    val input = remember { FocusRequester() }
    val scope = rememberCoroutineScope()

    fun stop() {
        scope.launch {
            frame.requestFocusSoon()
            editing = false
        }
    }
    LaunchedEffect(editing) { if (editing) input.requestFocusSoon() }
    BackHandler(enabled = editing) { stop() }

    Box(
        modifier.bleed(8.dp).focusRequester(frame).focusRing(RoundedCornerShape(8.dp)).clip(RoundedCornerShape(8.dp))
            .clickable { editing = true }
            .semantics { contentDescription = description }
            .padding(horizontal = 8.dp, vertical = 6.dp),
    ) {
        var hadFocus by remember { mutableStateOf(false) }
        field(
            Modifier.fillMaxWidth()
                .focusProperties { canFocus = editing }
                .focusRequester(input)
                .onFocusChanged {
                    // Mit Hoch/Runter weitergegangen: beim nächsten Mal wieder nur der Rahmen.
                    if (hadFocus && !it.hasFocus) editing = false
                    hadFocus = it.hasFocus
                }
                // Ein Druck auf „Zurück“ schließt Tastatur und Eingabe zusammen.
                .onInterceptKeyBeforeSoftKeyboard { e ->
                    if (e.key != Key.Back || !editing) return@onInterceptKeyBeforeSoftKeyboard false
                    if (e.type == KeyEventType.KeyUp) stop()
                    true
                },
        )
        // TV-Boxen mit Mauszeiger: Klick wirkt wie OK.
        if (!editing) Box(Modifier.matchParentSize().pointerInput(Unit) { detectTapGestures { editing = true } })
    }
}
