package io.github.patrick1916.jellyrust

import android.view.Surface
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.onNodeWithText
import androidx.test.core.app.ApplicationProvider
import coil3.request.allowHardware
import com.github.takahirom.roborazzi.captureRoboImage
import dev.jdtech.mpv.MPVLib
import io.github.patrick1916.jellyrust.api.Jellyfin
import io.github.patrick1916.jellyrust.data.SavedLogin
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.player.Menu
import io.github.patrick1916.jellyrust.player.MpvBackend
import io.github.patrick1916.jellyrust.player.MpvPlayer
import io.github.patrick1916.jellyrust.player.PlayerController
import io.github.patrick1916.jellyrust.player.PlayerScreen
import io.github.patrick1916.jellyrust.player.PlayerUiState
import io.github.patrick1916.jellyrust.ui.JellyRustTheme
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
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
 * Bildschirmfotos aller Seiten gegen den Testserver (scripts/ci-jellyfin.sh).
 * Nur mit JELLYFIN_TEST_URL und JELLYRUST_SCREENSHOTS=1; Ausgabe unter
 * app/build/screenshots/.
 */
@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35])
class ScreenshotTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private val url = System.getProperty("JELLYFIN_TEST_URL")
    private val out = File("build/screenshots").apply { mkdirs() }

    @Before
    fun setUp() {
        assumeTrue(!url.isNullOrBlank() && System.getProperty("JELLYRUST_SCREENSHOTS") != null)
        val ctx = ApplicationProvider.getApplicationContext<android.content.Context>()
        Session.init(ctx)
        Session.signOut()
        // Robolectric kennt keine Hardware-Bitmaps; dekodiert wird im Test-Thread (siehe RemoteControlTest).
        coil3.SingletonImageLoader.setUnsafe(
            coil3.ImageLoader.Builder(ctx)
                .components { add(coil3.network.okhttp.OkHttpNetworkFetcherFactory(callFactory = { Jellyfin.defaultHttp })) }
                .allowHardware(false)
                .decoderCoroutineContext(kotlinx.coroutines.Dispatchers.Main)
                .build(),
        )
    }

    private fun login() = runBlocking {
        val api = Session.newClient(Jellyfin.normalizeServerUrl(url!!))
        val r = api.authenticate("jellyrust", "test123")
        Session.activate(SavedLogin(api.server, "Testserver", r.user.id, r.user.name, r.accessToken))
    }

    private fun waitText(text: String, timeout: Long = 20_000) {
        try {
            compose.waitUntil(timeout) { compose.onAllNodesWithText(text, substring = true).fetchSemanticsNodes().isNotEmpty() }
        } catch (e: Throwable) {
            compose.onRoot().captureRoboImage(File(out, "fehler-${text.take(20)}.png").path)
            throw AssertionError("Text „$text“ erschien nicht", e)
        }
    }

    /** Bilder laden über echte Netzwerkaufrufe; kurz warten, bis sie da sind. */
    private fun settle() {
        repeat(6) {
            compose.waitForIdle()
            Thread.sleep(400)
        }
    }

    private fun shot(name: String) {
        settle()
        compose.onRoot().captureRoboImage(File(out, "$name.png").path)
    }

    @Test
    @Config(qualifiers = "w411dp-h891dp-xxhdpi")
    fun phone() {
        compose.setContent { JellyRustRoot() }
        waitText("Verbinden")
        compose.onAllNodesWithText("Serveradresse").onFirst().performTextInput(url!!.removePrefix("http://"))
        shot("01-anmelden")
        compose.onNodeWithText("Verbinden").performClick()
        waitText("Anmelden bei")
        shot("02-anmelden-benutzer")

        login()
        waitText("Weiterschauen")
        shot("03-startseite")

        compose.onAllNodesWithText("Filme").onFirst().performClick()
        waitText("Titel")
        shot("04-bibliothek")

        compose.onAllNodesWithText("Testfilm", substring = true).onFirst().performClick()
        waitText("Abspielen")
        shot("05-film")

        compose.onNodeWithText("Start").performClick()
        waitText("Weiterschauen")
        compose.onAllNodesWithText("Serien").onFirst().performClick()
        waitText("Titel")
        compose.onAllNodesWithText("Testserie").onFirst().performClick()
        waitText("Staffel 1")
        shot("06-serie")

        compose.onNodeWithText("Suche").performClick()
        waitText("Mindestens")
        compose.onAllNodes(hasText("Filme, Serien", substring = true)).onFirst().performTextInput("Test")
        waitText("Titel")
        shot("07-suche")

        compose.onNodeWithText("Einstellungen").performClick()
        waitText("Hardware-Dekodierung")
        shot("08-einstellungen")
    }

    @Test
    @Config(qualifiers = "w960dp-h540dp-land-television-xhdpi")
    fun tv() {
        login()
        compose.setContent { JellyRustRoot() }
        waitText("Serien")
        shot("10-tv-startseite")
    }

    @Test
    @Config(qualifiers = "w891dp-h411dp-xxhdpi")
    fun player() {
        login()
        val api = Session.requireApi()
        val episode = runBlocking {
            api.items(mapOf("includeItemTypes" to "Episode", "recursive" to true, "sortBy" to "SortName")).items.first()
        }
        val fake = FakeMpv()
        val player = MpvPlayer(compose.activity, Session.settings) { fake }
        val ui = PlayerUiState()
        var controller: PlayerController? = null
        compose.setContent {
            // Im Test über den Compose-Dispatcher, wie in der App über lifecycleScope.
            val scope = androidx.compose.runtime.rememberCoroutineScope()
            val c = androidx.compose.runtime.remember { PlayerController(api, player, Session.settings, scope) {} }
            controller = c
            androidx.compose.runtime.LaunchedEffect(Unit) { c.start(episode.id, 0L) }
            JellyRustTheme { PlayerScreen(c, ui, inPip = false, onBack = {}) }
        }
        try {
            compose.waitUntil(20_000) { fake.loaded }
        } catch (e: Throwable) {
            throw AssertionError("Player lud nicht: error=${controller?.error} loading=${controller?.loading}", e)
        }
        settle()
        fake.emit(player)
        shot("20-player")
        ui.menu = Menu.Audio
        shot("21-player-tonspur")
        ui.menu = Menu.Subtitles
        shot("22-player-untertitel")
    }
}

