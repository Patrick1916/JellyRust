package io.github.patrick1916.jellyrust.ui.screens

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.patrick1916.jellyrust.api.Item
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.ui.Navigator
import io.github.patrick1916.jellyrust.ui.components.EmptyHint
import io.github.patrick1916.jellyrust.ui.components.ErrorBox
import io.github.patrick1916.jellyrust.ui.components.Load
import io.github.patrick1916.jellyrust.ui.components.LoadingBox
import io.github.patrick1916.jellyrust.ui.components.PosterCard
import io.github.patrick1916.jellyrust.ui.components.Refresh
import io.github.patrick1916.jellyrust.ui.components.Shelf
import io.github.patrick1916.jellyrust.ui.components.ThumbCard
import io.github.patrick1916.jellyrust.ui.components.rememberLoad

private val groups = listOf(
    "Movie" to "Filme",
    "Series" to "Serien",
    "Episode" to "Folgen",
    "BoxSet" to "Sammlungen",
)

private fun List<Item>.firstGroup() = groups.firstOrNull { g -> any { it.type == g.first } }?.first

@Composable
fun FavoritesScreen(nav: Navigator) {
    var reload by remember { mutableIntStateOf(0) }
    val state = rememberLoad(reload, Refresh.version) {
        Session.requireApi().items(
            mapOf(
                "filters" to "IsFavorite", "recursive" to true,
                "includeItemTypes" to groups.joinToString(",") { it.first },
                "sortBy" to "SortName", "limit" to 500,
            ),
        ).items
    }
    when (state) {
        Load.Loading -> LoadingBox()
        is Load.Failed -> ErrorBox(state.message) { reload++ }
        is Load.Ready -> {
            val byType: Map<String, List<Item>> = state.value.groupBy { it.type }
            LazyColumn(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.statusBars)) {
                item {
                    Text("Favoriten", Modifier.padding(start = 16.dp, top = 12.dp), style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                }
                if (state.value.isEmpty()) {
                    item { EmptyHint("Noch keine Favoriten. Tippe auf einer Detailseite auf „Favorit“.") }
                }
                items(groups.filter { byType[it.first]?.isNotEmpty() == true }, key = { it.first }) { (type, label) ->
                    val list = byType[type].orEmpty()
                    Shelf(label, list, { it.id }, initial = type == state.value.firstGroup()) { it, m ->
                        if (type == "Episode") ThumbCard(it, onClick = { nav.open(it) }, modifier = m) else PosterCard(it, onClick = { nav.open(it) }, modifier = m)
                    }
                }
            }
        }
    }
}
