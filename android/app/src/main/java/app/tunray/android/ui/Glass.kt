// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.ui.draw.innerShadow
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.DpOffset
import androidx.compose.foundation.shape.CircleShape
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.RenderEffect
import android.graphics.RuntimeShader
import android.graphics.Shader
import android.os.Build
import androidx.annotation.DrawableRes
import androidx.annotation.RequiresApi
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.toRect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asComposeRenderEffect
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.GlobalPositionAwareModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.invalidateDraw
import androidx.compose.ui.node.requireGraphicsContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** What glass lies over. A [layer] is only kept where Android can blur, from version 12. */
class Backdrop(internal val layer: GraphicsLayer?) {
    internal var at: LayoutCoordinates? = null
}

@Composable
fun rememberBackdrop(): Backdrop {
    val layer = if (Build.VERSION.SDK_INT >= 31) rememberGraphicsLayer() else null
    return remember(layer) { Backdrop(layer) }
}

/** The backdrop of the screen this is on. Glass must not be part of what it lies over. */
val LocalBackdrop = compositionLocalOf<Backdrop?> { null }

/** Whether this is on a glass panel. What stands on glass is a light fill, never glass again. */
val LocalOnGlass = compositionLocalOf { false }

/** The ground of a tile, on a glass panel or on the page. */
@Composable
fun tileFill(): Color = if (LocalOnGlass.current) MaterialTheme.colorScheme.onSurface.copy(alpha = .08f) else MaterialTheme.colorScheme.surfaceContainer

fun Modifier.under(backdrop: Backdrop): Modifier {
    val layer = backdrop.layer ?: return this
    return onGloballyPositioned { backdrop.at = it }.drawWithContent {
        layer.record { this@drawWithContent.drawContent() }
        drawLayer(layer)
    }
}

/** Clear glass over [backdrop]: a light blur, bent at the edge, with a thin rim. [thick] blurs more, for a panel with small text. */
@Composable
fun Modifier.glass(round: Dp, backdrop: Backdrop? = LocalBackdrop.current, thick: Boolean = false): Modifier {
    val dark = LocalInk.current.dark
    val tint = if (dark) if (thick) Color(0xB810191A) else Color(0xC4172223) else if (thick) Color(0xB3F7FCFA) else Color(0xA8FFFFFF)
    val ground = MaterialTheme.colorScheme.background
    val pane = this then GlassElement(backdrop, round, tint, ground, dark, if (thick) 18.dp else if (dark) 9.dp else 12.dp)
    return if (dark) pane else pane.clay(RoundedCornerShape(round), false)
}

private data class GlassElement(val backdrop: Backdrop?, val round: Dp, val tint: Color, val ground: Color, val dark: Boolean, val blur: Dp) : ModifierNodeElement<GlassNode>() {
    override fun create() = GlassNode(this)
    override fun update(node: GlassNode) = node.become(this)
}

private class GlassNode(private var look: GlassElement) : Modifier.Node(), DrawModifierNode, GlobalPositionAwareModifierNode {
    private var lens: GraphicsLayer? = null
    private var at: LayoutCoordinates? = null
    private var from = Offset.Unspecified
    private var made: Triple<Size, Float, Dp>? = null
    private val shape = Path()

    fun become(next: GlassElement) {
        look = next
        invalidateDraw()
    }

    override fun onGloballyPositioned(coordinates: LayoutCoordinates) {
        at = coordinates
        val now = offset()
        if (now != from) {
            from = now
            invalidateDraw()
        }
    }

    override fun onDetach() {
        lens?.let { requireGraphicsContext().releaseGraphicsLayer(it) }
        lens = null
        made = null
        at = null
    }

    private fun offset(): Offset {
        val below = look.backdrop?.at?.takeIf { it.isAttached } ?: return Offset.Unspecified
        val here = at?.takeIf { it.isAttached } ?: return Offset.Unspecified
        return below.localPositionOf(here, Offset.Zero)
    }