/**
 * Bedienung des Players nur mit der Fernbedienung (Fire TV / Android TV):
 * Fokus wandert per Steuerkreuz, die Zeitleiste spult mit Links/Rechts.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w960dp-h540dp-land-television-xhdpi")
class RemoteControlTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private val url = System.getProperty("JELLYFIN_TEST_URL")

    @Before
    fun setUp() {
        assumeTrue(!url.isNullOrBlank())
        val ctx = ApplicationProvider.getApplicationContext<android.content.Context>()
        coil3.SingletonImageLoader.setUnsafe(
            coil3.ImageLoader.Builder(ctx)
                .components { add(coil3.network.okhttp.OkHttpNetworkFetcherFactory(callFactory = { Jellyfin.defaultHttp })) }
                .allowHardware(false)
                // Bilder im Test-Thread dekodieren: Dekodiert Robolectrics Grafik-Bibliothek
                // parallel in einem Hintergrund-Thread, bricht die JVM gelegentlich ab
                // („JniConstants: Class not found: java/nio/FloatBuffer“).
                .decoderCoroutineContext(kotlinx.coroutines.Dispatchers.Main)
                .build(),
        )
    }

    @org.junit.After
    fun tearDown() {
        // Laufende Bild-Downloads beenden, bevor Robolectric die Umgebung abbaut.
        val ctx = ApplicationProvider.getApplicationContext<android.content.Context>()
        coil3.SingletonImageLoader.get(ctx).shutdown()
        compose.waitForIdle()
    }

    private fun key(code: Int) {
        compose.runOnUiThread {
            compose.activity.dispatchKeyEvent(android.view.KeyEvent(android.view.KeyEvent.ACTION_DOWN, code))
            compose.activity.dispatchKeyEvent(android.view.KeyEvent(android.view.KeyEvent.ACTION_UP, code))
        }
        compose.waitForIdle()
    }

    private val slider = androidx.compose.ui.test.SemanticsMatcher.keyIsDefined(
        androidx.compose.ui.semantics.SemanticsProperties.ProgressBarRangeInfo,
    )

    private fun focusedIsSlider(): Boolean =
        compose.onAllNodes(androidx.compose.ui.test.isFocused() and slider, useUnmergedTree = true)
            .fetchSemanticsNodes().isNotEmpty()

    private fun leaveTouchMode() {
        // Fernseher ohne Touchscreen starten nicht im Touch-Modus (Robolectric schon).
        compose.runOnUiThread {
            val root = android.view.View::class.java.getMethod("getViewRootImpl").invoke(compose.activity.window.decorView)
            val m = root.javaClass.getDeclaredMethod("ensureTouchMode", Boolean::class.javaPrimitiveType)
            m.isAccessible = true
            m.invoke(root, false)
        }
        compose.waitForIdle()
    }

    private fun focusedText(): String =
        compose.onAllNodes(androidx.compose.ui.test.isFocused(), false).fetchSemanticsNodes()
            .joinToString { n ->
                (n.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.Text) { null }?.joinToString() ?: "") +
                    (n.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.ContentDescription) { null }?.joinToString() ?: "")
            }

    private fun login() = runBlocking {
        val ctx = ApplicationProvider.getApplicationContext<android.content.Context>()
        Session.init(ctx)
        val a = Session.newClient(Jellyfin.normalizeServerUrl(url!!))
        val r = a.authenticate("jellyrust", "test123")
        Session.activate(SavedLogin(a.server, "Testserver", r.user.id, r.user.name, r.accessToken))
        Session.requireApi()
    }

    /** Startseite nur mit dem Steuerkreuz: Fokus erreicht einen Titel, OK öffnet ihn. */
    @Test
    fun homeWithDpad() {
        assumeTrue(!url.isNullOrBlank())
        login()
        compose.setContent { JellyRustRoot() }
        // Warten, bis die Startseite geladen ist („Serien“ steht schon vorher in der Seitenleiste).
        compose.waitUntil(20_000) { compose.onAllNodesWithText("Als Nächstes", substring = true).fetchSemanticsNodes().isNotEmpty() }
        compose.waitForIdle()
        leaveTouchMode()
        val seen = mutableListOf<String>()
        // Erste Taste setzt den Fokus.
        val D = android.view.KeyEvent.KEYCODE_DPAD_DOWN
        val R = android.view.KeyEvent.KEYCODE_DPAD_RIGHT
        val L = android.view.KeyEvent.KEYCODE_DPAD_LEFT
        val U = android.view.KeyEvent.KEYCODE_DPAD_UP
        for (k in listOf(R, L, R, L, D, R, D, D, L, U, R)) {
            key(k)
            seen += mapOf(D to "↓", R to "→", L to "←", U to "↑")[k] + focusedText()
        }
        System.err.println("Fokusweg: $seen")
        // Links aus dem Inhalt: gewählter Eintrag der Seitenleiste („Start“). Rechts: zurück in den Inhalt.
        assertEquals("←Start", seen[1])
        assertTrue("Rechts aus der Leiste nicht im Inhalt: $seen", seen[2].startsWith("→") && seen[2] != "→Start")
        assertEquals("↓Suche", seen[4])
        assertTrue("Rechts von „Suche“ nicht im Inhalt: $seen", seen[5] != "→Suche")
        assertTrue("Kein Titel erreicht: $seen", seen.any { it.startsWith("↓") && it.contains("Test") })
        assertEquals("←Start", seen[8])
    }

    @Test
    fun seekBarWithDpad() {
        assumeTrue(!url.isNullOrBlank())
        val api = login()
        val episode = runBlocking {
            api.items(mapOf("includeItemTypes" to "Episode", "recursive" to true, "sortBy" to "SortName")).items.first()
        }
        val fake = FakeMpv()
        val player = MpvPlayer(compose.activity, Session.settings) { fake }
        val ui = PlayerUiState()
        var controller: PlayerController? = null
        compose.setContent {
            val scope = androidx.compose.runtime.rememberCoroutineScope()
            val c = androidx.compose.runtime.remember { PlayerController(api, player, Session.settings, scope) {} }
            controller = c
            androidx.compose.runtime.LaunchedEffect(Unit) { c.start(episode.id, 0L) }
            JellyRustTheme { PlayerScreen(c, ui, inPip = false, onBack = {}) }
        }
        compose.waitUntil(20_000) { fake.loaded }
        fake.emit(player)
        fake.pauseNow() // sonst blendet der Player die Leiste aus
        compose.waitForIdle()
        ui.hide()
        compose.waitForIdle()
        leaveTouchMode()
        ui.show()
        compose.waitForIdle()
        org.junit.Assert.assertTrue(
            "Abspielknopf hat keinen Fokus",
            compose.onAllNodes(androidx.compose.ui.test.isFocused() and androidx.compose.ui.test.hasContentDescription("Pause", substring = true).or(androidx.compose.ui.test.hasContentDescription("Abspielen")), useUnmergedTree = false).fetchSemanticsNodes().isNotEmpty(),
        )

        // Vom Abspielknopf nach unten auf die Zeitleiste.
        key(android.view.KeyEvent.KEYCODE_DPAD_DOWN)
        org.junit.Assert.assertTrue("Zeitleiste hat keinen Fokus", focusedIsSlider())

        // Dreimal rechts: noch kein Sprung, erst nach der kurzen Pause.
        fake.commands.clear()
        repeat(3) { key(android.view.KeyEvent.KEYCODE_DPAD_RIGHT) }
        org.junit.Assert.assertTrue(fake.commands.none { it.firstOrNull() == "seek" })
        compose.mainClock.advanceTimeBy(1500)
        compose.waitForIdle()
        val seek = fake.commands.lastOrNull { it.firstOrNull() == "seek" }
        val step = Session.settings.seekForwardSeconds
        org.junit.Assert.assertEquals(listOf("seek", "%.3f".format(java.util.Locale.ROOT, 1312.0 + 3 * step), "absolute"), seek)

        // Hoch verlässt die Leiste wieder (kein Spulen).
        fake.commands.clear()
        key(android.view.KeyEvent.KEYCODE_DPAD_UP)
        org.junit.Assert.assertFalse("Fokus hängt in der Zeitleiste", focusedIsSlider())
        org.junit.Assert.assertTrue(fake.commands.none { it.firstOrNull() == "seek" })

        compose.runOnUiThread {
            controller?.close()
            player.stop()
            player.destroy()
        }
        compose.waitForIdle()
    }
}

