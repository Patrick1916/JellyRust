package io.github.patrick1916.jellyrust.ui.screens

import io.github.patrick1916.jellyrust.ui.components.shelfKey
import androidx.activity.compose.BackHandler
import androidx.compose.animation.Crossfade
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import io.github.patrick1916.jellyrust.api.Item
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.ui.JrColors
import io.github.patrick1916.jellyrust.ui.Navigator
import io.github.patrick1916.jellyrust.ui.cardSubtitle
import io.github.patrick1916.jellyrust.ui.components.LocalPageFocus
import io.github.patrick1916.jellyrust.ui.components.PinnedBringIntoView
import io.github.patrick1916.jellyrust.ui.components.PosterCard
import io.github.patrick1916.jellyrust.ui.components.Shelf
import io.github.patrick1916.jellyrust.ui.components.ThumbCard
import io.github.patrick1916.jellyrust.ui.components.backdropUrl
import io.github.patrick1916.jellyrust.ui.episodeCode
import io.github.patrick1916.jellyrust.ui.formatRuntime
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Eine Reihe der Startseite. */
private class HomeRow(val title: String, val items: List<Item>, val plays: Boolean)

/**
 * Startseite am Fernseher: oben groß der Titel unter dem Cursor und was OK damit tut,
 * darunter die Reihen. Die gewählte Reihe steht immer an derselben Stelle.
 */
@Composable
internal fun TvHome(d: HomeData, nav: Navigator) {
    val rows = remember(d) {
        listOf(HomeRow("Weiterschauen", d.resume, true), HomeRow("Als Nächstes", d.nextUp, true))
            .plus(d.latest.map { (v, l) -> HomeRow("Neu in ${v.name}", l, false) })
            .filter { it.items.isNotEmpty() }
    }
    if (rows.isEmpty()) {
        Text(
            "Hier ist noch nichts. Sobald dein Server Filme oder Serien hat, erscheinen sie hier.",
            Modifier.padding(32.dp), color = JrColors.muted,
        )
        return
    }
    var current by remember(rows) { mutableStateOf(rows.first().items.first() to rows.first().plays) }
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val page = LocalPageFocus.current
    val firstKey = shelfKey(rows.first().title, rows.first().items.first().id)

    // „Zurück“ führt erst an den Anfang der Seite.
    BackHandler(enabled = page?.last != null && page.last != firstKey) {
        scope.launch {
            list.scrollToItem(0)
            page?.last = firstKey
            repeat(20) {
                androidx.compose.runtime.withFrameNanos { }
                if (page?.restore(it) == true) return@launch
            }
        }
    }

    val titleSpace = with(LocalDensity.current) { 52.dp.toPx() }
    Column(Modifier.fillMaxSize()) {
        Preview(current.first, current.second, Modifier.fillMaxWidth().height(224.dp))
        CompositionLocalProvider(LocalBringIntoViewSpec provides remember(titleSpace) { PinnedBringIntoView(titleSpace) }) {
            LazyColumn(Modifier.fillMaxSize(), state = list, contentPadding = PaddingValues(bottom = 60.dp)) {
                items(rows, key = { it.title }) { row ->
                    Shelf(row.title, row.items, { it.id }, initial = row === rows.first(), onFocus = { current = it to row.plays }) { item, m ->
                        if (row.plays) {
                            ThumbCard(item, onClick = { nav.play(item) }, modifier = m, onLongClick = { nav.open(item) })
                        } else {
                            PosterCard(item, onClick = { nav.open(item) }, modifier = m)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Preview(item: Item, plays: Boolean, modifier: Modifier) {
    val api = Session.api ?: return
    // Bild erst wechseln, wenn der Cursor kurz steht.
    var picture by remember { mutableStateOf(api.backdropUrl(item)) }
    LaunchedEffect(item.id) {
        delay(250)
        picture = api.backdropUrl(item)
    }
    Box(modifier) {
        Crossfade(picture, Modifier.align(Alignment.CenterEnd).fillMaxHeight().width(480.dp), label = "bild") { url ->
            AsyncImage(url, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        }
        Box(
            Modifier.align(Alignment.CenterEnd).fillMaxHeight().width(480.dp)
                .background(Brush.horizontalGradient(0f to JrColors.bg, 0.6f to Color.Transparent))
                .background(Brush.verticalGradient(0.6f to Color.Transparent, 1f to JrColors.bg)),
        )
        Column(
            Modifier.align(Alignment.CenterStart).padding(start = 24.dp, top = 16.dp).widthIn(max = 500.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            val episode = item.type == "Episode"
            Text(
                if (episode) item.seriesName ?: item.name else item.name,
                style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
            val meta = if (episode) {
                listOfNotNull(episodeCode(item), item.name, formatRuntime(item.runTimeTicks))
            } else {
                listOfNotNull(cardSubtitle(item), formatRuntime(item.runTimeTicks), item.genres.take(2).joinToString(", ").ifEmpty { null })
            }
            Text(meta.joinToString("  ·  "), color = JrColors.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                item.overview.orEmpty(), minLines = 3, maxLines = 3, overflow = TextOverflow.Ellipsis,
                style = MaterialTheme.typography.bodyMedium,
            )
            Text(
                if (plays) "OK: abspielen   ·   OK halten: Details" else "OK: Details",
                color = JrColors.accentHover, style = MaterialTheme.typography.labelLarge,
            )
        }
    }
}
