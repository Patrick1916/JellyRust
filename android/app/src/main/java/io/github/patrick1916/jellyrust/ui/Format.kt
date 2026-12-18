package io.github.patrick1916.jellyrust.ui

import io.github.patrick1916.jellyrust.api.Item
import io.github.patrick1916.jellyrust.api.TICKS_PER_SECOND
import java.util.Locale

/** 5400 s -> "1 Std. 30 Min." */
fun formatRuntime(ticks: Long?): String? {
    if (ticks == null || ticks <= 0) return null
    val min = (ticks / TICKS_PER_SECOND / 60).toInt()
    if (min < 1) return "< 1 Min."
    if (min < 60) return "$min Min."
    val h = min / 60
    val m = min % 60
    return if (m == 0) "$h Std." else "$h Std. $m Min."
}

/** Sekunden -> "1:02:03" bzw. "2:03". */
fun formatClock(seconds: Double): String {
    val s = seconds.coerceAtLeast(0.0).toLong()
    val h = s / 3600
    val m = (s % 3600) / 60
    val sec = s % 60
    return if (h > 0) String.format(Locale.ROOT, "%d:%02d:%02d", h, m, sec)
    else String.format(Locale.ROOT, "%d:%02d", m, sec)
}

/** "S1:E3" für Folgen. */
fun episodeCode(item: Item): String? {
    val s = item.parentIndexNumber
    val e = item.indexNumber ?: return null
    return if (s != null) "S$s:F$e" else "F$e"
}

fun formatRating(r: Double?): String? = r?.let { String.format(Locale.GERMANY, "%.1f", it) }

/** Untertitel unter einer Karte: Jahr, bei Folgen Serienname und Nummer. */
fun cardSubtitle(item: Item): String? = when (item.type) {
    "Episode" -> listOfNotNull(episodeCode(item), item.seriesName).joinToString(" · ").ifEmpty { null }
    "Series" -> item.productionYear?.let { y ->
        val end = item.endDate?.take(4)
        when {
            item.status == "Continuing" -> "$y – heute"
            end != null && end != y.toString() -> "$y – $end"
            else -> y.toString()
        }
    }
    "Season" -> item.seriesName
    else -> item.productionYear?.toString()
}

/** Anzeigename für Sprachcodes in Spurlisten. */
private val iso3: Map<String, String> by lazy {
    val m = HashMap<String, String>()
    for (l in Locale.getISOLanguages()) {
        runCatching { m[Locale.forLanguageTag(l).isO3Language] = l }
    }
    // Bibliographische Varianten (ISO 639-2/B), die in Videodateien häufig sind.
    mapOf("ger" to "de", "fre" to "fr", "dut" to "nl", "chi" to "zh", "cze" to "cs", "gre" to "el", "per" to "fa", "rum" to "ro", "slo" to "sk", "alb" to "sq", "arm" to "hy", "baq" to "eu", "bur" to "my", "geo" to "ka", "ice" to "is", "mac" to "mk", "mao" to "mi", "may" to "ms", "tib" to "bo", "wel" to "cy")
        .forEach { (k, v) -> m[k] = v }
    m
}

fun languageName(code: String?): String? {
    if (code.isNullOrBlank() || code == "und" || code == "mis" || code == "zxx") return null
    val c = code.lowercase().let { if (it.length == 3) iso3[it] ?: it else it }
    val l = Locale.forLanguageTag(c)
    val name = l.getDisplayLanguage(Locale.GERMAN)
    return if (name.isBlank() || name == code) code else name
}
