package io.github.patrick1916.jellyrust

import io.github.patrick1916.jellyrust.api.ClientInfo
import io.github.patrick1916.jellyrust.api.Jellyfin
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test

/**
 * Läuft gegen einen echten Jellyfin-Server (scripts/ci-jellyfin.sh), wenn
 * JELLYFIN_TEST_URL gesetzt ist; sonst übersprungen.
 */
class ApiIntegrationTest {
    private val url = System.getProperty("JELLYFIN_TEST_URL") ?: System.getenv("JELLYFIN_TEST_URL")
    private lateinit var api: Jellyfin

    @Before
    fun login() = runBlocking {
        assumeTrue("JELLYFIN_TEST_URL nicht gesetzt", !url.isNullOrBlank())
        api = Jellyfin(Jellyfin.normalizeServerUrl(url!!), ClientInfo("JellyRust Android Test", "JUnit", "jr-android-test", "0.0.0"))
        val user = System.getProperty("JELLYFIN_TEST_USER") ?: "jellyrust"
        val pw = System.getProperty("JELLYFIN_TEST_PASSWORD") ?: "test123"
        val r = api.authenticate(user, pw)
        assertTrue(r.accessToken.isNotEmpty())
    }

    @Test
    fun browseLibraries() = runBlocking {
        val info = api.publicInfo()
        assertTrue(info.version.isNotEmpty())
        val views = api.views().items
        assertTrue("Film- und Serienbibliothek erwartet", views.any { it.collectionType == "movies" } && views.any { it.collectionType == "tvshows" })
        val movies = api.items(mapOf("includeItemTypes" to "Movie", "recursive" to true, "sortBy" to "SortName")).items
        assertTrue(movies.isNotEmpty())
        val movie = api.item(movies.first().id)
        assertEquals("Movie", movie.type)
        assertTrue(movie.mediaSources.isNotEmpty())

        val series = api.items(mapOf("includeItemTypes" to "Series", "recursive" to true)).items.first()
        val seasons = api.seasons(series.id).items
        assertTrue(seasons.isNotEmpty())
        val eps = api.episodes(series.id, seasons.first().id).items
        assertTrue(eps.size >= 2)
        // Nächste Folge über startItemId (so findet der Player die Folge danach).
        val next = api.episodes(series.id, startItemId = eps[0].id, limit = 2).items
        assertEquals(eps[1].id, next[1].id)

        assertTrue(api.search("Test").items.isNotEmpty())
        api.resume()
        api.nextUp()
        views.filter { it.collectionType == "movies" }.forEach { api.latest(it.id) }
    }

    @Test
    fun playbackUsesDirectPlay() = runBlocking {
        val movie = api.items(mapOf("includeItemTypes" to "Movie", "recursive" to true)).items.first()
        val info = api.playbackInfo(movie.id, null)
        val src = info.mediaSources.first()
        assertTrue("mpv-Profil soll Direct Play erlauben", src.supportsDirectPlay)
        val (stream, method) = api.streamUrl(movie.id, src, info.playSessionId)
        assertEquals("DirectPlay", method)
        assertTrue(stream.contains("/Videos/${movie.id}/stream") && stream.contains("static=true"))
        // Datei ist mit dem ApiKey abrufbar (so lädt mpv sie).
        val resp = Jellyfin.defaultHttp.newCall(okhttp3.Request.Builder().url(stream).header("Range", "bytes=0-1023").build()).execute()
        resp.use { assertTrue("Stream nicht abrufbar: ${it.code}", it.code == 200 || it.code == 206) }

        val item = api.playbackItem(movie.id)
        api.mediaSegments(movie.id)
        val report = buildJsonObject {
            put("ItemId", movie.id)
            put("MediaSourceId", src.id)
            info.playSessionId?.let { put("PlaySessionId", it) }
            put("PositionTicks", 50_000_000L)
            put("IsPaused", false)
            put("PlayMethod", method)
            put("CanSeek", true)
        }
        api.reportStart(report)
        api.reportProgress(report)
        api.reportStopped(report)
        // Jellyfin markiert kurze Videos beim Stopp als gesehen; zurücksetzen.
        api.setPlayed(movie.id, false)
        assertTrue(item.chapters.isEmpty() || item.chapters.first().startPositionTicks >= 0)
    }

    @Test
    fun favoritesAndPlayedState() = runBlocking {
        val movie = api.items(mapOf("includeItemTypes" to "Movie", "recursive" to true)).items.first()
        assertTrue(api.setFavorite(movie.id, true).isFavorite)
        assertFalse(api.setFavorite(movie.id, false).isFavorite)
        assertTrue(api.setPlayed(movie.id, true).played)
        assertFalse(api.setPlayed(movie.id, false).played)
    }

    @Test
    fun accountSettingAutoplay() = runBlocking {
        val before = api.nextEpisodeAutoPlay()
        api.setNextEpisodeAutoPlay(!before)
        assertEquals(!before, api.nextEpisodeAutoPlay())
        api.setNextEpisodeAutoPlay(before)
        assertEquals(before, api.nextEpisodeAutoPlay())
    }
}
