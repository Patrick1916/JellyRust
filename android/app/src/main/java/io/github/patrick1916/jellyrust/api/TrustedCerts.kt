package io.github.patrick1916.jellyrust.api

import android.content.Context
import android.content.SharedPreferences
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.internal.tls.OkHostnameVerifier
import java.security.KeyStore
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.text.DateFormat
import java.util.Locale
import javax.net.ssl.HostnameVerifier
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLPeerUnverifiedException
import javax.net.ssl.SSLSocket
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509TrustManager

/**
 * Eigene Zertifikate, denen der Nutzer in der App einmal vertraut hat.
 *
 * Für Server mit selbst ausgestelltem Zertifikat (z. B. https://jellyfin.home.arpa).
 * Auf Fire TV und vielen Fernsehern lässt sich kein Nutzerzertifikat installieren,
 * deshalb merkt sich die App den SHA-256-Fingerabdruck des Server-Zertifikats.
 * Alles andere prüft weiter Android (System- und Nutzerzertifikate).
 */
object TrustedCerts {
    private const val KEY = "trusted_cert_pins"
    private var prefs: SharedPreferences? = null

    @Volatile
    private var pins: Set<String> = emptySet()

    fun init(context: Context) {
        val p = context.applicationContext.getSharedPreferences("jellyrust", Context.MODE_PRIVATE)
        prefs = p
        pins = p.getStringSet(KEY, emptySet())!!.toSet()
    }

    val count: Int get() = pins.size

    fun isTrusted(cert: X509Certificate): Boolean = fingerprint(cert) in pins

    fun trust(cert: X509Certificate) {
        pins = pins + fingerprint(cert)
        prefs?.edit()?.putStringSet(KEY, pins)?.apply()
    }

    fun forgetAll() {
        pins = emptySet()
        prefs?.edit()?.remove(KEY)?.apply()
    }

    /** "AB:12:…" (SHA-256 über das DER-kodierte Zertifikat). */
    fun fingerprint(cert: X509Certificate): String =
        MessageDigest.getInstance("SHA-256").digest(cert.encoded).joinToString(":") { "%02X".format(it) }

    private val platform: X509TrustManager by lazy {
        val f = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm())
        f.init(null as KeyStore?)
        f.trustManagers.filterIsInstance<X509TrustManager>().first()
    }

    /** Prüft wie Android; ein vom Nutzer bestätigtes Server-Zertifikat gilt zusätzlich. */
    val trustManager: X509TrustManager = object : X509TrustManager {
        override fun checkClientTrusted(chain: Array<out X509Certificate>, authType: String) =
            platform.checkClientTrusted(chain, authType)

        override fun checkServerTrusted(chain: Array<out X509Certificate>, authType: String) {
            try {
                platform.checkServerTrusted(chain, authType)
            } catch (e: CertificateException) {
                if (chain.isEmpty() || !isTrusted(chain[0])) throw e
            }
        }

        override fun getAcceptedIssuers(): Array<X509Certificate> = platform.acceptedIssuers
    }

    /** Eigene Zertifikate passen oft nicht zum Namen (oder zur IP): bestätigte gelten trotzdem. */
    val hostnameVerifier = HostnameVerifier { host, session ->
        OkHostnameVerifier.verify(host, session) ||
            runCatching { (session.peerCertificates.firstOrNull() as? X509Certificate)?.let(::isTrusted) }.getOrNull() == true
    }

    fun sslContext(): SSLContext = SSLContext.getInstance("TLS").apply { init(null, arrayOf(trustManager), null) }

    /** Ob die Verbindung am Zertifikat scheiterte (unbekannte Stelle oder falscher Name). */
    fun isCertificateProblem(e: Throwable): Boolean {
        var t: Throwable? = e
        while (t != null) {
            if (t is CertificateException || t is SSLPeerUnverifiedException) return true
            if (t.cause === t) break
            t = t.cause
        }
        return false
    }

    /**
     * Zertifikat zur eingegebenen Adresse. Ist sie http:// (z. B. nur
     * „jellyfin.home.arpa“ eingetippt) und leitet der Server auf https:// um,
     * zählt das Ziel der Umleitung; sonst wird https:// auf demselben Namen versucht.
     */
    suspend fun fetchFor(serverUrl: String): X509Certificate? {
        for (c in candidates(serverUrl)) fetch(c)?.let { return it }
        return null
    }

    private suspend fun candidates(serverUrl: String): List<String> = withContext(Dispatchers.IO) {
        val u = serverUrl.toHttpUrl()
        if (u.isHttps) return@withContext listOf(serverUrl)
        val redirect = runCatching {
            val client = Jellyfin.defaultHttp.newBuilder().followRedirects(false).followSslRedirects(false).build()
            val req = okhttp3.Request.Builder().url(u.newBuilder().addPathSegments("System/Info/Public").build()).build()
            client.newCall(req).execute().use { r ->
                r.header("Location")?.takeIf { r.isRedirect }?.let { u.resolve(it) }?.takeIf { it.isHttps }?.toString()
            }
        }.getOrNull()
        listOfNotNull(redirect, u.newBuilder().scheme("https").port(443).build().toString()).distinct()
    }

    /** Holt das Zertifikat des Servers, ohne ihm zu vertrauen (nur zum Anzeigen). */
    suspend fun fetch(serverUrl: String): X509Certificate? = withContext(Dispatchers.IO) {
        val u = serverUrl.toHttpUrl()
        if (!u.isHttps) return@withContext null
        val trustAll = object : X509TrustManager {
            override fun checkClientTrusted(chain: Array<out X509Certificate>, authType: String) {}
            override fun checkServerTrusted(chain: Array<out X509Certificate>, authType: String) {}
            override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
        }
        val ctx = SSLContext.getInstance("TLS").apply { init(null, arrayOf(trustAll), null) }
        runCatching {
            java.net.Socket().use { s ->
                s.connect(java.net.InetSocketAddress(u.host, u.port), 10_000)
                s.soTimeout = 10_000
                // TLS über die bestehende Verbindung, mit Servername (SNI).
                (ctx.socketFactory.createSocket(s, u.host, u.port, false) as SSLSocket).use { tls ->
                    tls.startHandshake()
                    tls.session.peerCertificates.firstOrNull() as? X509Certificate
                }
            }
        }.getOrNull()
    }

    /** Lesbare Angaben für die Rückfrage. */
    fun describe(cert: X509Certificate): CertSummary {
        fun cn(dn: String) = Regex("CN=([^,]+)").find(dn)?.groupValues?.get(1) ?: dn
        val df = DateFormat.getDateInstance(DateFormat.MEDIUM, Locale.GERMANY)
        return CertSummary(
            subject = cn(cert.subjectX500Principal.name),
            issuer = cn(cert.issuerX500Principal.name),
            validUntil = df.format(cert.notAfter),
            fingerprint = fingerprint(cert),
        )
    }
}

data class CertSummary(val subject: String, val issuer: String, val validUntil: String, val fingerprint: String)
