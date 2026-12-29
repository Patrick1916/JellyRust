package io.github.patrick1916.jellyrust.ui

import android.content.Context
import androidx.navigation.NavController
import io.github.patrick1916.jellyrust.api.Item
import io.github.patrick1916.jellyrust.player.PlayerActivity
import kotlinx.serialization.Serializable

@Serializable object HomeRoute
@Serializable object SearchRoute
@Serializable object FavoritesRoute
@Serializable object SettingsRoute

@Serializable
data class LibraryRoute(
    val title: String,
    val parentId: String? = null,
    val collectionType: String? = null,
    val personId: String? = null,
    val genre: String? = null,
    /** Mit „Nur ungesehene“ starten (aus der Übersicht übernommen). */
    val unplayed: Boolean = false,
)

@Serializable
data class DetailRoute(val id: String, val seasonId: String? = null)

/** Gemeinsame Navigation aller Seiten. */
class Navigator(private val nav: NavController, private val context: Context) {
    fun back() {
        nav.popBackStack()
    }

    fun open(item: Item, unplayed: Boolean = false) {
        when (item.type) {
            "Movie", "Series", "Episode", "Video", "MusicVideo", "Trailer" -> nav.navigate(DetailRoute(item.id))
            "Season" -> nav.navigate(DetailRoute(item.seriesId ?: item.id, seasonId = item.id))
            "Person" -> nav.navigate(LibraryRoute(title = item.name, personId = item.id))
            "CollectionFolder", "UserView" -> nav.navigate(LibraryRoute(item.name, item.id, item.collectionType))
            else -> nav.navigate(LibraryRoute(item.name, item.id, item.collectionType ?: item.type.lowercase(), unplayed = unplayed))
        }
    }

    fun openLibrary(route: LibraryRoute) = nav.navigate(route)

    fun openDetail(id: String) = nav.navigate(DetailRoute(id))

    /** Startet die Wiedergabe; ohne fromStart an der gespeicherten Stelle. */
    fun play(item: Item, fromStart: Boolean = false) {
        PlayerActivity.start(context, item.id, if (fromStart) 0L else null)
    }

    fun playId(id: String, startTicks: Long? = null) {
        PlayerActivity.start(context, id, startTicks)
    }
}
