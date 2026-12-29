package io.github.patrick1916.jellyrust.ui.screens

import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import io.github.patrick1916.jellyrust.ui.components.JrButton
import io.github.patrick1916.jellyrust.ui.components.JrSecondaryButton
import io.github.patrick1916.jellyrust.ui.components.JrTextButton
import io.github.patrick1916.jellyrust.ui.components.pageFocus
import io.github.patrick1916.jellyrust.ui.components.requestFocusSoon
import android.content.pm.PackageManager
import androidx.compose.runtime.mutableIntStateOf
import io.github.patrick1916.jellyrust.api.TrustedCerts
import androidx.compose.material3.LinearProgressIndicator
import io.github.patrick1916.jellyrust.data.UpdateInstaller
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import io.github.patrick1916.jellyrust.BuildConfig
import io.github.patrick1916.jellyrust.R
import io.github.patrick1916.jellyrust.api.User
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.data.SubtitleMode
import io.github.patrick1916.jellyrust.data.Updater
import io.github.patrick1916.jellyrust.ui.JrColors
import io.github.patrick1916.jellyrust.ui.components.JrIcon
import io.github.patrick1916.jellyrust.ui.components.TvTextField
import io.github.patrick1916.jellyrust.ui.components.bleed
import io.github.patrick1916.jellyrust.ui.components.focusRing
import io.github.patrick1916.jellyrust.ui.components.userMessage
import kotlinx.coroutines.launch

