package io.github.patrick1916.jellyrust.ui.screens

import io.github.patrick1916.jellyrust.ui.components.JrButton
import io.github.patrick1916.jellyrust.ui.components.JrSecondaryButton
import io.github.patrick1916.jellyrust.ui.components.JrTextButton
import io.github.patrick1916.jellyrust.ui.components.isTv
import io.github.patrick1916.jellyrust.ui.components.requestFocusSoon
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import io.github.patrick1916.jellyrust.api.TrustedCerts
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.ui.platform.LocalContext
import io.github.patrick1916.jellyrust.data.LocalNetwork
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.patrick1916.jellyrust.R
import io.github.patrick1916.jellyrust.api.AuthResult
import io.github.patrick1916.jellyrust.api.ApiException
import io.github.patrick1916.jellyrust.api.Jellyfin
import io.github.patrick1916.jellyrust.data.SavedLogin
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.ui.JrColors
import io.github.patrick1916.jellyrust.ui.components.TvTextField
import io.github.patrick1916.jellyrust.ui.components.userMessage
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Anmeldung in zwei Schritten: Serveradresse, dann Benutzer oder Quick Connect. */
@Composable
fun LoginScreen() {
    val scope = rememberCoroutineScope()
    var serverInput by rememberSaveable { mutableStateOf(Session.settings.lastServer ?: "") }
    var server by remember { mutableStateOf<Jellyfin?>(null) }
    var serverName by remember { mutableStateOf("") }
    var quickConnect by remember { mutableStateOf(false) }
    var user by rememberSaveable { mutableStateOf(Session.settings.lastUserName ?: "") }
    var password by rememberSaveable { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var qcCode by remember { mutableStateOf<String?>(null) }
    var localDenied by remember { mutableStateOf(false) }
    var pendingCert by remember { mutableStateOf<java.security.cert.X509Certificate?>(null) }
    val context = LocalContext.current

    fun finish(api: Jellyfin, r: AuthResult) {
        Session.activate(
            SavedLogin(
                server = api.server,
                serverName = serverName,
                userId = r.user.id,
                userName = r.user.name,
                token = r.accessToken,
            ),
        )
    }

    fun doConnect() {
        error = null
        busy = true
        scope.launch {
            var url: String? = null
            try {
                url = Jellyfin.normalizeServerUrl(serverInput)
                var api = Session.newClient(url)
                val info = try {
                    api.publicInfo()
                } catch (e: java.io.IOException) {
                    // Ohne Port erreicht man Jellyfin oft nicht: einmal mit dem Standardport 8096 versuchen.
                    val alt = Jellyfin.withDefaultPort(url) ?: throw e
                    if (e is ApiException && e.status != 0) throw e
                    api = Session.newClient(alt)
                    try { api.publicInfo() } catch (_: Exception) { throw e }
                }
                serverName = info.serverName
                quickConnect = api.quickConnectEnabled()
                server = api
            } catch (e: Exception) {
                error = e.userMessage()
                // Eigenes Zertifikat: anzeigen und fragen, ob die App ihm vertrauen soll.
                val u = url
                if (u != null && TrustedCerts.isCertificateProblem(e)) {
                    val cert = TrustedCerts.fetchFor(u)
                    when {
                        cert == null -> error = "$error Das Zertifikat ließ sich nicht abrufen. Adresse mit https:// " +
                            "und Port eingeben, z. B. https://jellyfin.home.arpa:8920."
                        !TrustedCerts.isTrusted(cert) -> pendingCert = cert
                    }
                }
            } finally {
                busy = false
            }
        }
    }

    // Ab Android 17 erst den Zugriff aufs Heimnetz erfragen, dann verbinden.
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        if (ok) doConnect() else {
            localDenied = true
            doConnect()
        }
    }

    fun connect() {
        if (!LocalNetwork.granted(context)) permission.launch(LocalNetwork.PERMISSION) else doConnect()
    }

    fun signIn() {
        val api = server ?: return
        error = null
        busy = true
        scope.launch {
            try {
                finish(api, api.authenticate(user.trim(), password))
            } catch (e: Exception) {
                error = if ((e as? io.github.patrick1916.jellyrust.api.ApiException)?.status == 401) {
                    "Benutzername oder Passwort falsch."
                } else e.userMessage()
            } finally {
                busy = false
            }
        }
    }

    Box(
        Modifier.fillMaxSize().safeDrawingPadding().imePadding().verticalScroll(rememberScrollState()),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            Modifier.widthIn(max = 420.dp).fillMaxWidth().padding(24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Image(painterResource(R.drawable.logo), null, Modifier.size(84.dp))
            Text("JellyRust", fontSize = 28.sp, fontWeight = FontWeight.Bold)
            val s = server
            // Fernseher: Cursor gleich auf das nächste nötige Element, bei Quick Connect auf dessen Knopf.
            val first = remember(s) { FocusRequester() }
            val tv = isTv()
            LaunchedEffect(s) { if (tv) first.requestFocusSoon() }
            if (s == null) {
                Text("Mit deinem Jellyfin-Server verbinden", color = JrColors.muted)
                TvTextField(
                    value = serverInput,
                    onValueChange = { serverInput = it },
                    description = "Serveradresse, $serverInput",
                    label = { Text("Serveradresse") },
                    placeholder = { Text("z. B. 192.168.1.10:8096") },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
                    keyboardActions = KeyboardActions(onGo = { connect() }),
                    modifier = Modifier.fillMaxWidth().focusRequester(first),
                )
                JrButton(onClick = { connect() }, enabled = !busy && serverInput.isNotBlank(), modifier = Modifier.fillMaxWidth()) {
                    Text("Verbinden")
                }
            } else {
                Text(
                    "Anmelden bei ${serverName.ifBlank { s.server }}",
                    color = JrColors.muted,
                    textAlign = TextAlign.Center,
                )
                TvTextField(
                    value = user,
                    onValueChange = { user = it },
                    description = "Benutzername, $user",
                    label = { Text("Benutzername") },
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
                    modifier = if (quickConnect) Modifier.fillMaxWidth() else Modifier.fillMaxWidth().focusRequester(first),
                )
                TvTextField(
                    value = password,
                    onValueChange = { password = it },
                    description = "Passwort",
                    label = { Text("Passwort") },
                    visualTransformation = PasswordVisualTransformation(),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { signIn() }),
                    modifier = Modifier.fillMaxWidth(),
                )
                JrButton(onClick = { signIn() }, enabled = !busy && user.isNotBlank(), modifier = Modifier.fillMaxWidth()) {
                    Text("Anmelden")
                }
                if (quickConnect) {
                    JrSecondaryButton(
                        onClick = {
                            error = null
                            scope.launch {
                                try {
                                    qcCode = null
                                    val st = s.quickConnectInitiate()
                                    qcCode = st.code
                                    // Alle 3 Sekunden fragen, ob der Code bestätigt wurde.
                                    while (qcCode != null) {
                                        delay(3000)
                                        if (qcCode == null) break
                                        if (s.quickConnectStatus(st.secret).authenticated) {
                                            val r = s.authenticateQuickConnect(st.secret)
                                            qcCode = null
                                            finish(s, r)
                                        }
                                    }
                                } catch (e: Exception) {
                                    qcCode = null
                                    error = e.userMessage()
                                }
                            }
                        },
                        enabled = !busy,
                        modifier = Modifier.fillMaxWidth().focusRequester(first),
                    ) { Text("Mit Quick Connect anmelden") }
                }
                JrTextButton(onClick = { server = null; error = null }) { Text("Anderen Server wählen") }
            }
            if (busy) CircularProgressIndicator(color = JrColors.accent)
            error?.let { Text(it, color = JrColors.error, textAlign = TextAlign.Center) }
            if (localDenied && error != null && !LocalNetwork.granted(context)) {
                Text(
                    "JellyRust darf nicht auf Geräte im Heimnetz zugreifen. Erlaube „Geräte in der Nähe“ " +
                        "in den App-Einstellungen, sonst ist ein Server im eigenen Netz nicht erreichbar.",
                    color = JrColors.muted, textAlign = TextAlign.Center,
                )
                JrSecondaryButton(onClick = {
                    context.startActivity(
                        Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null)),
                    )
                }) { Text("App-Einstellungen öffnen") }
            }
            Spacer(Modifier.height(8.dp))
        }
    }

    pendingCert?.let { cert ->
        CertificateDialog(
            cert = cert,
            onTrust = {
                TrustedCerts.trust(cert)
                pendingCert = null
                doConnect()
            },
            onDismiss = { pendingCert = null },
        )
    }

    qcCode?.let { code ->
        AlertDialog(
            onDismissRequest = { qcCode = null },
            title = { Text("Quick Connect") },
            text = {
                Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
                    Text("Gib diesen Code in einer angemeldeten Jellyfin-App unter „Quick Connect“ ein:", color = JrColors.muted)
                    Spacer(Modifier.height(16.dp))
                    Text(code, fontSize = 40.sp, fontWeight = FontWeight.Bold, letterSpacing = 6.sp, style = MaterialTheme.typography.displaySmall)
                }
            },
            confirmButton = {},
            dismissButton = { JrTextButton(onClick = { qcCode = null }) { Text("Abbrechen") } },
        )
    }

    // Beim Start mit gespeicherter Adresse nichts automatisch tun; nur Fehler zurücksetzen.
    LaunchedEffect(serverInput) { error = null }
}

