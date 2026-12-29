package io.github.patrick1916.jellyrust.ui.screens

import io.github.patrick1916.jellyrust.ui.components.pullUp
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.foundation.focusGroup
import io.github.patrick1916.jellyrust.ui.components.JrButton
import io.github.patrick1916.jellyrust.ui.components.JrSecondaryButton
import io.github.patrick1916.jellyrust.ui.components.JrIconButton
import io.github.patrick1916.jellyrust.ui.components.JrChip
import io.github.patrick1916.jellyrust.ui.components.isTv
import io.github.patrick1916.jellyrust.ui.components.pageFocus
import io.github.patrick1916.jellyrust.ui.components.bleed
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import io.github.patrick1916.jellyrust.R
import io.github.patrick1916.jellyrust.api.Item
import io.github.patrick1916.jellyrust.api.MediaSource
import io.github.patrick1916.jellyrust.api.UserData
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.ui.DetailRoute
import io.github.patrick1916.jellyrust.ui.JrColors
import io.github.patrick1916.jellyrust.ui.LibraryRoute
import io.github.patrick1916.jellyrust.ui.Navigator
import io.github.patrick1916.jellyrust.ui.cardSubtitle
import io.github.patrick1916.jellyrust.ui.components.ErrorBox
import io.github.patrick1916.jellyrust.ui.components.heroHeight
import io.github.patrick1916.jellyrust.ui.components.JrIcon
import io.github.patrick1916.jellyrust.ui.components.Load
import io.github.patrick1916.jellyrust.ui.components.LoadingBox
import io.github.patrick1916.jellyrust.ui.components.PersonCard
import io.github.patrick1916.jellyrust.ui.components.PosterCard
import io.github.patrick1916.jellyrust.ui.components.Refresh
import io.github.patrick1916.jellyrust.ui.components.SectionTitle
import io.github.patrick1916.jellyrust.ui.components.Shelf
import io.github.patrick1916.jellyrust.ui.components.backdropUrl
import io.github.patrick1916.jellyrust.ui.components.focusRing
import io.github.patrick1916.jellyrust.ui.components.logoUrl
import io.github.patrick1916.jellyrust.ui.components.posterUrl
import io.github.patrick1916.jellyrust.ui.components.rememberLoad
import io.github.patrick1916.jellyrust.ui.components.thumbUrl
import io.github.patrick1916.jellyrust.ui.components.userMessage
import io.github.patrick1916.jellyrust.ui.episodeCode
import io.github.patrick1916.jellyrust.ui.formatRating
import io.github.patrick1916.jellyrust.ui.formatRuntime
import io.github.patrick1916.jellyrust.ui.languageName
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

private data class DetailData(
    val item: Item,
    val seasons: List<Item>,
    val nextUp: Item?,
    val similar: List<Item>,
)

private suspend fun loadDetail(id: String): DetailData = coroutineScope {
    val api = Session.requireApi()
    val item = api.item(id)
    val similar = async { runCatching { api.similar(id, 16).items }.getOrDefault(emptyList()) }
    if (item.type == "Series") {
        val seasons = async { api.seasons(id).items }
        val next = async { runCatching { api.nextUp(1, id, resumable = true).items.firstOrNull()
                ?: api.episodes(id).items.firstOrNull { it.userData?.played != true } }.getOrNull() }
        DetailData(item, seasons.await(), next.await(), similar.await())
    } else {
        DetailData(item, emptyList(), null, similar.await())
    }
}

