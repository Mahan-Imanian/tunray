// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.FirstBaseline
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.tunray.android.Prefs
import app.tunray.android.engine.Outcome
import kotlin.math.roundToInt

/** The space between parts that belong together, and the corners they turn to each other. */
val JOIN = 2.dp
private val INNER = 8.dp

/** One part of a connected row: round where the row ends, nearly square where it goes on. A press rounds the inner corners. */
@Composable
fun joinedShape(first: Boolean, last: Boolean, outer: Dp, press: InteractionSource? = null, inner: Dp = INNER): Shape {
    val pressed = press?.collectIsPressedAsState()?.value == true
    val soft by animateDpAsState(if (pressed) outer.coerceAtMost(24.dp) else inner, spring(.8f, Spring.StiffnessMedium), label = "corner")
    val a = if (first) outer else soft
    val b = if (last) outer else soft
    return RoundedCornerShape(topStart = a, bottomStart = a, topEnd = b, bottomEnd = b)
}

/** The same from top to bottom. */
fun stackedShape(first: Boolean, last: Boolean, outer: Dp, inner: Dp): Shape {
    val a = if (first) outer else inner
    val b = if (last) outer else inner
    return RoundedCornerShape(topStart = a, topEnd = a, bottomStart = b, bottomEnd = b)
}

/** A part of a connected row that can be pressed. [label] is what a screen reader says when the words on it are short. */
@Composable
fun JoinedButton(first: Boolean, last: Boolean, outer: Dp, fill: Color, ink: Color, modifier: Modifier, label: String? = null, enabled: Boolean = true, onClick: () -> Unit, content: @Composable () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Row(
        modifier.focusRing(press).clip(joinedShape(first, last, outer, press)).background(fill).clickable(press, null, enabled, role = Role.Button, onClick = onClick)
            .graphicsLayer { alpha = if (enabled) 1f else .5f }
            .then(if (label == null) Modifier else Modifier.clearAndSetSemantics { contentDescription = label }),
        Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), Alignment.CenterVertically,
    ) { CompositionLocalProvider(LocalContentColor provides ink) { content() } }
}

/** How well a server answers, as four bars. */
@Composable
fun Bars(ms: Int?, modifier: Modifier = Modifier, ink: Color = MaterialTheme.colorScheme.primary) {
    val full = barsOf(ms)
    val fill = if (full == 1) LocalInk.current.slow else ink
    val rest = LocalContentColor.current.copy(alpha = .16f)
    Canvas(modifier.size(grown(22.dp), grown(14.dp))) {
        val w = size.width * 4 / 22
        repeat(4) { i ->
            val h = size.height * (5 + 3 * i) / 14
            drawRoundRect(if (i < full) fill else rest, Offset(i * w * 1.5f, size.height - h), Size(w, h), CornerRadius(w / 2))
        }
    }
}

/** Slower than this gets the colour of a warning. */
const val SLOW = 600

internal fun barsOf(ms: Int?) = when {
    ms == null -> 0
    ms < 180 -> 4
    ms < 300 -> 3
    ms < SLOW -> 2
    else -> 1
}

internal val Outcome?.answered get() = this?.takeIf { it.ok }?.ms

/** A part for each server under test. With [done] null, a light runs along one bar, or lies still with less motion. */
@Composable
fun StepsBar(done: Int?, total: Int, fill: Color = MaterialTheme.colorScheme.primary, height: Dp = 8.dp) {
    val still by Prefs.reduceMotion.collectAsState()
    val track = MaterialTheme.colorScheme.surfaceContainerHighest
    val run = if (done == null && !still) rememberInfiniteTransition(label = "wait").animateFloat(-.3f, 1f, infiniteRepeatable(tween(1300, easing = LinearEasing)), label = "run") else null
    val part by animateFloatAsState((done ?: 0).toFloat() / total.coerceAtLeast(1), tween(250, easing = Ease), label = "done")
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    Canvas(Modifier.fillMaxWidth().height(height).then(if (rtl) Modifier.graphicsLayer { scaleX = -1f } else Modifier)) {
        val round = CornerRadius(size.height / 2)
        // More servers than this no longer read as separate parts.
        if (done != null && total <= 12) {
            val gap = 4.dp.toPx()
            val w = (size.width - gap * (total - 1)) / total
            repeat(total) { i -> drawRoundRect(if (i < done) fill else track, Offset(i * (w + gap), 0f), Size(w, size.height), round) }
        } else {
            drawRoundRect(track, cornerRadius = round)
            if (done != null) drawRoundRect(fill, size = Size(size.width * part, size.height), cornerRadius = round)
            else clipRect { drawRoundRect(fill, Offset(size.width * (run?.value ?: .35f), 0f), Size(size.width * .3f, size.height), round) }
        }
    }
}

