package io.github.patrick1916.jellyrust.ui

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/** Farben wie in der Desktop-App (app/ui/theme.slint). */
object JrColors {
    val bg = Color(0xFF0B0C10)
    val sidebar = Color(0xFF101117)
    val surface = Color(0xFF171920)
    val surface2 = Color(0xFF1F222B)
    val border = Color(0x12FFFFFF)
    val accent = Color(0xFF8F72FF)
    val accentHover = Color(0xFFA28BFF)
    val accentSoft = Color(0x2E8F72FF)
    val text = Color(0xFFF2F2F5)
    val muted = Color(0xFFA3A6B4)
    val faint = Color(0xFF6C6F7D)
    val error = Color(0xFFFF6B6B)
    val success = Color(0xFF3DDC97)
    val imdb = Color(0xFFF5C518)
}

private val scheme = darkColorScheme(
    primary = JrColors.accent,
    onPrimary = Color.White,
    primaryContainer = JrColors.accentSoft,
    onPrimaryContainer = JrColors.text,
    secondary = JrColors.accentHover,
    onSecondary = Color.White,
    secondaryContainer = JrColors.surface2,
    onSecondaryContainer = JrColors.text,
    background = JrColors.bg,
    onBackground = JrColors.text,
    surface = JrColors.bg,
    onSurface = JrColors.text,
    surfaceVariant = JrColors.surface,
    onSurfaceVariant = JrColors.muted,
    surfaceContainer = JrColors.sidebar,
    surfaceContainerLow = JrColors.sidebar,
    surfaceContainerHigh = JrColors.surface,
    surfaceContainerHighest = JrColors.surface2,
    outline = JrColors.faint,
    outlineVariant = JrColors.border,
    error = JrColors.error,
)

@Composable
fun JellyRustTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = scheme,
        shapes = Shapes(
            small = RoundedCornerShape(6.dp),
            medium = RoundedCornerShape(10.dp),
            large = RoundedCornerShape(14.dp),
        ),
    ) {
        // Grundfarbe für Text und Symbole auch außerhalb von Surface/Scaffold.
        androidx.compose.runtime.CompositionLocalProvider(
            androidx.compose.material3.LocalContentColor provides JrColors.text,
            content = content,
        )
    }
}
