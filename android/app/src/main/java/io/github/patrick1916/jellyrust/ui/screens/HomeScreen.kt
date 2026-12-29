package io.github.patrick1916.jellyrust.ui.screens

import io.github.patrick1916.jellyrust.ui.components.JrButton
import io.github.patrick1916.jellyrust.ui.components.isTv
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import io.github.patrick1916.jellyrust.R
import io.github.patrick1916.jellyrust.api.Item
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.ui.JrColors
import io.github.patrick1916.jellyrust.ui.LibraryRoute
import io.github.patrick1916.jellyrust.ui.Navigator
import io.github.patrick1916.jellyrust.ui.cardSubtitle
import io.github.patrick1916.jellyrust.ui.components.ErrorBox
import io.github.patrick1916.jellyrust.ui.components.heroHeight
import io.github.patrick1916.jellyrust.ui.components.JrIcon
import io.github.patrick1916.jellyrust.ui.components.Load
import io.github.patrick1916.jellyrust.ui.components.LoadingBox
import io.github.patrick1916.jellyrust.ui.components.PosterCard
import io.github.patrick1916.jellyrust.ui.components.Refresh
import io.github.patrick1916.jellyrust.ui.components.Shelf
import io.github.patrick1916.jellyrust.ui.components.ThumbCard
import io.github.patrick1916.jellyrust.ui.components.backdropUrl
import io.github.patrick1916.jellyrust.ui.components.logoUrl
import io.github.patrick1916.jellyrust.ui.components.rememberLoad
import io.github.patrick1916.jellyrust.ui.formatRuntime
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope

internal data class HomeData(
    val views: List<Item>,
    val resume: List<Item>,
    val nextUp: List<Item>,
    val latest: List<Pair<Item, List<Item>>>,
    val hero: Item?,
)

/** Bibliotheken, die Videos enthalten (Musik kommt später). */
fun isVideoLibrary(v: Item) = v.collectionType in setOf(null, "movies", "tvshows", "boxsets", "homevideos", "musicvideos", "mixed")

private suspend fun loadHome(): HomeData = coroutineScope {
    val api = Session.requireApi()
    val views = api.views().items.filter { isVideoLibrary(it) }
    val resume = async { api.resume(20).items }
    val nextUp = async { api.nextUp(20).items }
    val latest = views.filter { it.collectionType != "boxsets" }.map { v -> async { v to runCatching { api.latest(v.id, 20) }.getOrDefault(emptyList()) } }
    // Titelbild: zufälliger Film oder Serie mit Hintergrundbild.
    val hero = async {
        runCatching {
            api.items(
                mapOf(
                    "includeItemTypes" to "Movie,Series", "recursive" to true, "sortBy" to "Random",
                    "limit" to 1, "imageTypes" to "Backdrop", "isPlayed" to false,
                ),
            ).items.firstOrNull()
        }.getOrNull()
    }
    HomeData(views, resume.await(), nextUp.await(), latest.map { it.await() }.filter { it.second.isNotEmpty() }, hero.await())
}

@Composable
fun HomeScreen(nav: Navigator) {
    var reload by remember { mutableIntStateOf(0) }
    val state = rememberLoad(reload, Refresh.version) { loadHome() }
    when (state) {
        Load.Loading -> LoadingBox()
        is Load.Failed -> ErrorBox(state.message) { reload++ }
        is Load.Ready -> PullToRefreshBox(isRefreshing = false, onRefresh = { reload++ }) {
            if (isTv()) TvHome(state.value, nav) else HomeContent(state.value, nav)
        }
    }
}

