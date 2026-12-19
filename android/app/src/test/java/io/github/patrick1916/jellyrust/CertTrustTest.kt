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
import org.junit.Assert.assertTrue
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
        server.start()
    }

    @After
    fun tearDown() {
        TrustedCerts.forgetAll()
        server.close()
    }

    private fun get(): Int {
        Jellyfin.defaultHttp.connectionPool.evictAll()
        server.enqueue(MockResponse(body = "ok"))
        return Jellyfin.defaultHttp.newCall(Request.Builder().url(server.url("/System/Info/Public")).build())
            .execute().use { it.code }
    }

    private fun assertRejected() {
        try {
            get()
            fail("Unbekanntes Zertifikat wurde angenommen")
        } catch (e: IOException) {
            assertTrue("Kein Zertifikatsfehler: $e", TrustedCerts.isCertificateProblem(e))
        }
    }

    @Test
    fun selfSignedCertificateCanBeTrusted() {
        assertRejected()

        val cert = runBlocking { TrustedCerts.fetch(server.url("/").toString()) }!!
        assertEquals(TrustedCerts.fingerprint(held.certificate), TrustedCerts.fingerprint(cert))
        assertEquals("jellyfin.home.arpa", TrustedCerts.describe(cert).subject)

        TrustedCerts.trust(cert)
        assertEquals(200, get())

        TrustedCerts.forgetAll()
        assertRejected()
    }
}
