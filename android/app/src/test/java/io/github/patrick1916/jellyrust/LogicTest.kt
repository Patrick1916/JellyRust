package io.github.patrick1916.jellyrust

import io.github.patrick1916.jellyrust.api.ClientInfo
import io.github.patrick1916.jellyrust.api.DeviceProfiles
import io.github.patrick1916.jellyrust.api.Item
import io.github.patrick1916.jellyrust.api.Jellyfin
import io.github.patrick1916.jellyrust.api.JellyfinJson
import io.github.patrick1916.jellyrust.data.Updater
import io.github.patrick1916.jellyrust.ui.formatClock
import io.github.patrick1916.jellyrust.ui.formatRuntime
import io.github.patrick1916.jellyrust.ui.episodeCode
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LogicTest {
    @Test
    fun serverUrlIsNormalized() {
        assertEquals("http://jelly.local:8096", Jellyfin.normalizeServerUrl(" jelly.local:8096 "))
        assertEquals("https://media.example.org", Jellyfin.normalizeServerUrl("https://media.example.org/"))
        assertEquals("https://media.example.org/jellyfin", Jellyfin.normalizeServerUrl("https://media.example.org/jellyfin/web/index.html"))
        assertEquals("http://192.168.1.10:8096", Jellyfin.normalizeServerUrl("http://192.168.1.10:8096/web/"))
        assertEquals("https://x.org", Jellyfin.normalizeServerUrl("https://x.org:443"))
    }

    @Test
    fun authHeaderContainsDeviceAndToken() {
        val h = Jellyfin.authHeader(ClientInfo("JellyRust Android", "Pixel \"9\"", "abc", "1.0"), "tok")
        assertEquals(
            "MediaBrowser Client=\"JellyRust Android\", Device=\"Pixel '9'\", DeviceId=\"abc\", Version=\"1.0\", Token=\"tok\"",
            h,
        )
        assertFalse(Jellyfin.authHeader(ClientInfo("a", "b", "c", "d"), null).contains("Token"))
    }

    @Test
    fun itemJsonInPascalCaseIsRead() {
        val json = """
            {"Id":"1","Name":"Folge","Type":"Episode","RunTimeTicks":27000000000,"IndexNumber":3,"ParentIndexNumber":2,
             "ImageTags":{"Primary":"t"},"UserData":{"PlaybackPositionTicks":50,"Played":false,"IsFavorite":true},
             "MediaSources":[{"Id":"s","ETag":"e","SupportsDirectPlay":true,"MediaStreams":[{"Index":0,"Type":"Video","Codec":"hevc"}]}],
             "Unbekannt":42}
        """.trimIndent()
        val item = JellyfinJson.decodeFromString<Item>(json)
        assertEquals("Episode", item.type)
        assertEquals("e", item.mediaSources.single().eTag)
        assertEquals("hevc", item.mediaSources.single().mediaStreams.single().codec)
        assertTrue(item.userData!!.isFavorite)
        assertEquals("S2:F3", episodeCode(item))
        assertEquals("45 Min.", formatRuntime(item.runTimeTicks))
    }

    @Test
    fun formatting() {
        assertEquals("1 Std. 30 Min.", formatRuntime(54_000_000_000))
        assertEquals("2 Std.", formatRuntime(72_000_000_000))
        assertEquals("1:02:03", formatClock(3723.4))
        assertEquals("0:09", formatClock(9.9))
    }

    @Test
    fun deviceProfileAllowsDirectPlayForEverything() {
        val p = DeviceProfiles.mpv()
        val types = p["DirectPlayProfiles"]!!.jsonArray.map { it.jsonObject["Type"]!!.jsonPrimitive.content }
        assertEquals(listOf("Video", "Audio"), types)
        // Keine Einschränkung auf Container oder Codecs: mpv spielt alles.
        assertFalse(p["DirectPlayProfiles"]!!.jsonArray.any { it.jsonObject.containsKey("VideoCodec") })
    }

    @Test
    fun updateVersionsCompare() {
        assertTrue(Updater.isNewer("0.13.0", "0.12.9"))
        assertTrue(Updater.isNewer("v1.0.0", "0.99.0"))
        assertFalse(Updater.isNewer("0.12.0", "0.12.0"))
        assertFalse(Updater.isNewer("0.11.5", "0.12.0"))
    }

    @Test
    fun updatePicksApkForProcessor() {
        val names = listOf(
            "jellyrust-0.13.0-android.apk",
            "jellyrust-0.13.0-android-arm64.apk",
            "jellyrust-0.13.0-android-armv7.apk",
            "jellyrust-0.13.0-android-x86_64.apk",
            "jellyrust-0.13.0-samsung-tv.wgt",
        )
        assertEquals("jellyrust-0.13.0-android-arm64.apk", Updater.pickAsset(names, listOf("arm64-v8a", "armeabi-v7a")))
        assertEquals("jellyrust-0.13.0-android-armv7.apk", Updater.pickAsset(names, listOf("armeabi-v7a")))
        assertEquals("jellyrust-0.13.0-android.apk", Updater.pickAsset(names, listOf("mips")))
    }
}

class LanguageTest {
    @Test
    fun threeLetterCodesBecomeNames() {
        assertEquals("Deutsch", io.github.patrick1916.jellyrust.ui.languageName("deu"))
        assertEquals("Deutsch", io.github.patrick1916.jellyrust.ui.languageName("ger"))
        assertEquals("Englisch", io.github.patrick1916.jellyrust.ui.languageName("eng"))
        assertEquals("Französisch", io.github.patrick1916.jellyrust.ui.languageName("fre"))
        assertEquals(null, io.github.patrick1916.jellyrust.ui.languageName("und"))
    }
}

class DefaultPortTest {
    @org.junit.Test
    fun addsPortOnlyWhenMissing() {
        org.junit.Assert.assertEquals("http://192.168.1.5:8096", io.github.patrick1916.jellyrust.api.Jellyfin.withDefaultPort("http://192.168.1.5"))
        org.junit.Assert.assertNull(io.github.patrick1916.jellyrust.api.Jellyfin.withDefaultPort("http://192.168.1.5:8920"))
    }

    @Test
    fun copiesDecoderOutputWhenBufferIsPadded() {
        val mp = io.github.patrick1916.jellyrust.player.MpvPlayer
        // 1080 wird vom Decoder auf 1088 aufgerundet -> sonst grüner Balken.
        assertEquals(mp.HWDEC_COPY, mp.hwdecFor(1080))
        assertEquals(mp.HWDEC_COPY, mp.hwdecFor(720))
        assertEquals(mp.HWDEC_COPY, mp.hwdecFor(1040))
        assertEquals(mp.HWDEC_DIRECT, mp.hwdecFor(2160))
        assertEquals(mp.HWDEC_DIRECT, mp.hwdecFor(1024))
        assertEquals(mp.HWDEC_DIRECT, mp.hwdecFor(null))
    }
}
