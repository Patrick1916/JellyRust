package io.github.patrick1916.jellyrust

import android.view.KeyEvent
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onRoot
import androidx.test.core.app.ApplicationProvider
import coil3.request.allowHardware
import com.github.takahirom.roborazzi.captureRoboImage
import io.github.patrick1916.jellyrust.api.Jellyfin
import io.github.patrick1916.jellyrust.data.SavedLogin
import io.github.patrick1916.jellyrust.data.Session
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * Rundgang durch die App am Fernseher, nur mit der Fernbedienung und gegen den
 * Testserver. Regel: Es hat immer genau ein Element den Cursor, und nach „Zurück“
 * steht er wieder dort, wo er war.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w960dp-h540dp-land-television-xhdpi")
class TvNavigationTest {
    // v2: Coroutinen laufen wie auf dem Gerät über die Warteschlange, nicht mitten im Layout.
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    private val url = System.getProperty("JELLYFIN_TEST_URL")
    private val menu = setOf("Start", "Suche", "Favoriten", "Filme", "Serien", "Einstellungen")

    @Before
    fun setUp() {
        assumeTrue(!url.isNullOrBlank())
        val ctx = ApplicationProvider.getApplicationContext<android.content.Context>()
        // Bilder im Test-Thread dekodieren, siehe RemoteControlTest.
        coil3.SingletonImageLoader.setUnsafe(
            coil3.ImageLoader.Builder(ctx)
                .components { add(coil3.network.okhttp.OkHttpNetworkFetcherFactory(callFactory = { Jellyfin.defaultHttp })) }
                .allowHardware(false)
                .decoderCoroutineContext(kotlinx.coroutines.Dispatchers.Main)
                .build(),
        )
        leaveTouchMode()
        runBlocking {
            val a = Session.newClient(Jellyfin.normalizeServerUrl(url!!))
            val r = a.authenticate("jellyrust", "test123")
            Session.activate(SavedLogin(a.server, "Testserver", r.user.id, r.user.name, r.accessToken))
        }
    }

    @After
    fun tearDown() {
        coil3.SingletonImageLoader.get(ApplicationProvider.getApplicationContext<android.content.Context>()).shutdown()
        compose.waitForIdle()
        Session.signOut()
    }

    private fun leaveTouchMode() {
        // Gilt für Fenster, die erst noch aufgehen (Aufklappmenüs, Dialoge).
        androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().setInTouchMode(false)
        compose.runOnUiThread {
            val root = android.view.View::class.java.getMethod("getViewRootImpl").invoke(compose.activity.window.decorView)
            val m = root.javaClass.getDeclaredMethod("ensureTouchMode", Boolean::class.javaPrimitiveType)
            m.isAccessible = true
            m.invoke(root, false)
        }
        compose.waitForIdle()
    }