/** Ersatz für libmpv: simuliert eine laufende Wiedergabe mit Spuren. */
internal class FakeMpv : MpvBackend {
    @Volatile var loaded = false
    private var observer: MPVLib.EventObserver? = null
    private val props = mutableMapOf<String, Any>(
        "track-list/count" to 4,
        "track-list/0/type" to "video", "track-list/0/id" to 1,
        "track-list/1/type" to "audio", "track-list/1/id" to 1, "track-list/1/lang" to "deu", "track-list/1/codec" to "eac3",
        "track-list/1/demux-channel-count" to 6, "track-list/1/selected" to true, "track-list/1/default" to true,
        "track-list/2/type" to "audio", "track-list/2/id" to 2, "track-list/2/lang" to "eng", "track-list/2/codec" to "truehd",
        "track-list/2/demux-channel-count" to 8, "track-list/2/title" to "Dolby Atmos",
        "track-list/3/type" to "sub", "track-list/3/id" to 1, "track-list/3/lang" to "deu", "track-list/3/codec" to "ass",
        "track-list/3/title" to "Vollständig",
        "video-codec" to "hevc", "video-params/w" to 3840, "video-params/h" to 2160, "hwdec-current" to "mediacodec",
    )

    fun emit(p: MpvPlayer, position: Double = 1312.0) {
        val o = observer ?: return
        o.event(MPVLib.MpvEvent.MPV_EVENT_FILE_LOADED)
        o.eventProperty("duration", 2640.0)
        o.eventProperty("time-pos", position)
        o.eventProperty("demuxer-cache-time", 1400.0)
        o.eventProperty("pause", false)
        o.eventProperty("paused-for-cache", false)
        o.eventProperty("hwdec-current", "mediacodec")
        o.event(MPVLib.MpvEvent.MPV_EVENT_PLAYBACK_RESTART)
    }

    fun pauseNow() {
        observer?.eventProperty("pause", true)
    }

    override fun setOptionString(name: String, value: String) = 0
    override fun init() {}
    override fun destroy() {}
    override fun attachSurface(surface: Surface) {}
    override fun detachSurface() {}
    val commands = java.util.Collections.synchronizedList(mutableListOf<List<String>>())
    override fun command(args: Array<String>) {
        commands += args.toList()
        if (args.firstOrNull() == "loadfile") loaded = true
    }
    override fun getPropertyInt(name: String) = props[name] as? Int
    override fun getPropertyBoolean(name: String) = props[name] as? Boolean ?: if (name.startsWith("track-list/")) false else null
    override fun getPropertyString(name: String) = props[name]?.toString()
    override fun setPropertyInt(name: String, value: Int) {}
    override fun setPropertyDouble(name: String, value: Double) {}
    override fun setPropertyBoolean(name: String, value: Boolean) {}
    override fun setPropertyString(name: String, value: String) {}
    override fun observeProperty(name: String, format: Int) {}
    override fun addObserver(o: MPVLib.EventObserver) { observer = o }
    override fun removeObserver(o: MPVLib.EventObserver) {}
}