@Composable
fun DetailScreen(route: DetailRoute, nav: Navigator) {
    var reload by remember { mutableIntStateOf(0) }
    val state = rememberLoad(route.id, reload, Refresh.version) { loadDetail(route.id) }
    when (state) {
        Load.Loading -> LoadingBox()
        is Load.Failed -> ErrorBox(state.message) { reload++ }
        is Load.Ready -> DetailContent(state.value, route.seasonId, nav)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DetailContent(d: DetailData, initialSeason: String?, nav: Navigator) {
    val api = Session.api ?: return
    val item = d.item
    val scope = rememberCoroutineScope()
    var userData by remember(item.id) { mutableStateOf(item.userData ?: UserData()) }
    var message by remember { mutableStateOf<String?>(null) }
    val wide = LocalConfiguration.current.screenWidthDp >= 720
    var season by rememberSaveable(item.id) {
        mutableStateOf(
            initialSeason
                ?: d.nextUp?.seasonId
                ?: d.seasons.firstOrNull { (it.userData?.unplayedItemCount ?: 0) > 0 && (it.indexNumber ?: 0) > 0 }?.id
                ?: d.seasons.firstOrNull()?.id,
        )
    }

    val tv = isTv()
    val list = rememberLazyListState()
    val side = if (tv) 24.dp else 16.dp
    LazyColumn(Modifier.fillMaxSize(), state = list, contentPadding = PaddingValues(bottom = 32.dp)) {
        // ---- Kopf mit Hintergrundbild ----
        item {
            Box(Modifier.fillMaxWidth().height(if (tv) 210.dp else heroHeight((if (wide) 21f / 9f else 16f / 10f)))) {
                AsyncImage(api.backdropUrl(item), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0f to Color(0x88000000), 0.3f to Color.Transparent, 1f to JrColors.bg)))
                if (!tv) FilledTonalIconButton(
                    onClick = { nav.back() },
                    modifier = Modifier.windowInsetsPadding(WindowInsets.statusBars).padding(8.dp),
                    colors = IconButtonDefaults.filledTonalIconButtonColors(containerColor = Color(0x66000000)),
                ) { JrIcon(R.drawable.ic_arrow_back, "Zurück", tint = Color.White) }
            }
        }
        item {
            Row(Modifier.padding(horizontal = side).then(if (tv) Modifier.pullUp(110.dp) else Modifier.offset(y = (-48).dp)), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                if (item.type != "Episode") {
                    AsyncImage(
                        api.posterUrl(item), null,
                        Modifier.width(if (tv) 120.dp else if (wide) 160.dp else 110.dp).aspectRatio(2f / 3f).clip(RoundedCornerShape(10.dp)).background(JrColors.surface2),
                        contentScale = ContentScale.Crop,
                    )
                }
                Column(Modifier.weight(1f).padding(top = 52.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (item.type == "Episode" && item.seriesName != null) {
                        Text(
                            item.seriesName,
                            color = JrColors.accentHover,
                            style = MaterialTheme.typography.titleSmall,
                            modifier = Modifier.clickable { item.seriesId?.let { nav.openDetail(it) } },
                        )
                    }
                    val logo = if (item.type != "Episode") api.logoUrl(item) else null
                    if (logo != null && wide) {
                        AsyncImage(logo, item.name, Modifier.height(70.dp).widthIn(max = 320.dp), contentScale = ContentScale.Fit, alignment = Alignment.CenterStart)
                    } else {
                        Text(item.name, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                    }
                    MetaLine(item)
                }
            }
        }
        // ---- Knöpfe ----
        item {
            Column(Modifier.padding(horizontal = side).then(if (tv) Modifier.padding(top = 20.dp, bottom = 20.dp) else Modifier.offset(y = (-36).dp)), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                FlowRow(
                    // Auf den Knöpfen oben soll man auch sehen, zu welchem Titel sie gehören.
                    Modifier.onFocusChanged { if (tv && it.hasFocus) scope.launch { list.animateScrollToItem(0) } },
                    horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    val playTarget: Item? = if (item.type == "Series") d.nextUp else item
                    if (playTarget != null) {
                        val resumeTicks = playTarget.userData?.playbackPositionTicks ?: 0
                        val resumable = resumeTicks > 0 && !(playTarget.userData?.played ?: false)
                        JrButton(onClick = { nav.play(playTarget) }, modifier = Modifier.pageFocus("play", initial = true)) {
                            JrIcon(R.drawable.ic_play, null, size = 20.dp)
                            val label = when {
                                item.type == "Series" -> "${episodeCode(playTarget) ?: ""} ${if (resumable) "fortsetzen" else "abspielen"}".trim()
                                resumable -> "Fortsetzen"
                                else -> "Abspielen"
                            }
                            Text(label, Modifier.padding(start = 6.dp))
                        }
                        if (resumable) {
                            JrSecondaryButton(
                                onClick = { nav.play(playTarget, fromStart = true) },
                            ) {
                                JrIcon(R.drawable.ic_restart, null, size = 20.dp)
                                Text("Von vorne", Modifier.padding(start = 6.dp))
                            }
                        }
                    }
                    ToggleButton(
                        active = userData.played,
                        icon = R.drawable.ic_check,
                        label = if (userData.played) "Gesehen" else "Als gesehen markieren",
                    ) {
                        scope.launch {
                            try {
                                userData = api.setPlayed(item.id, !userData.played)
                                Refresh.bump()
                            } catch (e: Exception) {
                                message = e.userMessage()
                            }
                        }
                    }
                    ToggleButton(
                        active = userData.isFavorite,
                        icon = if (userData.isFavorite) R.drawable.ic_favorite else R.drawable.ic_favorite_border,
                        label = "Favorit",
                    ) {
                        scope.launch {
                            try {
                                userData = api.setFavorite(item.id, !userData.isFavorite)
                            } catch (e: Exception) {
                                message = e.userMessage()
                            }
                        }
                    }
                }
                message?.let { Text(it, color = JrColors.error) }
                item.userData?.playedPercentage?.takeIf { it > 0 && !userData.played && item.type != "Series" }?.let { pct ->
                    LinearProgressIndicator(
                        progress = { (pct / 100).toFloat() },
                        modifier = Modifier.fillMaxWidth().height(4.dp).clip(RoundedCornerShape(2.dp)),
                        color = JrColors.accent, trackColor = JrColors.surface2, drawStopIndicator = {}, gapSize = 0.dp,
                    )
                }
                item.taglines.firstOrNull()?.let { Text(it, fontWeight = FontWeight.SemiBold, style = MaterialTheme.typography.titleSmall) }
                item.overview?.let { Overview(it) }
                if (item.genres.isNotEmpty()) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        item.genres.forEach { g ->
                            JrChip(g, onClick = { nav.openLibrary(LibraryRoute(title = g, genre = g)) }, modifier = Modifier.pageFocus("genre/$g"))
                        }
                    }
                }
                item.mediaSources.firstOrNull()?.let { TechInfo(it) }
            }
        }
        // ---- Staffeln und Folgen ----
        if (item.type == "Series" && d.seasons.isNotEmpty()) {
            item {
                // Der Cursor kommt immer auf der gerade gezeigten Staffel an.
                val chosen = remember { FocusRequester() }
                LazyRow(
                    modifier = if (tv) Modifier.focusProperties { onEnter = { chosen.requestFocus() } }.focusGroup() else Modifier,
                    contentPadding = PaddingValues(horizontal = side, vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(d.seasons, key = { it.id }) { s ->
                        val selected = s.id == season
                        JrChip(
                            s.name, onClick = { season = s.id }, selected = selected,
                            modifier = Modifier.pageFocus("season/${s.id}", initial = s.id == d.seasons.first().id)
                                .then(if (selected) Modifier.focusRequester(chosen) else Modifier),
                        )
                    }
                }
            }
            season?.let { sid ->
                item(key = "episodes-$sid") { EpisodeList(item.id, sid, nav) }
            }
        }
        // ---- Besetzung ----
        val cast = item.people.filter { it.type in setOf("Actor", "GuestStar", "Director", "Writer") }.take(30)
        if (cast.isNotEmpty()) {
            item {
                Shelf("Besetzung und Team", cast, { it.id + (it.role ?: "") + it.type }) { p, m ->
                    PersonCard(p, onClick = { nav.openLibrary(LibraryRoute(title = p.name, personId = p.id)) }, modifier = m)
                }
            }
        }
        if (d.similar.isNotEmpty()) {
            item { Shelf("Ähnliche Titel", d.similar, { it.id }) { it, m -> PosterCard(it, onClick = { nav.open(it) }, modifier = m) } }
        }
    }
}

@Composable
private fun ToggleButton(active: Boolean, icon: Int, label: String, onClick: () -> Unit) {
    JrButton(
        onClick = onClick,
        containerColor = if (active) JrColors.accentSoft else JrColors.surface2,
        contentColor = if (active) JrColors.accentHover else JrColors.text,
    ) {
        JrIcon(icon, null, size = 20.dp)
        Text(label, Modifier.padding(start = 6.dp))
    }
}

@Composable
private fun MetaLine(item: Item) {
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
        val parts = buildList {
            if (item.type == "Episode") episodeCode(item)?.let { add(it) }
            cardSubtitle(item)?.takeIf { item.type != "Episode" }?.let { add(it) }
            formatRuntime(item.runTimeTicks)?.let { add(it) }
            item.officialRating?.let { add(it) }
        }
        Text(parts.joinToString("  ·  "), color = JrColors.muted, style = MaterialTheme.typography.bodyMedium)
        item.communityRating?.let { r ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                JrIcon(R.drawable.ic_star, null, size = 16.dp, tint = JrColors.imdb)
                Text(formatRating(r) ?: "", color = JrColors.muted, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(start = 2.dp))
            }
        }
    }
}

