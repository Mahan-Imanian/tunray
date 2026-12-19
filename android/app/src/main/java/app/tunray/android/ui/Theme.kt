// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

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

/** The colours of the Windows app, from ui/src/app/style.ts. */
private val dark = darkColorScheme(
    primary = Color(0xFF4FD8CC), onPrimary = Color(0xFF003733),
    primaryContainer = Color(0xFF00504B), onPrimaryContainer = Color(0xFFB5ECE6),
    secondaryContainer = Color(0xFF2B4644), onSecondaryContainer = Color(0xFFCCE8E3),
    background = Color(0xFF141416), onBackground = Color(0xFFF2F2F7),
    surface = Color(0xFF141416), onSurface = Color(0xFFF2F2F7), onSurfaceVariant = Color(0xFFA9A9B1),
    surfaceContainerLowest = Color(0xFF111113), surfaceContainerLow = Color(0xFF1C1C1E), surfaceContainer = Color(0xFF1C1C1E),
    surfaceContainerHigh = Color(0xFF28282B), surfaceContainerHighest = Color(0xFF333337),
    outline = Color(0xFF8A8F98), outlineVariant = Color(0xFF38383C),
    error = Color(0xFFFFB4AB), onError = Color(0xFF690005), errorContainer = Color(0xFF4A2320), onErrorContainer = Color(0xFFFFDAD6),
    inverseSurface = Color(0xFFE1E3E2), inverseOnSurface = Color(0xFF2D3130), inversePrimary = Color(0xFF006A63),
)
private val light = lightColorScheme(
    primary = Color(0xFF006A63), onPrimary = Color.White,
    primaryContainer = Color(0xFF9EF2E7), onPrimaryContainer = Color(0xFF00201D),
    secondaryContainer = Color(0xFFCCE8E3), onSecondaryContainer = Color(0xFF051F1C),
    background = Color(0xFFF5F5F7), onBackground = Color(0xFF1D1D1F),
    surface = Color(0xFFF5F5F7), onSurface = Color(0xFF1D1D1F), onSurfaceVariant = Color(0xFF55555C),
    surfaceContainerLowest = Color.White, surfaceContainerLow = Color.White, surfaceContainer = Color.White,
    surfaceContainerHigh = Color(0xFFEBEBEF), surfaceContainerHighest = Color(0xFFDFDFE4),
    outline = Color(0xFF6F7977), outlineVariant = Color(0xFFDADADF),
    error = Color(0xFFBA1A1A), onError = Color.White, errorContainer = Color(0xFFFFDAD6), onErrorContainer = Color(0xFF410002),
    inverseSurface = Color(0xFF2D3130), inverseOnSurface = Color(0xFFEFF1F0), inversePrimary = Color(0xFF4FD8CC),
)

/** Colours with a meaning, outside Material's roles: green is a working connection, amber needs attention. */
@Immutable
data class Signal(val go: Color, val goText: Color, val warn: Color, val warnText: Color, val fair: Color, val rest: Color, val bar: Color)

private val darkSignal = Signal(Color(0xFF32D74B), Color(0xFF5FE07A), Color(0xFFFFB951), Color(0xFFFFB951), Color(0xFFD6DB4A), Color(0xFF7C7C82), Color(0xFF48484E))
private val lightSignal = Signal(Color(0xFF1E9A40), Color(0xFF166A2D), Color(0xFFB86E00), Color(0xFF8A5100), Color(0xFF727A00), Color(0xFF8E8E93), Color(0xFFC7C7CC))
val LocalSignal = staticCompositionLocalOf { darkSignal }

/** TunRay's own Reduce motion switch. Android's animation settings are left alone on purpose. */
object Motion : MotionDurationScale {
    override val scaleFactor get() = if (Prefs.reduceMotion.value) 0f else 1f
}

private fun variable(font: Int) = FontFamily(
    listOf(400, 500, 600, 700, 800).map { Font(font, FontWeight(it), variationSettings = FontVariation.Settings(FontVariation.weight(it))) },
)
private val manrope by lazy { variable(R.font.manrope) }
private val vazirmatn by lazy { variable(R.font.vazirmatn) }

/** Titles and labels get lines of even length. Running text fills its lines, and tidy() keeps its last words together. */
private val balanced = LineBreak(LineBreak.Strategy.Balanced, LineBreak.Strictness.Strict, LineBreak.WordBreak.Default)
private val filled = LineBreak(LineBreak.Strategy.HighQuality, LineBreak.Strictness.Strict, LineBreak.WordBreak.Default)

private fun type(lang: Lang): Typography {
    val body = if (lang == Lang.Fa) vazirmatn else FontFamily.Default
    val display = when (lang) {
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
    return Typography(
        displaySmall = style(display, 34, 40, 700, (-0.02).em),
        headlineMedium = style(display, 26, 32, 700, (-0.015).em),
        headlineSmall = style(display, 22, 28, 700, (-0.01).em),
        titleLarge = style(display, 20, 26, 700, (-0.01).em),
        titleMedium = style(body, 16, 22, 600),
        titleSmall = style(body, 14, 20, 600),
        bodyLarge = style(body, 16, 22, 400, breaks = filled),
        bodyMedium = style(body, 14, 20, 400, breaks = filled),
        bodySmall = style(body, 14, 20, 400, breaks = filled),
        labelLarge = style(body, 15, 20, 600),
        labelMedium = style(body, 13, 18, 500),
        labelSmall = style(body, 12, 16, 500),
    )
}

private val shapes = Shapes(
    extraSmall = RoundedCornerShape(6.dp), small = RoundedCornerShape(8.dp), medium = RoundedCornerShape(12.dp),
    large = RoundedCornerShape(16.dp), extraLarge = RoundedCornerShape(24.dp),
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
            LocalSignal provides if (dark) darkSignal else lightSignal,
            LocalLayoutDirection provides if (lang == Lang.Fa) LayoutDirection.Rtl else LayoutDirection.Ltr,
            content = content,
        )
    }
}