/** How much of a plan is left, from 0 to 1. */
@Composable
fun Ring(left: Float, size: Dp = 20.dp) {
    val low = left <= .1f
    val color = if (low) LocalInk.current.slow else MaterialTheme.colorScheme.primary
    val track = MaterialTheme.colorScheme.surfaceContainerHighest
    Canvas(Modifier.size(grown(size))) {
        val w = this.size.width * .15f
        val at = Offset(w, w)
        val box = Size(this.size.width - 2 * w, this.size.height - 2 * w)
        drawArc(track, 0f, 360f, false, at, box, style = Stroke(w))
        if (left > 0) drawArc(color, -90f, 360f * left.coerceIn(.02f, 1f), false, at, box, style = Stroke(w, cap = StrokeCap.Round))
    }
}

/** The last seconds of traffic as one smooth line. It moves on as each second arrives, and lies still while next to nothing flows. */
@Composable
fun Trail(values: List<Long>, color: Color, modifier: Modifier) {
    val still = values.size < 2 || values.max() < QUIET / 8
    val shift = remember { Animatable(0f) }
    LaunchedEffect(values) {
        if (still) return@LaunchedEffect
        shift.snapTo(1f)
        shift.animateTo(0f, tween(400, easing = Ease))
    }
    val shape = remember { Path() }
    Canvas(modifier) {
        val line = 2.dp.toPx()
        val floor = size.height - line * 1.5f
        // A quiet connection draws a low line, not its noise at full height.
        val most = maxOf(values.maxOrNull() ?: 0, QUIET).toFloat()
        val step = size.width / (TRAIL - 2)
        val y = { v: Long -> floor - v / most * (floor - line * 2) }
        val list = if (still) List(TRAIL) { 0L } else List((TRAIL - values.size).coerceAtLeast(0)) { 0L } + values.takeLast(TRAIL)
        shape.rewind()
        list.forEachIndexed { i, v ->
            val x = (i - 1) * step
            if (i == 0) shape.moveTo(x, y(v)) else {
                val mid = x - step / 2
                shape.cubicTo(mid, y(list[i - 1]), mid, y(v), x, y(v))
            }
        }
        clipRect {
            translate(left = shift.value * step) {
                drawPath(shape, color, style = Stroke(line, cap = StrokeCap.Round))
                shape.lineTo(size.width, size.height)
                shape.lineTo(-step, size.height)
                shape.close()
                drawPath(shape, color.copy(alpha = .14f))
            }
        }
    }
}

/** How many seconds [Trail] shows. */
const val TRAIL = 24
private const val QUIET = 60_000L

/** A number whose changed digits roll. It's read out by what holds it, and moves without being laid out again. */
@Composable
fun Rolling(text: String, style: TextStyle, modifier: Modifier = Modifier) {
    val ink = LocalContentColor.current
    val measurer = rememberTextMeasurer(1)
    val density = LocalDensity.current
    val look = style.tabular
    val glyphs = remember(look, density) { HashMap<Char, TextLayoutResult>() }
    fun glyph(c: Char) = glyphs.getOrPut(c) { measurer.measure(c.toString(), look, maxLines = 1, softWrap = false) }
    var before by remember { mutableStateOf(text) }
    var now by remember { mutableStateOf(text) }
    val roll = remember { Animatable(1f) }
    LaunchedEffect(text) {
        if (text == now) return@LaunchedEffect
        before = now
        now = text
        roll.snapTo(0f)
        roll.animateTo(1f, tween(220, easing = Ease))
    }
    val zero = glyph('0')
    val line = zero.firstBaseline.roundToInt()
    val wide = text.sumOf { glyph(it).size.width }
    Spacer(modifier.layout { item, _ -> item.measure(Constraints.fixed(wide, zero.size.height)).let { layout(wide, zero.size.height, mapOf(FirstBaseline to line)) { it.place(0, 0) } } }.clearAndSetSemantics {}.drawBehind {
        val p = roll.value
        var x = size.width
        for (i in 1..now.length) {
            val c = now[now.length - i]
            val old = before.getOrNull(before.length - i)
            x -= glyph(c).size.width
            if (p >= 1f || c == old) drawText(glyph(c), ink, Offset(x, 0f)) else {
                drawText(glyph(c), ink, Offset(x, (1 - p) * size.height * .5f), p)
                if (old != null && p < .6f) drawText(glyph(old), ink, Offset(x, -p * size.height * .5f), 1 - p / .6f)
            }
        }
    })
}

/** An icon over a word, for a row of actions. */
@Composable
fun ActionFace(@DrawableRes icon: Int, text: String, tint: Color) = Column(
    Modifier.padding(horizontal = 4.dp, vertical = 6.dp), Arrangement.spacedBy(4.dp, Alignment.CenterVertically), Alignment.CenterHorizontally,
) {
    Glyph(icon, size = 22.dp, tint = tint)
    Fit(text, MaterialTheme.typography.labelSmall)
}