@Composable
private fun Overview(text: String) {
    var expanded by remember { mutableStateOf(false) }
    // Nur anwählbar, wenn es etwas aufzuklappen gibt.
    var cut by remember(text) { mutableStateOf(false) }
    Text(
        text,
        maxLines = if (expanded) Int.MAX_VALUE else 4,
        overflow = TextOverflow.Ellipsis,
        style = MaterialTheme.typography.bodyMedium,
        color = JrColors.text,
        onTextLayout = { if (!expanded) cut = it.hasVisualOverflow },
        modifier = if (cut) {
            Modifier.bleed(10.dp).pageFocus("overview").focusRing(RoundedCornerShape(8.dp)).clip(RoundedCornerShape(8.dp))
                .clickable { expanded = !expanded }.padding(horizontal = 10.dp, vertical = 6.dp)
        } else Modifier,
    )
}

/** Kurzinfo zur Datei: Auflösung, Video- und Tonformat. */
@Composable
private fun TechInfo(src: MediaSource) {
    val video = src.mediaStreams.firstOrNull { it.type == "Video" }
    val audio = src.mediaStreams.filter { it.type == "Audio" }
    val subs = src.mediaStreams.filter { it.type == "Subtitle" }
    val parts = buildList {
        video?.let { v ->
            val res = v.height?.let { h ->
                when {
                    h >= 2000 || (v.width ?: 0) >= 3800 -> "4K"
                    h >= 1000 || (v.width ?: 0) >= 1900 -> "1080p"
                    h >= 700 -> "720p"
                    else -> "${h}p"
                }
            }
            add(listOfNotNull(res, v.codec?.uppercase(), v.videoRangeType?.takeIf { it != "SDR" }).joinToString(" "))
        }
        audio.firstOrNull()?.let { a -> add(listOfNotNull(a.codec?.uppercase(), a.channels?.let { ch -> if (ch == 6) "5.1" else if (ch == 8) "7.1" else "${ch}ch" }).joinToString(" ")) }
        if (audio.size > 1) add("${audio.size} Tonspuren")
        val subLangs = subs.mapNotNull { languageName(it.language) }.distinct()
        if (subLangs.isNotEmpty()) add("UT: " + subLangs.take(4).joinToString(", ") + if (subLangs.size > 4) " …" else "")
    }.filter { it.isNotBlank() }
    if (parts.isNotEmpty()) Text(parts.joinToString("  ·  "), color = JrColors.faint, style = MaterialTheme.typography.bodySmall)
}