    override fun ContentDrawScope.draw() {
        val r = minOf(look.round.toPx(), size.minDimension / 2)
        val corner = CornerRadius(r)
        val below = look.backdrop?.layer
        val shift = offset()
        if (Build.VERSION.SDK_INT >= 31 && below != null && shift != Offset.Unspecified && !size.isEmpty()) {
            val lens = lens ?: requireGraphicsContext().createGraphicsLayer().also { this@GlassNode.lens = it }
            val ground = look.ground
            lens.record {
                drawRect(ground)
                translate(-shift.x, -shift.y) { drawLayer(below) }
            }
            val want = Triple(size, r, look.blur)
            if (made != want) {
                made = want
                lens.renderEffect = bent(size, r, minOf(24.dp.toPx(), r), look.blur.toPx()).asComposeRenderEffect()
            }
            shape.rewind()
            shape.addRoundRect(RoundRect(size.toRect(), corner))
            clipPath(shape) { drawLayer(lens) }
            drawRoundRect(look.tint, cornerRadius = corner)
        } else drawRoundRect(look.tint.copy(alpha = .94f).compositeOver(look.ground), cornerRadius = corner)
        if (!look.dark) {
            // Light falls on it from above.
            drawRoundRect(Brush.verticalGradient(0f to Color.White.copy(alpha = .55f), .5f to Color.White.copy(alpha = 0f)), cornerRadius = corner)
            return drawContent()
        }
        val line = 1.dp.toPx()
        val bright = Color.White.copy(alpha = .4f)
        val faint = Color.White.copy(alpha = .07f)
        drawRoundRect(
            Brush.linearGradient(0f to bright, .32f to faint, .5f to Color.Transparent, .7f to faint, 1f to bright, start = Offset(size.width * .2f, 0f), end = Offset(size.width * .8f, size.height)),
            Offset(line / 2, line / 2), Size(size.width - line, size.height - line), CornerRadius(r - line / 2), style = Stroke(line),
        )
        drawContent()
    }
}

/** Shapes what lies on the light theme like soft clay: lit along its top edge and rounded off below, with nothing outside it. [filled] is for a coloured one. */
@Composable
fun Modifier.clay(shape: Shape, filled: Boolean): Modifier {
    if (LocalInk.current.dark) return this
    val edge = if (filled) Color(0x8C00342D) else Color(0x2E0B3D36)
    val lit = if (filled) Color(0x73FFFFFF) else Color.White
    return innerShadow(shape, Shadow(9.dp, edge, offset = DpOffset(0.dp, (-5).dp))).innerShadow(shape, Shadow(1.dp, lit, offset = DpOffset(0.dp, 1.5.dp)))
}

/** The ground of a round button or the chosen part of a capsule: a light fill in the dark theme, clay in the light one. */
@Composable
fun Modifier.raised(shape: Shape): Modifier =
    if (LocalInk.current.dark) background(MaterialTheme.colorScheme.onSurface.copy(alpha = if (LocalOnGlass.current) .08f else .12f), shape)
    else background(Brush.verticalGradient(listOf(Color.White, Color(0xFFE2EFEB))), shape).clay(shape, false)

/** The ground of the chosen one of several, in the app's colour so it's told apart at a glance. [chosenInk] goes on it. */
@Composable
fun Modifier.chosen(shape: Shape): Modifier {
    val dark = LocalInk.current.dark
    return background(Brush.verticalGradient(if (dark) listOf(Color(0xFF2B655D), Color(0xFF1F4F49)) else listOf(Color(0xFFA9E6DA), Color(0xFF86D3C5))), shape).clay(shape, false)
}

@Composable
fun chosenInk() = if (LocalInk.current.dark) Color(0xFFC9F7EE) else Color(0xFF00382F)

/** Blur, a little more colour, and from Android 13 the bend that light takes at a rounded edge. */
@RequiresApi(31)
private fun bent(size: Size, round: Float, edge: Float, blur: Float): RenderEffect {
    val rich = RenderEffect.createColorFilterEffect(ColorMatrixColorFilter(ColorMatrix().apply { setSaturation(1.6f) }))
    val soft = RenderEffect.createBlurEffect(blur, blur, rich, Shader.TileMode.CLAMP)
    if (Build.VERSION.SDK_INT < 33) return soft
    val lens = RuntimeShader(LENS)
    lens.setFloatUniform("size", size.width, size.height)
    lens.setFloatUniform("corner", round)
    lens.setFloatUniform("edge", edge)
    return RenderEffect.createChainEffect(RenderEffect.createRuntimeShaderEffect(lens, "below"), soft)
}

