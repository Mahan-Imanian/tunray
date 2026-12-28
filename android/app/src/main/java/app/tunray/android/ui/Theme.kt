// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import app.tunray.android.I18n
import app.tunray.android.Lang
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Theme

/** The four steps of surface: the ground, sheets over it, cards, and buttons on cards. */
private val dark = darkColorScheme(
    primary = Color(0xFF5AD8C6), onPrimary = Color(0xFF00201C),
    primaryContainer = Color(0xFF103F3A), onPrimaryContainer = Color(0xFFB5F2E7),
    secondaryContainer = Color(0xFF103F3A), onSecondaryContainer = Color(0xFFB5F2E7),
    tertiary = Color(0xFFA9C5F5), onTertiary = Color(0xFF0B2244),
    background = Color(0xFF0B1112), onBackground = Color(0xFFEEF4F3),
    surface = Color(0xFF0B1112), onSurface = Color(0xFFEEF4F3), onSurfaceVariant = Color(0xFFA3B3B1),
    surfaceContainerLowest = Color(0xFF070B0C), surfaceContainerLow = Color(0xFF101819), surfaceContainer = Color(0xFF151E1F),
    surfaceContainerHigh = Color(0xFF1E292A), surfaceContainerHighest = Color(0xFF2A3738),
    outline = Color(0xFF82989A), outlineVariant = Color(0xFF2A3738),
    error = Color(0xFFFFB0A4), onError = Color(0xFF5A0F08), errorContainer = Color(0xFF3A1D1A), onErrorContainer = Color(0xFFFFB0A4),
    inverseSurface = Color(0xFFEEF4F3), inverseOnSurface = Color(0xFF0B1112), inversePrimary = Color(0xFF006B5E),
)
private val light = lightColorScheme(
    primary = Color(0xFF006B5E), onPrimary = Color.White,
    primaryContainer = Color(0xFFB9ECE2), onPrimaryContainer = Color(0xFF00382F),
    secondaryContainer = Color(0xFFB9ECE2), onSecondaryContainer = Color(0xFF00382F),
    tertiary = Color(0xFF3E5F9A), onTertiary = Color.White,
    background = Color(0xFFF5FAF8), onBackground = Color(0xFF0D1A18),
    surface = Color(0xFFF5FAF8), onSurface = Color(0xFF0D1A18), onSurfaceVariant = Color(0xFF4C5F5C),
    surfaceContainerLowest = Color.White, surfaceContainerLow = Color(0xFFF5FAF8), surfaceContainer = Color(0xFFE8F1EF),
    surfaceContainerHigh = Color(0xFFDDE9E6), surfaceContainerHighest = Color(0xFFCFDEDB),
    outline = Color(0xFF6A7D7A), outlineVariant = Color(0xFFCFDEDB),
    error = Color(0xFF9E2A1F), onError = Color.White, errorContainer = Color(0xFFFBDDD8), onErrorContainer = Color(0xFF9E2A1F),
    inverseSurface = Color(0xFF0D1A18), inverseOnSurface = Color(0xFFF5FAF8), inversePrimary = Color(0xFF5AD8C6),
)

/** Colours outside Material's roles: a slow or doubtful result, and the map on Home. */
@Immutable
data class Ink(val dark: Boolean, val slow: Color, val live: MapInk, val rest: MapInk, val failed: Color, val pinEdge: Color, val flagEdge: Color, val shade: Color)

/**
 * The map while connected is teal. In every other state it's grey, so a glance at Home answers the main question.
 * [shallow] is the water at a coast and [side] the edge of the raised country, whose top runs from [top] to [here].
 */
@Immutable
data class MapInk(val sea: Color, val shallow: Color, val coast: Color, val land: Color, val border: Color, val name: Color, val top: Color, val here: Color, val side: Color)

private val darkInk = Ink(
    true, Color(0xFFF0BF6B),
    MapInk(Color(0xFF071719), Color(0xFF123236), Color(0xFF3B6E70), Color(0xFF1B3D3F), Color(0xFF2F5A5C), Color(0xFF84ADAC), Color(0xFF7BE8D8), Color(0xFF38B8A7), Color(0xFF1A7468)),
    MapInk(Color(0xFF101617), Color(0xFF1F292A), Color(0xFF4A595A), Color(0xFF283334), Color(0xFF3C4A4B), Color(0xFF93A3A3), Color(0xFF8A9E9C), Color(0xFF647876), Color(0xFF3C4A49)),
    Color(0xFF94473D), Color.Transparent, Color(0x2EFFFFFF), Color(0xB3040A0B),
)
private val lightInk = Ink(
    false, Color(0xFF7D5200),
    MapInk(Color(0xFFAFD5CF), Color(0xFFD3EAE6), Color(0xFF8CBDB5), Color(0xFFF6FBF9), Color(0xFFC3DAD6), Color(0xFF55726E), Color(0xFF14998A), Color(0xFF067064), Color(0xFF034A42)),
    MapInk(Color(0xFFC6D2D0), Color(0xFFDFE7E5), Color(0xFFA5B5B2), Color(0xFFF7F9F8), Color(0xFFCDD7D5), Color(0xFF5E6E6C), Color(0xFFA3B8B4), Color(0xFF809893), Color(0xFF596E6A)),
    Color(0xFFC4665A), Color(0xFF8FB5AE), Color(0x1F000000), Color(0x3D5C8780),
)
val LocalInk = staticCompositionLocalOf { darkInk }

