package io.github.patrick1916.jellyrust

import io.github.patrick1916.jellyrust.api.Jellyfin
import io.github.patrick1916.jellyrust.api.TrustedCerts
import kotlinx.coroutines.runBlocking
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import okhttp3.Request
import okhttp3.tls.HandshakeCertificates
import okhttp3.tls.HeldCertificate
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Test
import java.io.IOException

/** Selbst ausgestelltes Server-Zertifikat: erst abgelehnt, nach Bestätigung vertraut. */
class CertTrustTest {
    private val held = HeldCertificate.Builder()
        .commonName("jellyfin.home.arpa")
        .addSubjectAlternativeName("jellyfin.home.arpa") // passt nicht zu localhost
        .build()
    private val server = MockWebServer()

    @Before
    fun setUp() {
        TrustedCerts.forgetAll()
        val certs = HandshakeCertificates.Builder().heldCertificate(held).build()
        server.useHttps(certs.sslSocketFactory())
        server.start(java.net.InetAddress.getByName("127.0.0.1"), 0)
    }

    @After
    fun tearDown() {
        TrustedCerts.forgetAll()
        server.close()
    }

    /** Über die IPv4-Adresse, sonst probiert OkHttp unter „localhost“ auch ::1. */
    private fun url(path: String) = server.url(path).newBuilder().host("127.0.0.1").build()

    private fun get(): Int {
        Jellyfin.defaultHttp.connectionPool.evictAll()
        server.enqueue(MockResponse(body = "ok"))
        return Jellyfin.defaultHttp.newCall(Request.Builder().url(url("/System/Info/Public")).build())
            .execute().use { it.code }
    }

    private fun assertRejected() {
        try {
            get()
            fail("Unbekanntes Zertifikat wurde angenommen")
        } catch (e: IOException) {
            if (!TrustedCerts.isCertificateProblem(e)) throw AssertionError("Kein Zertifikatsfehler", e)
        }
    }

    @Test
    fun selfSignedCertificateCanBeTrusted() {
        assertRejected()

        val cert = runBlocking { TrustedCerts.fetch(url("/").toString()) }!!
        assertEquals(TrustedCerts.fingerprint(held.certificate), TrustedCerts.fingerprint(cert))
        assertEquals("jellyfin.home.arpa", TrustedCerts.describe(cert).subject)

        TrustedCerts.trust(cert)
        assertEquals(200, get())

        TrustedCerts.forgetAll()
        assertRejected()
    }

    /** Eingabe ohne https://: Der Server leitet von http auf https um (wie jellyfin.home.arpa). */
    @Test
    fun certificateFoundBehindHttpRedirect() {
        MockWebServer().use { plain ->
            plain.start(java.net.InetAddress.getByName("127.0.0.1"), 0)
            val target = url("/System/Info/Public").toString()
            repeat(3) { plain.enqueue(MockResponse(code = 301, headers = okhttp3.Headers.headersOf("Location", target))) }
            val httpUrl = plain.url("/").newBuilder().host("127.0.0.1").build().toString().trimEnd('/')

            val cert = runBlocking { TrustedCerts.fetchFor(httpUrl) }!!
            assertEquals(TrustedCerts.fingerprint(held.certificate), TrustedCerts.fingerprint(cert))

            // Nach dem Vertrauen klappt der Aufruf über die http-Adresse samt Umleitung.
            TrustedCerts.trust(cert)
            Jellyfin.defaultHttp.connectionPool.evictAll()
            server.enqueue(MockResponse(body = "ok"))
            val code = Jellyfin.defaultHttp.newCall(Request.Builder().url("$httpUrl/System/Info/Public").build()).execute().use { it.code }
            assertEquals(200, code)
        }
    }
}