@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
private fun EpisodeList(seriesId: String, seasonId: String, nav: Navigator) {
    val api = Session.api ?: return
    val state = rememberLoad(seasonId, Refresh.version) { api.episodes(seriesId, seasonId).items }
    Column(Modifier.padding(top = 8.dp)) {
        when (state) {
            Load.Loading -> Box(Modifier.fillMaxWidth().height(120.dp)) { LoadingBox() }
            is Load.Failed -> Text(state.message, color = JrColors.error, modifier = Modifier.padding(16.dp))
            is Load.Ready -> state.value.forEach { ep ->
                Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Row(
                    Modifier.weight(1f).pageFocus("episode/${ep.id}").focusRing(RoundedCornerShape(10.dp)).clip(RoundedCornerShape(10.dp))
                        .combinedClickable(onClick = { nav.play(ep) }, onLongClick = { nav.openDetail(ep.id) })
                        .padding(horizontal = 8.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Box(Modifier.width(150.dp).aspectRatio(16f / 9f).clip(RoundedCornerShape(8.dp)).background(JrColors.surface2)) {
                        AsyncImage(api.thumbUrl(ep, 320), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                        if (ep.userData?.played == true) {
                            Box(Modifier.align(Alignment.TopEnd).padding(4.dp).size(20.dp).clip(RoundedCornerShape(10.dp)).background(JrColors.accent), contentAlignment = Alignment.Center) {
                                JrIcon(R.drawable.ic_check, "Gesehen", size = 14.dp, tint = Color.White)
                            }
                        }
                        val pct = ep.userData?.playedPercentage ?: 0.0
                        if (pct > 0 && ep.userData?.played != true) {
                            LinearProgressIndicator(
                                progress = { (pct / 100).toFloat() },
                                modifier = Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(3.dp),
                                color = JrColors.accent, trackColor = Color(0x66000000), drawStopIndicator = {}, gapSize = 0.dp,
                            )
                        }
                    }
                    Column(Modifier.weight(1f)) {
                        Text(
                            listOfNotNull(ep.indexNumber?.let { "$it." }, ep.name).joinToString(" "),
                            style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.Medium, maxLines = 2, overflow = TextOverflow.Ellipsis,
                        )
                        formatRuntime(ep.runTimeTicks)?.let { Text(it, color = JrColors.muted, fontSize = 12.sp) }
                        ep.overview?.let { Text(it, color = JrColors.muted, style = MaterialTheme.typography.bodySmall, maxLines = 2, overflow = TextOverflow.Ellipsis) }
                    }
                }
                JrIconButton(
                    onClick = { nav.openDetail(ep.id) }, contentColor = JrColors.muted,
                    modifier = Modifier.pageFocus("episode-details/${ep.id}"),
                ) { JrIcon(R.drawable.ic_chevron_right, "Details zur Folge") }
                }
            }
        }
    }
}
