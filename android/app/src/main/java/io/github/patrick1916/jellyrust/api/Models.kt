package io.github.patrick1916.jellyrust.api

import kotlinx.serialization.Serializable

// Datenmodelle der Jellyfin-12-API. Jellyfin schreibt Felder in PascalCase;
// die Umwandlung übernimmt die Namensstrategie in [JellyfinJson].

@Serializable
data class UserData(
    val playbackPositionTicks: Long = 0,
    val playedPercentage: Double? = null,
    val played: Boolean = false,
    val isFavorite: Boolean = false,
    val unplayedItemCount: Int? = null,
)

@Serializable
data class MediaStream(
    val index: Int = 0,
    val type: String = "",
    val codec: String? = null,
    val language: String? = null,
    val displayTitle: String? = null,
    val title: String? = null,
    val isDefault: Boolean = false,
    val isForced: Boolean = false,
    val isExternal: Boolean = false,
    val isTextSubtitleStream: Boolean = false,
    val deliveryMethod: String? = null,
    val deliveryUrl: String? = null,
    val channels: Int? = null,
    val width: Int? = null,
    val height: Int? = null,
    val videoRangeType: String? = null,
)

@Serializable
data class MediaSource(
    val id: String = "",
    val name: String? = null,
    val container: String? = null,
    val eTag: String? = null,
    val supportsDirectPlay: Boolean = false,
    val supportsDirectStream: Boolean = false,
    val supportsTranscoding: Boolean = false,
    val transcodingUrl: String? = null,
    val mediaStreams: List<MediaStream> = emptyList(),
    val defaultAudioStreamIndex: Int? = null,
    val defaultSubtitleStreamIndex: Int? = null,
    val runTimeTicks: Long? = null,
)

@Serializable
data class TrickplayInfo(
    val width: Int = 0,
    val height: Int = 0,
    val tileWidth: Int = 1,
    val tileHeight: Int = 1,
    val thumbnailCount: Int = 0,
    val interval: Int = 10_000,
)

@Serializable
data class Person(
    val id: String = "",
    val name: String = "",
    val role: String? = null,
    val type: String? = null,
    val primaryImageTag: String? = null,
)

@Serializable
data class Chapter(
    val startPositionTicks: Long = 0,
    val name: String? = null,
)

@Serializable
data class Item(
    val id: String = "",
    val name: String = "",
    val type: String = "",
    val collectionType: String? = null,
    val overview: String? = null,
    val productionYear: Int? = null,
    val premiereDate: String? = null,
    val officialRating: String? = null,
    val communityRating: Double? = null,
    val criticRating: Double? = null,
    val runTimeTicks: Long? = null,
    val genres: List<String> = emptyList(),
    val taglines: List<String> = emptyList(),
    val seriesId: String? = null,
    val seriesName: String? = null,
    val seasonId: String? = null,
    val seasonName: String? = null,
    val parentIndexNumber: Int? = null,
    val indexNumber: Int? = null,
    val imageTags: Map<String, String> = emptyMap(),
    val backdropImageTags: List<String> = emptyList(),
    val parentBackdropItemId: String? = null,
    val parentBackdropImageTags: List<String> = emptyList(),
    val parentThumbItemId: String? = null,
    val parentThumbImageTag: String? = null,
    val parentLogoItemId: String? = null,
    val parentLogoImageTag: String? = null,
    val seriesPrimaryImageTag: String? = null,
    val primaryImageAspectRatio: Double? = null,
    val userData: UserData? = null,
    val childCount: Int? = null,
    val people: List<Person> = emptyList(),
    val mediaSources: List<MediaSource> = emptyList(),
    val trickplay: Map<String, Map<String, TrickplayInfo>> = emptyMap(),
    val chapters: List<Chapter> = emptyList(),
    val status: String? = null,
    val endDate: String? = null,
    val primaryImageTag: String? = null,
)

@Serializable
data class ItemsResult(
    val items: List<Item> = emptyList(),
    val totalRecordCount: Int = 0,
)

@Serializable
data class PlaybackInfo(
    val mediaSources: List<MediaSource> = emptyList(),
    val playSessionId: String? = null,
    val errorCode: String? = null,
)

@Serializable
data class MediaSegment(
    val type: String = "",
    val startTicks: Long = 0,
    val endTicks: Long = 0,
)

@Serializable
data class MediaSegments(val items: List<MediaSegment> = emptyList())

@Serializable
data class User(
    val id: String = "",
    val name: String = "",
    val primaryImageTag: String? = null,
)

@Serializable
data class AuthResult(
    val accessToken: String = "",
    val user: User = User(),
)

@Serializable
data class PublicSystemInfo(
    val serverName: String = "",
    val version: String = "",
    val id: String = "",
)

@Serializable
data class QuickConnectState(
    val authenticated: Boolean = false,
    val secret: String = "",
    val code: String = "",
)

/** 1 Sekunde = 10 000 000 Ticks. */
const val TICKS_PER_SECOND = 10_000_000L

fun Long.ticksToSeconds(): Double = this / TICKS_PER_SECOND.toDouble()
fun Double.secondsToTicks(): Long = (this * TICKS_PER_SECOND).toLong()
