package io.github.patrick1916.jellyrust.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.patrick1916.jellyrust.R
import io.github.patrick1916.jellyrust.api.Item
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.ui.JrColors
import io.github.patrick1916.jellyrust.ui.LibraryRoute
import io.github.patrick1916.jellyrust.ui.Navigator
import io.github.patrick1916.jellyrust.ui.components.EmptyHint
import io.github.patrick1916.jellyrust.ui.components.ErrorBox
import io.github.patrick1916.jellyrust.ui.components.JrIcon
import io.github.patrick1916.jellyrust.ui.components.PosterCard
import io.github.patrick1916.jellyrust.ui.components.Refresh
import io.github.patrick1916.jellyrust.ui.components.ThumbCard
import io.github.patrick1916.jellyrust.ui.components.userMessage

private enum class Sort(val label: String, val sortBy: String, val order: String) {
    Name("Name", "SortName", "Ascending"),
    Added("Zuletzt hinzugefügt", "DateCreated,SortName", "Descending"),
    Year("Erscheinungsjahr", "ProductionYear,PremiereDate,SortName", "Descending"),
    Rating("Bewertung", "CommunityRating,SortName", "Descending"),
    Played("Zuletzt gesehen", "DatePlayed,SortName", "Descending"),
    Random("Zufall", "Random", "Ascending"),
}

private const val PAGE = 100

@Composable
fun LibraryScreen(route: LibraryRoute, nav: Navigator) {
    var sort by rememberSaveable { mutableStateOf(Sort.Name) }
    var unplayed by rememberSaveable { mutableStateOf(route.unplayed) }
    var sortMenu by remember { mutableStateOf(false) }
    val items = remember { mutableStateListOf<Item>() }
    var total by remember { mutableStateOf(-1) }
    var loading by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var generation by remember { mutableStateOf(0) }
    var retry by remember { mutableStateOf(0) }
    val grid = rememberLazyGridState()

    val types = when {
        route.personId != null || route.genre != null -> "Movie,Series"
        route.collectionType == "movies" -> "Movie"
        route.collectionType == "tvshows" -> "Series"
        route.collectionType == "boxsets" -> "BoxSet"
        else -> null
    }
    val recursive = types != null
    // Ordner mit Folgen/Videos zeigen breite Bilder.
    val wideCards = route.collectionType == "homevideos"

    suspend fun loadMore(gen: Int) {
        if (loading || (total >= 0 && items.size >= total)) return
        loading = true
        try {
            val api = Session.requireApi()
            val r = api.items(
                mapOf(
                    "parentId" to route.parentId,
                    "personIds" to route.personId,
                    "genres" to route.genre,
                    "includeItemTypes" to types,
                    "recursive" to recursive,
                    "sortBy" to sort.sortBy,
                    "sortOrder" to sort.order,
                    "isPlayed" to if (unplayed) false else null,
                    "startIndex" to items.size,
                    "limit" to PAGE,
                    "enableTotalRecordCount" to true,
                ),
            )
            if (gen != generation) return
            items.addAll(r.items)
            total = r.totalRecordCount
            error = null
        } catch (e: Exception) {
            error = e.userMessage()
        } finally {
            loading = false
        }
    }

    LaunchedEffect(sort, unplayed, retry, Refresh.version) {
        generation++
        items.clear()
        total = -1
        loading = false
        loadMore(generation)
        grid.scrollToItem(0)
    }

    val nearEnd by remember {
        derivedStateOf {
            val last = grid.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0
            last >= items.size - 20
        }
    }
    LaunchedEffect(nearEnd, items.size) {
        if (nearEnd && total > items.size) loadMore(generation)
    }

    Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.statusBars)) {
        Row(Modifier.fillMaxWidth().padding(start = 4.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = { nav.back() }) { JrIcon(R.drawable.ic_arrow_back, "Zurück") }
            Column(Modifier.weight(1f)) {
                Text(route.title, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (total >= 0) Text("$total Titel", color = JrColors.muted, style = MaterialTheme.typography.bodySmall)
            }
            Box {
                IconButton(onClick = { sortMenu = true }) { JrIcon(R.drawable.ic_filter, "Sortieren") }
                DropdownMenu(expanded = sortMenu, onDismissRequest = { sortMenu = false }) {
                    Sort.entries.forEach { s ->
                        DropdownMenuItem(
                            text = { Text(s.label) },
                            onClick = { sort = s; sortMenu = false },
                            trailingIcon = { if (s == sort) JrIcon(R.drawable.ic_check, null, size = 18.dp) },
                        )
                    }
                }
            }
        }
        Row(Modifier.padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(
                selected = unplayed,
                onClick = { unplayed = !unplayed },
                label = { Text("Nur ungesehene") },
                colors = FilterChipDefaults.filterChipColors(selectedContainerColor = JrColors.accentSoft),
            )
            FilterChip(selected = true, onClick = { sortMenu = true }, label = { Text(sort.label) },
                colors = FilterChipDefaults.filterChipColors(selectedContainerColor = JrColors.surface))
        }
        val err = error
        when {
            err != null && items.isEmpty() -> ErrorBox(err) { error = null; retry++ }
            total == 0 -> EmptyHint(if (unplayed) "Alles gesehen." else "Keine Titel gefunden.")
            else -> LazyVerticalGrid(
                state = grid,
                columns = GridCells.Adaptive(if (wideCards) 220.dp else 112.dp),
                contentPadding = PaddingValues(16.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
                modifier = Modifier.fillMaxSize(),
            ) {
                items(items, key = { it.id }) { item ->
                    if (wideCards || item.type == "Episode" || item.type == "Video") {
                        ThumbCard(item, onClick = { nav.open(item, unplayed) }, width = null)
                    } else {
                        PosterCard(item, onClick = { nav.open(item, unplayed) }, width = null)
                    }
                }
                if (loading) {
                    item(span = { GridItemSpan(maxLineSpan) }) {
                        Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
                            CircularProgressIndicator(color = JrColors.accent)
                        }
                    }
                }
            }
        }
    }
}
