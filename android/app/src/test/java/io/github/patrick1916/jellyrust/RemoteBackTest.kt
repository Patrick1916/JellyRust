package io.github.patrick1916.jellyrust

import android.view.KeyEvent
import android.view.inputmethod.InputMethodManager
import androidx.activity.compose.setContent
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onRoot
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import io.github.patrick1916.jellyrust.api.Jellyfin
import io.github.patrick1916.jellyrust.data.SavedLogin
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.player.Menu
import io.github.patrick1916.jellyrust.player.MpvPlayer
import io.github.patrick1916.jellyrust.player.PlayerController
import io.github.patrick1916.jellyrust.player.PlayerScreen
import io.github.patrick1916.jellyrust.player.PlayerUiState
import io.github.patrick1916.jellyrust.ui.JellyRustTheme
import io.github.patrick1916.jellyrust.ui.screens.SettingsScreen
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * „Zurück“ und Eingabefelder mit der Fernbedienung. Läuft in der echten
 * MainActivity, weil deren Tastenweiterleitung (RemoteActivity) dazugehört.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w960dp-h540dp-land-television-xhdpi")
class RemoteBackTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    private val url = System.getProperty("JELLYFIN_TEST_URL")
    private var player: MpvPlayer? = null
    private var controller: PlayerController? = null
    private val fake = FakeMpv()
    private val ui = PlayerUiState()

    @Before
    fun setUp() {
        Session.init(ApplicationProvider.getApplicationContext())
        // Bilder sind hier egal; Dekodieren im Hintergrund stört Robolectric (siehe RemoteControlTest).
        coil3.SingletonImageLoader.setUnsafe(
            coil3.ImageLoader.Builder(compose.activity).components { }.build(),
        )
    }

    @After
    fun tearDown() {
        compose.runOnUiThread {
            controller?.close()
            player?.stop()
            player?.destroy()
        }
        compose.waitForIdle()
        Session.signOut()
    }

    /** Wie vom System: erst an der Tastatur vorbei (PreIme), dann an die Activity. */
    private fun key(code: Int) {
        compose.runOnUiThread {
            for (action in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) {
                val e = KeyEvent(action, code)
                if (!compose.activity.window.decorView.dispatchKeyEventPreIme(e)) compose.activity.dispatchKeyEvent(e)
            }
        }
        compose.waitForIdle()
    }

    private fun leaveTouchMode() {
        compose.runOnUiThread {
            val root = android.view.View::class.java.getMethod("getViewRootImpl").invoke(compose.activity.window.decorView)
            val m = root.javaClass.getDeclaredMethod("ensureTouchMode", Boolean::class.javaPrimitiveType)
            m.isAccessible = true
            m.invoke(root, false)
        }
        compose.waitForIdle()
    }

    private fun focused(): String =
        compose.onAllNodes(isFocused()).fetchSemanticsNodes().joinToString { n ->
            listOfNotNull(
                n.config.getOrNull(SemanticsProperties.Text)?.joinToString(),
                n.config.getOrNull(SemanticsProperties.EditableText)?.text,
                n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(),
            ).joinToString()
        }

    private fun keyboardVisible(): Boolean =
        shadowOf(compose.activity.getSystemService(InputMethodManager::class.java)).isSoftInputVisible

    private fun shot(name: String) {
        if (System.getProperty("JELLYRUST_SCREENSHOTS") == null) return
        compose.onRoot().captureRoboImage(File("build/screenshots/$name.png").path)
    }

    @Test
    fun settingsFieldsOpenKeyboardOnlyOnOk() {
        Session.activate(SavedLogin("http://127.0.0.1:1", "Testserver", "u", "Patrick", "t"))
        compose.runOnUiThread { compose.activity.setContent { JellyRustTheme { SettingsScreen() } } }
        compose.waitForIdle()
        leaveTouchMode()

        val seen = mutableListOf<String>()
        for (i in 1..30) {
            key(KeyEvent.KEYCODE_DPAD_DOWN)
            seen += focused()
            assertFalse("Tastatur ging beim Vorbeigehen auf: $seen", keyboardVisible())
            if (i == 3) shot("30-tv-einstellungen-fokus")
            if ("Jetzt prüfen" in seen.last()) break
        }
        System.err.println("Fokusweg: $seen")
        assertTrue("Eingabefeld nicht erreicht: $seen", seen.any { "Tonspur" in it })
        assertTrue("Ende der Seite nicht erreicht: $seen", "Jetzt prüfen" in seen.last())
        assertEquals("Zeile bekommt doppelt Fokus: $seen", seen.distinct(), seen)

        while ("Bevorzugte Untertitel" !in focused()) key(KeyEvent.KEYCODE_DPAD_UP)
        val frame = focused()
        shot("31-tv-eingabefeld-fokus")
        key(KeyEvent.KEYCODE_DPAD_CENTER)
        assertTrue("OK öffnet die Tastatur nicht", keyboardVisible())
        key(KeyEvent.KEYCODE_BACK)
        assertFalse("Zurück schließt die Tastatur nicht", keyboardVisible())
        assertEquals(frame, focused())
        assertFalse(compose.activity.isFinishing)
        key(KeyEvent.KEYCODE_DPAD_UP)
        assertTrue(focused(), "Tonspur" in focused())
        assertFalse(keyboardVisible())
    }

    /** Bild im Bild: am Fernseher zunächst aus, am Handy an; eine eigene Wahl gilt immer. */
    @Test
    fun pictureInPictureOffOnTv() {
        val settings = io.github.patrick1916.jellyrust.data.Settings(compose.activity)
        assertFalse(settings.pictureInPicture)
        settings.pictureInPicture = true
        assertTrue(io.github.patrick1916.jellyrust.data.Settings(compose.activity).pictureInPicture)
    }

    @Test
    @Config(qualifiers = "w411dp-h891dp-xxhdpi")
    fun pictureInPictureOnOnPhone() {
        assertTrue(io.github.patrick1916.jellyrust.data.Settings(compose.activity).pictureInPicture)
    }

    private fun showPlayer(itemId: String?) {
        val p = MpvPlayer(compose.activity, Session.settings) { fake }
        player = p
        val api = Session.requireApi()
        compose.runOnUiThread {
            compose.activity.setContent {
                val scope = rememberCoroutineScope()
                val c = remember { PlayerController(api, p, Session.settings, scope) {} }
                controller = c
                LaunchedEffect(Unit) { if (itemId != null) c.start(itemId, 0L) }
                JellyRustTheme { PlayerScreen(c, ui, inPip = false, onBack = {}) }
            }
        }
        compose.waitForIdle()
        leaveTouchMode()
    }

    @Test
    fun backClosesEveryPlayerMenu() {
        Session.activate(SavedLogin("http://127.0.0.1:1", "Testserver", "u", "Patrick", "t"))
        showPlayer(null)
        for ((menu, button) in listOf(Menu.Audio to "Tonspur", Menu.Subtitles to "Untertitel", Menu.Speed to "1×", Menu.Info to "Info")) {
            ui.menu = menu
            compose.waitForIdle()
            val option = focused()
            // Links/Rechts verlässt das Menü nicht.
            key(KeyEvent.KEYCODE_DPAD_LEFT)
            assertEquals("Fokus verließ das Menü $menu", option, focused())
            assertTrue("Nichts im Menü $menu im Fokus", option.isNotEmpty())
            key(KeyEvent.KEYCODE_BACK)
            assertNull("Zurück schloss das Menü $menu nicht", ui.menu)
            assertFalse(compose.activity.isFinishing)
            assertEquals("Fokus nach dem Schließen", button, focused())
        }
    }

    @Test
    fun backClosesLayerByLayer() {
        assumeTrue(!url.isNullOrBlank())
        val episode = runBlocking {
            val a = Session.newClient(Jellyfin.normalizeServerUrl(url!!))
            val r = a.authenticate("jellyrust", "test123")
            Session.activate(SavedLogin(a.server, "Testserver", r.user.id, r.user.name, r.accessToken))
            Session.requireApi().items(mapOf("includeItemTypes" to "Episode", "recursive" to true, "sortBy" to "SortName")).items.first()
        }
        showPlayer(episode.id)
        compose.waitUntil(20_000) { fake.loaded }
        // Kurz vor dem Ende: Karte „Nächste Folge“ erscheint.
        compose.runOnUiThread { fake.emit(player!!, 2620.0); fake.pauseNow() }
        compose.waitForIdle()
        val c = controller!!
        assertTrue("Karte fehlt", c.showNextUp())
        ui.menu = Menu.Audio
        compose.waitForIdle()

        key(KeyEvent.KEYCODE_BACK)
        assertNull("Menü noch offen", ui.menu)
        assertTrue(c.showNextUp())
        key(KeyEvent.KEYCODE_BACK)
        assertFalse("Karte noch da", c.showNextUp())
        assertTrue(ui.controlsVisible)
        key(KeyEvent.KEYCODE_BACK)
        assertFalse("Bedienelemente noch da", ui.controlsVisible)
        assertFalse(compose.activity.isFinishing)
        key(KeyEvent.KEYCODE_BACK)
        assertTrue("Player endet nicht", compose.activity.isFinishing)
    }
}