/** TunRay's own Reduce motion switch. Android's animation settings are left alone on purpose. */
object Motion : MotionDurationScale {
    override val scaleFactor get() = if (Prefs.reduceMotion.value) 0f else 1f
}

/** Android 7 can't set a variable font's weight, so it gets one weight and makes the bold ones itself. */
private fun variable(font: Int) = if (Build.VERSION.SDK_INT < 26) FontFamily(Font(font, FontWeight.Normal)) else FontFamily(
    listOf(400, 500, 600, 700, 750, 800).map { Font(font, FontWeight(it), variationSettings = FontVariation.Settings(FontVariation.weight(it))) },
)
private val manrope by lazy { variable(R.font.manrope) }
private val vazirmatn by lazy { variable(R.font.vazirmatn) }

/** Titles and labels get lines of even length. Running text fills its lines, and tidy() keeps its last words together. */
private val balanced = LineBreak(LineBreak.Strategy.Balanced, LineBreak.Strictness.Strict, LineBreak.WordBreak.Default)
private val filled = LineBreak(LineBreak.Strategy.HighQuality, LineBreak.Strictness.Strict, LineBreak.WordBreak.Default)

private fun type(lang: Lang): Typography {
    val face = when (lang) {
        Lang.Fa -> vazirmatn
        Lang.Zh -> FontFamily.Default
        else -> manrope
    }
    // Vazirmatn draws larger and sits taller than Roboto at the same size.
    val grow = if (lang == Lang.Fa) 1.12f else 1f
    fun style(family: FontFamily, size: Int, line: Int, weight: Int, spacing: TextUnit = 0.sp, breaks: LineBreak = balanced) = TextStyle(
        fontFamily = family, fontSize = size.sp, lineHeight = (line * grow).sp, fontWeight = FontWeight(weight),
        letterSpacing = if (lang == Lang.Fa) 0.sp else spacing, textDirection = TextDirection.Content,
        lineBreak = breaks,
    )
    val close = if (lang == Lang.Ru) (-0.015).em else (-0.028).em
    return Typography(
        displayLarge = style(face, 44, 48, 700, close),
        displayMedium = style(face, 36, 42, 700, close),
        displaySmall = style(face, 32, 38, 700, close),
        headlineLarge = style(face, 28, 36, 750, close),
        headlineMedium = style(face, 24, 30, 750, (-0.015).em),
        headlineSmall = style(face, 20, 26, 750, (-0.01).em),
        titleLarge = style(face, 18, 24, 750, (-0.01).em),
        titleMedium = style(face, 16, 22, 700),
        titleSmall = style(face, 14, 20, 700),
        bodyLarge = style(face, 16, 22, 500, breaks = filled),
        bodyMedium = style(face, 14, 20, 500, breaks = filled),
        bodySmall = style(face, 13, 18, 500, breaks = filled),
        labelLarge = style(face, 14, 20, 700),
        labelMedium = style(face, 13, 18, 600),
        labelSmall = style(face, 12, 16, 600),
    )
}

private val shapes = Shapes(
    extraSmall = RoundedCornerShape(4.dp), small = RoundedCornerShape(8.dp), medium = RoundedCornerShape(16.dp),
    large = RoundedCornerShape(20.dp), extraLarge = RoundedCornerShape(28.dp),
)

@Composable
fun isDark(theme: Theme) = when (theme) {
    Theme.System -> isSystemInDarkTheme()
    Theme.Light -> false
    Theme.Dark -> true
}

@Composable
fun TunRayTheme(dark: Boolean, content: @Composable () -> Unit) {
    val lang = I18n.lang
    val type = remember(lang) { type(lang) }
    MaterialTheme(colorScheme = if (dark) app.tunray.android.ui.dark else light, typography = type, shapes = shapes) {
        CompositionLocalProvider(
            LocalInk provides if (dark) darkInk else lightInk,
            LocalLayoutDirection provides if (lang == Lang.Fa) LayoutDirection.Rtl else LayoutDirection.Ltr,
            content = content,
        )
    }
}