    private fun key(code: Int, times: Int = 1) = repeat(times) {
        compose.runOnUiThread {
            compose.activity.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
            compose.activity.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_UP, code))
        }
        compose.waitForIdle()
    }

    private fun focused(): String =
        compose.onAllNodes(isFocused()).fetchSemanticsNodes().joinToString("+") { n ->
            (n.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty() + n.config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text })
                .joinToString("|")
        }

    private fun waitFocus(what: String, test: (String) -> Boolean) {
        try {
            compose.waitUntil(15_000) { test(focused()) }
        } catch (e: Throwable) {
            shot("fehler-tv")
            throw AssertionError("$what: Cursor steht auf „${focused()}“", e)
        }
        compose.mainClock.advanceTimeBy(600)
        compose.waitForIdle()
    }

    private fun shot(name: String) {
        if (System.getProperty("JELLYRUST_SCREENSHOTS") == null) return
        repeat(5) {
            compose.mainClock.advanceTimeBy(300)
            compose.waitForIdle()
            Thread.sleep(250)
        }
        compose.onRoot().captureRoboImage(File("build/screenshots/$name.png").path)
    }

    private val inContent = { f: String -> f.isNotEmpty() && f !in menu }
    private val isPlay = { f: String -> f.contains("bspielen") || f.contains("ortsetzen") }

    @Test
    fun cursorIsAlwaysSomewhereSensible() {
        // Startseite: Cursor steht ohne Tastendruck auf dem ersten Titel.
        waitFocus("Start", inContent)
        val first = focused()
        shot("40-tv-start")

        // Bis ganz nach unten: Der Cursor bleibt im Inhalt und springt nicht ins Menü.
        repeat(6) {
            key(KeyEvent.KEYCODE_DPAD_DOWN)
            assertTrue("Runter verließ den Inhalt: ${focused()}", inContent(focused()))
        }
        key(KeyEvent.KEYCODE_DPAD_UP)
        key(KeyEvent.KEYCODE_DPAD_RIGHT, 2)
        val card = focused()
        shot("41-tv-start-reihe")

        // Titel öffnen: Cursor auf Abspielen. Zurück: wieder auf demselben Titel.
        key(KeyEvent.KEYCODE_DPAD_CENTER)
        waitFocus("Detailseite", isPlay)
        shot("42-tv-detail")
        key(KeyEvent.KEYCODE_BACK)
        waitFocus("Zurück zur Startseite") { it == card }

        // Zurück führt an den Anfang der Seite, beendet aber nicht.
        key(KeyEvent.KEYCODE_BACK)
        waitFocus("Anfang der Startseite") { it == first }
        key(KeyEvent.KEYCODE_BACK)
        assertFalse(compose.activity.isFinishing)

        // Menü: Links öffnet es auf dem aktuellen Bereich, Zurück und Rechts schließen es.
        key(KeyEvent.KEYCODE_DPAD_LEFT)
        waitFocus("Menü") { it == "Start" }
        shot("43-tv-menue")
        key(KeyEvent.KEYCODE_BACK)
        waitFocus("Menü zu") { it == first }
        key(KeyEvent.KEYCODE_DPAD_LEFT)
        key(KeyEvent.KEYCODE_DPAD_RIGHT)
        waitFocus("Rechts aus dem Menü") { it == first }

        // Bibliothek öffnen: Cursor auf dem ersten Titel.
        key(KeyEvent.KEYCODE_DPAD_LEFT)
        repeat(8) { if (focused() != "Filme") key(KeyEvent.KEYCODE_DPAD_DOWN) }
        assertEquals("Filme", focused())
        key(KeyEvent.KEYCODE_DPAD_CENTER)
        waitFocus("Filme", inContent)
        key(KeyEvent.KEYCODE_DPAD_RIGHT)
        shot("44-tv-filme")
        key(KeyEvent.KEYCODE_DPAD_UP)
        assertTrue(focused(), focused().startsWith("Sortieren") || focused() == "Nur ungesehene")
        shot("45-tv-filme-filter")
        key(KeyEvent.KEYCODE_DPAD_LEFT, 3)
        assertEquals("Filme", focused())
        key(KeyEvent.KEYCODE_DPAD_RIGHT)
        waitFocus("Zurück zum Filter") { it == "Nur ungesehene" }

        // Filter umschalten lädt neu; der Cursor bleibt auf dem Schalter.
        key(KeyEvent.KEYCODE_DPAD_CENTER)
        Thread.sleep(500)
        waitFocus("Filter an") { it == "Nur ungesehene" }
        key(KeyEvent.KEYCODE_DPAD_RIGHT)
        waitFocus("Sortierknopf") { it.startsWith("Sortieren") }
        // Aufklappmenü (eigenes Fenster): Cursor auf der gewählten Sortierung.
        key(KeyEvent.KEYCODE_DPAD_CENTER)
        waitFocus("Sortieren") { it.split("+").any { p -> p.contains("Ausgewählt") } }
    }

    /** OK halten zeigt die Details, statt abzuspielen. */
    @Test
    fun holdingOkOpensDetails() {
        waitFocus("Start", inContent)
        assumeTrue(compose.onAllNodesWithText("OK halten", substring = true).fetchSemanticsNodes().isNotEmpty())
        compose.runOnUiThread { compose.activity.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_DPAD_CENTER)) }
        compose.mainClock.advanceTimeBy(1000)
        compose.runOnUiThread { compose.activity.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_DPAD_CENTER)) }
        waitFocus("Details", isPlay)
    }

    @Test
    fun seriesAndEpisodes() {
        waitFocus("Start", inContent)
        key(KeyEvent.KEYCODE_DPAD_LEFT)
        repeat(8) { if (focused() != "Serien") key(KeyEvent.KEYCODE_DPAD_DOWN) }
        key(KeyEvent.KEYCODE_DPAD_CENTER)
        waitFocus("Serien", inContent)
        key(KeyEvent.KEYCODE_DPAD_CENTER)
        waitFocus("Serie", isPlay)
        shot("46-tv-serie")
        val path = mutableListOf(focused())
        repeat(8) {
            if (!path.last().startsWith("Staffel") && !path.last().startsWith("Season")) {
                key(KeyEvent.KEYCODE_DPAD_DOWN)
                path += focused()
            }
        }
        assertTrue("Staffeln nicht erreicht: $path", path.last().startsWith("Staffel") || path.last().startsWith("Season"))
        compose.waitUntil(10_000) { compose.onAllNodesWithText("Min.", substring = true).fetchSemanticsNodes().size > 1 }
        key(KeyEvent.KEYCODE_DPAD_DOWN, 2)
        shot("47-tv-folgen")
        System.err.println("Weg: $path -> ${focused()}")
        assertTrue(focused(), inContent(focused()))

        // Leere Seite: Der Cursor steht im Menü statt nirgends.
        key(KeyEvent.KEYCODE_BACK)
        key(KeyEvent.KEYCODE_DPAD_LEFT, 2)
        repeat(3) { if (focused() != "Suche") key(KeyEvent.KEYCODE_DPAD_UP) }
        repeat(8) { if (focused() != "Einstellungen") key(KeyEvent.KEYCODE_DPAD_DOWN) }
        key(KeyEvent.KEYCODE_DPAD_CENTER)
        waitFocus("Einstellungen") { "Hardware" in it }
        shot("48-tv-einstellungen")
    }
}