@Composable
private fun HomeContent(d: HomeData, nav: Navigator) {
    val wideLayout = isWideLayout()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 24.dp)) {
        item {
            if (d.hero != null) Hero(d.hero, nav) else Spacer(Modifier.windowInsetsPadding(WindowInsets.statusBars).height(8.dp))
        }
        // Auf breiten Bildschirmen (Fernseher, Tablet) stehen die Bibliotheken in der Seitenleiste.
        if (!wideLayout) item {
            LazyRow(
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(d.views, key = { it.id }) { v ->
                    AssistChip(
                        onClick = { nav.openLibrary(LibraryRoute(v.name, v.id, v.collectionType)) },
                        label = { Text(v.name) },
                        leadingIcon = {
                            JrIcon(libraryIcon(v.collectionType), null, size = 18.dp)
                        },
                        colors = AssistChipDefaults.assistChipColors(containerColor = JrColors.surface, labelColor = JrColors.text, leadingIconContentColor = JrColors.muted),
                        border = null,
                    )
                }
            }
        }
        item {
            Shelf("Weiterschauen", d.resume, { it.id }) { it, m -> ThumbCard(it, onClick = { nav.play(it) }, modifier = m, onLongClick = { nav.open(it) }) }
        }
        item {
            Shelf("Als Nächstes", d.nextUp, { it.id }) { it, m -> ThumbCard(it, onClick = { nav.play(it) }, modifier = m, onLongClick = { nav.open(it) }) }
        }
        items(d.latest, key = { it.first.id }) { (view, items) ->
            Shelf("Neu in ${view.name}", items, { it.id }) { it, m -> PosterCard(it, onClick = { nav.open(it) }, modifier = m) }
        }
        if (d.resume.isEmpty() && d.nextUp.isEmpty() && d.latest.isEmpty()) {
            item {
                Text(
                    "Hier ist noch nichts. Sobald dein Server Filme oder Serien hat, erscheinen sie hier.",
                    Modifier.padding(24.dp),
                    color = JrColors.muted,
                )
            }
        }
    }
}

@Composable
private fun Hero(item: Item, nav: Navigator) {
    val api = Session.api ?: return
    Box(Modifier.fillMaxWidth().height(heroHeight(16f / 10f))) {
        AsyncImage(api.backdropUrl(item), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        Box(
            Modifier.fillMaxSize().background(
                Brush.verticalGradient(0f to Color(0x66000000), 0.35f to Color.Transparent, 1f to JrColors.bg),
            ),
        )
        Column(
            Modifier.align(Alignment.BottomStart).padding(16.dp).widthIn(max = 560.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            val logo = api.logoUrl(item)
            if (logo != null) {
                AsyncImage(logo, item.name, Modifier.height(64.dp).widthIn(max = 260.dp), contentScale = ContentScale.Fit, alignment = Alignment.CenterStart)
            } else {
                Text(item.name, style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold, maxLines = 2)
            }
            val meta = listOfNotNull(cardSubtitle(item), formatRuntime(item.runTimeTicks), item.genres.take(2).joinToString(", ").ifEmpty { null })
            Text(meta.joinToString("  ·  "), color = JrColors.muted, style = MaterialTheme.typography.bodyMedium)
            item.overview?.let { Text(it, maxLines = 2, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyMedium) }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                JrButton(onClick = { if (item.type == "Series") nav.open(item) else nav.play(item) }) {
                    JrIcon(R.drawable.ic_play, null, size = 20.dp)
                    Text(if (item.type == "Series") "Ansehen" else "Abspielen", Modifier.padding(start = 6.dp))
                }
                JrButton(onClick = { nav.open(item) }, containerColor = Color(0x33FFFFFF)) { Text("Details") }
            }
        }
    }
}

/** Symbol passend zur Art der Bibliothek. */
fun libraryIcon(collectionType: String?): Int = when (collectionType) {
    "tvshows" -> R.drawable.ic_tv
    "movies" -> R.drawable.ic_movie
    else -> R.drawable.ic_folder
}

/** Breite Bildschirme (Tablet, Fernseher): Seitenleiste links statt Leiste unten. */
@Composable
fun isWideLayout(): Boolean = androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp >= 720