@Composable
fun SettingsScreen() {
    val settings = Session.settings
    val login = Session.login ?: return
    val api = Session.api ?: return
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val focusManager = LocalFocusManager.current
    var user by remember { mutableStateOf<User?>(null) }
    var autoplay by remember { mutableStateOf<Boolean?>(null) }
    var hwdec by remember { mutableStateOf(settings.hardwareDecoding) }
    var autoSkip by remember { mutableStateOf(settings.autoSkipIntro) }
    var pip by remember { mutableStateOf(settings.pictureInPicture) }
    val pipSupported = remember { context.packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE) }
    var subMode by remember { mutableStateOf(settings.subtitleMode) }
    var alang by remember { mutableStateOf(settings.audioLanguages) }
    var slang by remember { mutableStateOf(settings.subtitleLanguages) }
    var subScale by remember { mutableFloatStateOf(settings.subtitleScale.toFloat()) }
    var checkUpdates by remember { mutableStateOf(settings.checkUpdates) }
    var updateStatus by remember { mutableStateOf<String?>(null) }
    var confirmLogout by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) {
        runCatching { user = api.currentUser() }
        runCatching { autoplay = api.nextEpisodeAutoPlay() }
    }

    Column(
        Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.statusBars).verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text("Einstellungen", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
        var trustedCerts by remember { mutableIntStateOf(TrustedCerts.count) }

        Card {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                Box(Modifier.size(52.dp).clip(CircleShape).background(JrColors.accentSoft), contentAlignment = Alignment.Center) {
                    Text(login.userName.take(1).uppercase(), fontWeight = FontWeight.Bold, color = JrColors.accentHover)
                    user?.let { u -> api.userImageUrl(u)?.let { AsyncImage(it, null, Modifier.size(52.dp), contentScale = ContentScale.Crop) } }
                }
                Column(Modifier.weight(1f)) {
                    Text(login.userName, fontWeight = FontWeight.SemiBold)
                    Text(login.serverName.ifBlank { login.server }, color = JrColors.muted, style = MaterialTheme.typography.bodySmall)
                    Text(login.server, color = JrColors.faint, style = MaterialTheme.typography.bodySmall)
                }
                JrSecondaryButton(onClick = { confirmLogout = true }) {
                    JrIcon(R.drawable.ic_logout, null, size = 18.dp)
                    Text("Abmelden", Modifier.padding(start = 6.dp))
                }
            }
            if (trustedCerts > 0) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        if (trustedCerts == 1) "1 eigenes Zertifikat als vertrauenswürdig gespeichert."
                        else "$trustedCerts eigene Zertifikate als vertrauenswürdig gespeichert.",
                        color = JrColors.muted, style = MaterialTheme.typography.bodySmall, modifier = Modifier.weight(1f),
                    )
                    JrTextButton(onClick = { TrustedCerts.forgetAll(); trustedCerts = 0 }) { Text("Vergessen") }
                }
            }
        }

        Header("Wiedergabe")
        Card {
            Toggle(
                "Hardware-Dekodierung",
                "Schont den Akku. Bei Bildfehlern ausschalten; dann dekodiert mpv in Software.",
                hwdec, Modifier.pageFocus("hwdec", initial = true),
            ) { hwdec = it; settings.hardwareDecoding = it }
            autoplay?.let { ap ->
                Toggle(
                    "Nächste Folge automatisch abspielen",
                    "Gilt für dein Jellyfin-Konto, also auch am PC und Fernseher.",
                    ap,
                ) { v ->
                    autoplay = v
                    scope.launch {
                        try {
                            api.setNextEpisodeAutoPlay(v)
                        } catch (e: Exception) {
                            autoplay = !v
                            error = e.userMessage()
                        }
                    }
                }
            }
            Toggle("Intro automatisch überspringen", "Braucht Mediensegmente auf dem Server (z. B. Intro Skipper).", autoSkip) {
                autoSkip = it; settings.autoSkipIntro = it
            }
            if (pipSupported) {
                Toggle("Bild im Bild", "Das Video läuft in einem kleinen Fenster weiter, wenn du die App verlässt.", pip) {
                    pip = it; settings.pictureInPicture = it
                }
            }
        }

        Header("Sprache")
        Card {
            TvTextField(
                value = alang,
                onValueChange = { alang = it; settings.audioLanguages = it },
                description = "Bevorzugte Tonspur, $alang",
                label = { Text("Bevorzugte Tonspur (Sprachcodes)") },
                supportingText = { Text("z. B. deu,ger,de oder eng,en") },
                modifier = Modifier.fillMaxWidth(),
            )
            TvTextField(
                value = slang,
                onValueChange = { slang = it; settings.subtitleLanguages = it },
                description = "Bevorzugte Untertitel, $slang",
                label = { Text("Bevorzugte Untertitel (Sprachcodes)") },
                modifier = Modifier.fillMaxWidth(),
            )
            Text("Untertitel beim Start", Modifier.padding(top = 8.dp), fontWeight = FontWeight.Medium)
            SubtitleMode.entries.forEach { m ->
                Row(
                    Modifier.fillMaxWidth().bleed(12.dp).focusRing(RoundedCornerShape(8.dp)).clip(RoundedCornerShape(8.dp))
                        .clickable { subMode = m; settings.subtitleMode = m }.padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    // Die Zeile ist das Bedienelement; der Knopf bekäme sonst einen zweiten Fokus.
                    RadioButton(selected = subMode == m, onClick = null)
                    Text(m.label, Modifier.padding(start = 12.dp))
                }
            }
            Text("Untertitelgröße: ${subScale.toInt()} %", Modifier.padding(top = 8.dp), fontWeight = FontWeight.Medium)
            Slider(
                value = subScale,
                onValueChange = { subScale = it },
                onValueChangeFinished = { settings.subtitleScale = subScale.toInt() },
                valueRange = 50f..200f,
                steps = 14,
                // Hoch/Runter würde sonst den Wert ändern, statt weiterzugehen.
                modifier = Modifier.onPreviewKeyEvent { e ->
                    if (e.key != Key.DirectionUp && e.key != Key.DirectionDown) return@onPreviewKeyEvent false
                    if (e.type == KeyEventType.KeyDown) {
                        focusManager.moveFocus(if (e.key == Key.DirectionUp) FocusDirection.Up else FocusDirection.Down)
                    }
                    true
                }.focusRing(RoundedCornerShape(12.dp)),
            )
        }

        Header("Über")
        Card {
            Text("JellyRust ${BuildConfig.VERSION_NAME} für Android", fontWeight = FontWeight.Medium)
            Text("Wiedergabe mit mpv (FFmpeg): spielt nahezu alle Video- und Tonformate direkt ab.", color = JrColors.muted, style = MaterialTheme.typography.bodySmall)
            Toggle("Nach Updates suchen", "Beim Start auf GitHub nach einer neuen Version schauen.", checkUpdates) {
                checkUpdates = it; settings.checkUpdates = it
            }
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                JrButton(onClick = {
                    updateStatus = "Suche …"
                    scope.launch {
                        updateStatus = try {
                            val u = Updater.check()
                            if (u == null) "Du hast die neueste Version." else "Version ${u.version} ist verfügbar."
                        } catch (e: Exception) {
                            "Prüfen fehlgeschlagen: ${e.userMessage()}"
                        }
                    }
                }) { Text("Jetzt prüfen") }
                updateStatus?.let { Text(it, color = JrColors.muted, style = MaterialTheme.typography.bodySmall) }
            }
            Updater.available?.let { u ->
                JrButton(
                    enabled = !UpdateInstaller.busy,
                    onClick = { scope.launch { UpdateInstaller.install(context, u) } },
                ) {
                    JrIcon(R.drawable.ic_download, null, size = 18.dp)
                    Text("Version ${u.version} installieren", Modifier.padding(start = 6.dp))
                }
            }
            UpdateProgress()
        }
        error?.let { Text(it, color = JrColors.error) }
    }

    if (confirmLogout) {
        AlertDialog(
            onDismissRequest = { confirmLogout = false },
            title = { Text("Abmelden?") },
            text = { Text("Du kannst dich jederzeit wieder anmelden.") },
            confirmButton = {
                JrTextButton(onClick = {
                    confirmLogout = false
                    scope.launch {
                        runCatching { api.logout() }
                        Session.signOut()
                    }
                }) { Text("Abmelden") }
            },
            dismissButton = {
                // Der Cursor steht zuerst auf der harmlosen Antwort.
                val cancel = remember { FocusRequester() }
                LaunchedEffect(Unit) { cancel.requestFocusSoon() }
                JrTextButton(onClick = { confirmLogout = false }, modifier = Modifier.focusRequester(cancel)) { Text("Abbrechen") }
            },
        )
    }
}

