package io.github.patrick1916.jellyrust.ui.components

import io.github.patrick1916.jellyrust.api.Item
import io.github.patrick1916.jellyrust.api.Jellyfin

/** Hochformat-Bild (Poster). Folgen zeigen das Poster der Serie. */
fun Jellyfin.posterUrl(item: Item, width: Int = 300): String? {
    if (item.type == "Episode" && item.seriesId != null && item.seriesPrimaryImageTag != null) {
        return imageUrl(item.seriesId, "Primary", item.seriesPrimaryImageTag, width = width)
    }
    val tag = item.imageTags["Primary"] ?: item.primaryImageTag ?: return null
    return imageUrl(item.id, "Primary", tag, width = width)
}

/** Querformat-Bild (16:9): Thumb, Folgenbild oder Hintergrund. */
fun Jellyfin.thumbUrl(item: Item, width: Int = 480): String? {
    item.imageTags["Thumb"]?.let { return imageUrl(item.id, "Thumb", it, width = width) }
    if (item.type == "Episode") {
        item.imageTags["Primary"]?.let { return imageUrl(item.id, "Primary", it, width = width) }
    }
    if (item.parentThumbItemId != null && item.parentThumbImageTag != null) {
        return imageUrl(item.parentThumbItemId, "Thumb", item.parentThumbImageTag, width = width)
    }
    item.backdropImageTags.firstOrNull()?.let { return imageUrl(item.id, "Backdrop", it, width = width) }
    if (item.parentBackdropItemId != null && item.parentBackdropImageTags.isNotEmpty()) {
        return imageUrl(item.parentBackdropItemId, "Backdrop", item.parentBackdropImageTags.first(), width = width)
    }
    item.imageTags["Primary"]?.let { return imageUrl(item.id, "Primary", it, width = width) }
    return null
}

fun Jellyfin.backdropUrl(item: Item, width: Int = 1280): String? {
    item.backdropImageTags.firstOrNull()?.let { return imageUrl(item.id, "Backdrop", it, width = width) }
    if (item.parentBackdropItemId != null && item.parentBackdropImageTags.isNotEmpty()) {
        return imageUrl(item.parentBackdropItemId, "Backdrop", item.parentBackdropImageTags.first(), width = width)
    }
    return thumbUrl(item, width)
}

fun Jellyfin.logoUrl(item: Item, width: Int = 600): String? {
    item.imageTags["Logo"]?.let { return imageUrl(item.id, "Logo", it, width = width) }
    if (item.parentLogoItemId != null && item.parentLogoImageTag != null) {
        return imageUrl(item.parentLogoItemId, "Logo", item.parentLogoImageTag, width = width)
    }
    return null
}