/** Rückfrage bei einem eigenen (selbst ausgestellten) Zertifikat des Servers. */
@Composable
private fun CertificateDialog(cert: java.security.cert.X509Certificate, onTrust: () -> Unit, onDismiss: () -> Unit) {
    val info = remember(cert) { TrustedCerts.describe(cert) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Eigenes Zertifikat") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    "Der Server nutzt ein Zertifikat, das Android nicht kennt, zum Beispiel ein selbst " +
                        "ausgestelltes. Vertraue ihm nur, wenn es dein eigener Server ist. JellyRust merkt " +
                        "sich das Zertifikat und fragt erst wieder, wenn es sich ändert.",
                )
                Text("Ausgestellt für: ${info.subject}", style = MaterialTheme.typography.bodySmall)
                Text("Aussteller: ${info.issuer}", style = MaterialTheme.typography.bodySmall)
                Text("Gültig bis: ${info.validUntil}", style = MaterialTheme.typography.bodySmall)
                Text("SHA-256:", style = MaterialTheme.typography.bodySmall, color = JrColors.muted)
                Text(
                    info.fingerprint.chunked(48).joinToString("\n"),
                    style = MaterialTheme.typography.bodySmall,
                    fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace,
                    color = JrColors.muted,
                )
            }
        },
        confirmButton = { JrButton(onClick = onTrust) { Text("Vertrauen") } },
        dismissButton = { JrTextButton(onClick = onDismiss) { Text("Abbrechen") } },
    )
}