/** Within [edge] of the rim a point shows what lies further in, the more the closer it is. */
private const val LENS = """
uniform shader below;
uniform float2 size;
uniform float corner;
uniform float edge;
half4 main(float2 p) {
    float2 middle = size * 0.5;
    float2 q = p - middle;
    float2 past = abs(q) - (middle - corner);
    float inside = corner - length(max(past, float2(0.0))) - min(max(past.x, past.y), 0.0);
    if (inside >= edge) return below.eval(p);
    float2 way = past.x > 0.0 && past.y > 0.0 ? normalize(past) : (past.x > past.y ? float2(1.0, 0.0) : float2(0.0, 1.0));
    float bend = pow(1.0 - clamp(inside / edge, 0.0, 1.0), 2.2);
    return below.eval(p - way * sign(q) * bend * edge * 0.9);
}
"""

/** One half of a [Duo]. [label] is what a screen reader says when the words are short. */
class Half(@DrawableRes val icon: Int, val text: String, val label: String = text, val enabled: Boolean = true, val busy: Boolean = false, val onClick: () -> Unit)

/** Two things to do in one capsule, the first as tinted glass. [ended] is set when the first ends something, which takes the quiet colour. */
@Composable
fun Duo(first: Half, second: Half, modifier: Modifier = Modifier, high: Dp = 64.dp, floating: Boolean = false, ended: Boolean = false) {
    val scheme = MaterialTheme.colorScheme
    val ground = if (floating) Modifier.glass(high / 2) else Modifier.background(scheme.onSurface.copy(alpha = .07f), RoundedCornerShape(high / 2))
    val halves: @Composable (Modifier) -> Unit = { m ->
        HalfButton(first, m.tinted(!ended), if (ended) scheme.surface else scheme.onPrimary, null)
        HalfButton(second, m, scheme.onSurface, scheme.primary)
    }
    if (largeText()) Column(modifier.fillMaxWidth().then(ground).padding(4.dp), Arrangement.spacedBy(4.dp)) { halves(Modifier.fillMaxWidth().heightIn(min = high - 8.dp)) }
    else Row(modifier.fillMaxWidth().then(ground).padding(4.dp).height(IntrinsicSize.Min), Arrangement.spacedBy(4.dp)) { halves(Modifier.weight(1f).fillMaxHeight().heightIn(min = high - 8.dp)) }
}

@Composable
private fun HalfButton(half: Half, modifier: Modifier, ink: Color, mark: Color?) {
    val press = remember { MutableInteractionSource() }
    val feel = rememberFeel()
    Row(
        Modifier.squish(press).then(modifier).clickable(press, null, half.enabled, role = Role.Button) { feel.press(); half.onClick() }
            .clearAndSetSemantics { contentDescription = half.label; if (!half.enabled) disabled() }.padding(horizontal = 12.dp),
        Arrangement.spacedBy(9.dp, Alignment.CenterHorizontally), Alignment.CenterVertically,
    ) {
        if (half.busy) Reaching() else Glyph(half.icon, size = 22.dp, tint = mark ?: ink)
        CompositionLocalProvider(LocalContentColor provides ink) { Fit(half.text, MaterialTheme.typography.titleMedium.tabular, Modifier.weight(1f, fill = false)) }
    }
}

/** The main button's glass: the app's colour, a little lighter at the top, with the same rim as clear glass. */
@Composable
fun Modifier.tinted(on: Boolean = true): Modifier {
    val scheme = MaterialTheme.colorScheme
    val dark = LocalInk.current.dark
    val top by animateColorAsState(if (!on) scheme.onSurface else if (dark) Color(0xFF63DCCB) else Color(0xFF0C7A6B), tween(300, easing = Ease), label = "top")
    val foot by animateColorAsState(if (!on) scheme.onSurface.copy(alpha = .9f).compositeOver(scheme.surface) else if (dark) Color(0xFF34AB9B) else Color(0xFF00584D), tween(300, easing = Ease), label = "foot")
    return drawBehind {
        val r = size.minDimension / 2
        drawRoundRect(Brush.verticalGradient(listOf(top, foot)), cornerRadius = CornerRadius(r))
        if (!dark) return@drawBehind
        val line = 1.dp.toPx()
        drawRoundRect(Brush.verticalGradient(0f to Color.White.copy(alpha = .5f), .45f to Color.Transparent, 1f to Color.White.copy(alpha = .12f)), Offset(line / 2, line / 2), Size(size.width - line, size.height - line), CornerRadius(r - line / 2), style = Stroke(line))
    }.clay(CircleShape, true)
}