@Composable
private fun Header(text: String) {
    Text(text, Modifier.padding(top = 12.dp, start = 4.dp), color = JrColors.accentHover, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
}

@Composable
private fun Card(content: @Composable () -> Unit) {
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(JrColors.surface).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) { content() }
}

@Composable
private fun Toggle(title: String, subtitle: String?, checked: Boolean, modifier: Modifier = Modifier, onChange: (Boolean) -> Unit) {
    Row(
        modifier.fillMaxWidth().bleed(12.dp).focusRing(RoundedCornerShape(8.dp)).clip(RoundedCornerShape(8.dp))
            .clickable { onChange(!checked) }.padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f).padding(end = 12.dp)) {
            Text(title)
            subtitle?.let { Text(it, color = JrColors.muted, style = MaterialTheme.typography.bodySmall) }
        }
        Switch(
            checked = checked,
            onCheckedChange = null, // die ganze Zeile schaltet um
            colors = SwitchDefaults.colors(checkedTrackColor = JrColors.accent, checkedThumbColor = Color.White),
        )
    }
}

/** Hinweis oben, wenn eine neue Version auf GitHub liegt. */
@Composable
fun UpdateBanner() {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    LaunchedEffect(Unit) {
        if (Session.settings.checkUpdates && Updater.available == null) runCatching { Updater.check() }
    }
    val u = Updater.available
    AnimatedVisibility(visible = u != null && !Updater.dismissed) {
        if (u == null) return@AnimatedVisibility
        Row(
            Modifier.windowInsetsPadding(WindowInsets.statusBars).padding(12.dp).fillMaxWidth()
                .clip(RoundedCornerShape(12.dp)).background(JrColors.surface2).padding(start = 16.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text("JellyRust ${u.version} ist verfügbar.")
                UpdateProgress()
            }
            JrTextButton(
                enabled = !UpdateInstaller.busy,
                onClick = { scope.launch { UpdateInstaller.install(context, u) } },
            ) { Text("Installieren") }
            JrTextButton(onClick = { Updater.dismissed = true }) { Text("Später") }
        }
    }
}

/** Fortschritt und Meldungen beim Installieren eines Updates. */
@Composable
private fun UpdateProgress() {
    UpdateInstaller.progress?.let { p ->
        LinearProgressIndicator(
            progress = { p },
            color = JrColors.accent,
            modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
        )
    }
    UpdateInstaller.message?.let { Text(it, color = JrColors.muted, style = MaterialTheme.typography.bodySmall) }
}
