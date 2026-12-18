package io.github.patrick1916.jellyrust.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.indication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.material3.ripple
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.draw.scale
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import io.github.patrick1916.jellyrust.R
import io.github.patrick1916.jellyrust.api.Item
import io.github.patrick1916.jellyrust.api.Person
import io.github.patrick1916.jellyrust.data.Session
import io.github.patrick1916.jellyrust.ui.JrColors
import io.github.patrick1916.jellyrust.ui.cardSubtitle
import io.github.patrick1916.jellyrust.ui.episodeCode

private val cardShape = RoundedCornerShape(10.dp)

/** Abgerundetes Bild; mit Fokus (Fernbedienung) weißer Rahmen und leicht größer. */
private fun Modifier.cardFrame(focused: Boolean): Modifier =
    this.then(if (focused) Modifier.scale(1.04f).border(3.dp, Color.White, cardShape) else Modifier).clip(cardShape)

/** Platzhalter, solange kein Bild da ist: Anfangsbuchstabe auf dunkler Fläche. */
@Composable
private fun Placeholder(title: String) {
    Box(Modifier.fillMaxSize().background(JrColors.surface2), contentAlignment = Alignment.Center) {
        Text(
            title.take(1).uppercase(),
            color = JrColors.faint,
            fontSize = 32.sp,
            fontWeight = FontWeight.Bold,
        )
    }
}

/** Gesehen-Haken oder Zahl ungesehener Folgen oben rechts. */
@Composable
private fun WatchBadge(item: Item, modifier: Modifier = Modifier) {
    val ud = item.userData ?: return
    val unplayed = ud.unplayedItemCount ?: 0
    when {
        ud.played -> Box(
            modifier.padding(6.dp).size(22.dp).clip(CircleShape).background(JrColors.accent),
            contentAlignment = Alignment.Center,
        ) { JrIcon(R.drawable.ic_check, "Gesehen", size = 16.dp, tint = Color.White) }
        item.type == "Series" || item.type == "Season" -> if (unplayed > 0) Box(
            modifier.padding(6.dp).clip(RoundedCornerShape(11.dp)).background(JrColors.accent)
                .padding(horizontal = 7.dp, vertical = 2.dp),
        ) { Text("$unplayed", color = Color.White, fontSize = 12.sp, fontWeight = FontWeight.Bold) }
    }
}

@Composable
private fun ProgressBar(item: Item, modifier: Modifier = Modifier) {
    val pct = item.userData?.playedPercentage ?: return
    if (pct <= 0 || item.userData.played) return
    LinearProgressIndicator(
        progress = { (pct / 100).toFloat() },
        modifier = modifier.fillMaxWidth().height(4.dp),
        color = JrColors.accent,
        trackColor = Color(0x66000000),
        drawStopIndicator = {},
        gapSize = 0.dp,
    )
}

/** Poster im Hochformat (2:3) mit Titel darunter. */
@Composable
fun PosterCard(
    item: Item,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    width: Dp? = 130.dp,
    onLongClick: (() -> Unit)? = null,
) {
    val api = Session.api ?: return
    val w = if (width != null) Modifier.width(width) else Modifier.fillMaxWidth()
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    Column(
        modifier.then(w).combinedClickable(interactionSource = interaction, indication = null, onClick = onClick, onLongClick = onLongClick),
    ) {
        Box(
            Modifier.fillMaxWidth().aspectRatio(2f / 3f).cardFrame(focused).indication(interaction, ripple()),
        ) {
            Placeholder(item.name)
            val url = api.posterUrl(item)
            if (url != null) {
                AsyncImage(url, item.name, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            }
            WatchBadge(item, Modifier.align(Alignment.TopEnd))
            ProgressBar(item, Modifier.align(Alignment.BottomCenter))
        }
        Text(
            if (item.type == "Episode") item.seriesName ?: item.name else item.name,
            modifier = Modifier.padding(top = 6.dp),
            style = MaterialTheme.typography.bodyMedium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        val sub = if (item.type == "Episode") episodeCode(item) else cardSubtitle(item)
        if (sub != null) {
            Text(sub, color = JrColors.muted, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** Querformat-Karte (16:9), z. B. für „Weiterschauen“ und Folgen. */
@Composable
fun ThumbCard(
    item: Item,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    width: Dp? = 240.dp,
    onLongClick: (() -> Unit)? = null,
) {
    val api = Session.api ?: return
    val w = if (width != null) Modifier.width(width) else Modifier.fillMaxWidth()
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    Column(
        modifier.then(w).combinedClickable(interactionSource = interaction, indication = null, onClick = onClick, onLongClick = onLongClick),
    ) {
        Box(
            Modifier.fillMaxWidth().aspectRatio(16f / 9f).cardFrame(focused).indication(interaction, ripple()),
        ) {
            Placeholder(item.seriesName ?: item.name)
            val url = api.thumbUrl(item)
            if (url != null) AsyncImage(url, item.name, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            WatchBadge(item, Modifier.align(Alignment.TopEnd))
            ProgressBar(item, Modifier.align(Alignment.BottomCenter))
        }
        Text(
            if (item.type == "Episode") item.seriesName ?: item.name else item.name,
            modifier = Modifier.padding(top = 6.dp),
            style = MaterialTheme.typography.bodyMedium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        val sub = if (item.type == "Episode") listOfNotNull(episodeCode(item), item.name).joinToString(" · ") else cardSubtitle(item)
        if (!sub.isNullOrEmpty()) {
            Text(sub, color = JrColors.muted, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
fun PersonCard(person: Person, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val api = Session.api ?: return
    Column(modifier.width(100.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Box(
            Modifier.size(90.dp).focusRing(CircleShape).clip(CircleShape).clickable(onClick = onClick),
        ) {
            Placeholder(person.name)
            person.primaryImageTag?.let {
                AsyncImage(api.imageUrl(person.id, "Primary", it, width = 200), person.name, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            }
        }
        Text(person.name, Modifier.padding(top = 6.dp), style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        person.role?.takeIf { it.isNotBlank() }?.let {
            Text(it, color = JrColors.muted, style = MaterialTheme.typography.labelSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
fun SectionTitle(title: String, modifier: Modifier = Modifier) {
    Text(
        title,
        modifier = modifier.padding(start = 16.dp, end = 16.dp, top = 20.dp, bottom = 10.dp),
        style = MaterialTheme.typography.titleMedium,
        fontWeight = FontWeight.SemiBold,
    )
}

/** Überschrift und waagerecht scrollende Reihe. */
@Composable
fun <T> Shelf(
    title: String,
    items: List<T>,
    key: (T) -> Any,
    content: @Composable (T) -> Unit,
) {
    if (items.isEmpty()) return
    Column {
        SectionTitle(title)
        LazyRow(
            contentPadding = PaddingValues(horizontal = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            items(items, key = key) { content(it) }
        }
    }
}
