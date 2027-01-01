// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.withInfiniteAnimationFrameNanos
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.FirstBaseline
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import app.tunray.android.Prefs
import app.tunray.android.engine.Outcome
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.log10
import kotlin.math.roundToInt

val JOIN = 2.dp
private val INNER = 8.dp

@Composable
fun joinedShape(first: Boolean, last: Boolean, outer: Dp, press: InteractionSource? = null, inner: Dp = INNER): Shape {
    val pressed = press?.collectIsPressedAsState()?.value == true
    val soft by animateDpAsState(if (pressed) outer.coerceAtMost(24.dp) else inner, spring(.8f, Spring.StiffnessMedium), label = "corner")
    val a = if (first) outer else soft
    val b = if (last) outer else soft
    return RoundedCornerShape(topStart = a, bottomStart = a, topEnd = b, bottomEnd = b)
}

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
        modifier.focusRing(press).background(fill, joinedShape(first, last, outer, press)).clickable(press, null, enabled, role = Role.Button, onClick = onClick)
            .graphicsLayer { alpha = if (enabled) 1f else .5f }
            .then(if (label == null) Modifier else Modifier.clearAndSetSemantics { contentDescription = label }),
        Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), Alignment.CenterVertically,
    ) { CompositionLocalProvider(LocalContentColor provides ink) { content() } }
}

@Composable
fun Bars(ms: Int?, modifier: Modifier = Modifier, ink: Color = MaterialTheme.colorScheme.primary, beat: State<Float>? = null, width: Dp = 22.dp) {
    val full = barsOf(ms)
    val up = animateFloatAsState(full.toFloat(), tween(320, easing = Ease), label = "bars")
    val fill = if (full == 1) LocalInk.current.slow else ink
    val rest = LocalContentColor.current.copy(alpha = .16f)
    Canvas(modifier.size(grown(width), grown(width * 14 / 22))) {
        val w = size.width * 4 / 22
        repeat(4) { i ->
            val h = size.height * (5 + 3 * i) / 14
            val on = if (beat == null) (up.value - i).coerceIn(0f, 1f) else (1 - cos(2 * PI.toFloat() * (beat.value - i * .12f))) / 2
            drawRoundRect(lerp(rest, fill, on), Offset(i * w * 1.5f, size.height - h), Size(w, h), CornerRadius(w / 2))
        }
    }
}

const val SLOW = 600

internal fun barsOf(ms: Int?) = when {
    ms == null -> 0
    ms < 180 -> 4
    ms < 300 -> 3
    ms < SLOW -> 2
    else -> 1
}

internal val Outcome?.answered get() = this?.takeIf { it.ok }?.ms

/** Bars that keep reaching up, for anything the app is working on. */
@Composable
fun Reaching(width: Dp = 22.dp, color: Color = MaterialTheme.colorScheme.primary) = Bars(null, ink = color, beat = rememberBeat(true), width = width)

/** A speedometer: the needle swings to [bytesPerSec] and the dial fills up behind it. Each step of ten is as wide, up to 1000 Mbps. */
@Composable
fun Gauge(bytesPerSec: Long, size: Dp) {
    val part by animateFloatAsState((log10(1 + bytesPerSec * 8 / 1e6) / 3).toFloat().coerceIn(0f, 1f), spring(.62f, 90f), label = "gauge")
    val color = MaterialTheme.colorScheme.primary
    val track = MaterialTheme.colorScheme.onSurface.copy(alpha = .12f)
    val needle = MaterialTheme.colorScheme.onSurface
    Canvas(Modifier.size(size)) {
        val w = this.size.width * .1f
        val at = Offset(w / 2, w / 2)
        val box = Size(this.size.width - w, this.size.height - w)
        val style = Stroke(w, cap = StrokeCap.Round)
        drawArc(track, 135f, 270f, false, at, box, style = style)
        if (part > .005f) drawArc(color, 135f, 270f * part.coerceAtMost(1f), false, at, box, style = style)
        rotate(135f + 270f * part) {
            val long = this.size.width * .31f
            drawLine(needle, center, center + Offset(long, 0f), w * .75f, StrokeCap.Round)
        }
        drawCircle(needle, w * .95f)
    }
}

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

/**
 * The last seconds of traffic as one smooth line. It flows on at an even pace, one second behind, and its height eases to
 * a new scale, so neither a late second nor a sudden burst makes it jump. It lies still while next to nothing flows.
 */
@Composable
fun Trail(values: List<Long>, color: Color, modifier: Modifier) {
    val calm by Prefs.reduceMotion.collectAsState()
    val still = values.size < 2 || values.max() < QUIET / 8
    val flow = remember { Drift() }
    val top = maxOf(values.maxOrNull() ?: 0, QUIET).toFloat()
    remember(values) { flow.apply { take(values.size, top) } }
    LaunchedEffect(values, calm) {
        if (still || calm) return@LaunchedEffect flow.settle(top)
        var before = 0L
        while (flow.moves(top)) withInfiniteAnimationFrameNanos { time ->
            flow.step(if (before == 0L) 0f else ((time - before) / 1e9f).coerceAtMost(.1f), top)
            before = time
        }
    }
    val shape = remember { Path() }
    Canvas(modifier) {
        val line = 2.dp.toPx()
        val floor = size.height - line * 1.5f
        // A quiet connection draws a low line, not its noise at full height.
        val most = flow.most
        val step = size.width / (TRAIL - 4)
        val y = { v: Long -> floor - (v / most).coerceAtMost(1f) * (floor - line * 2) }
        val list = if (still) List(TRAIL) { 0L } else List((TRAIL - values.size).coerceAtLeast(0)) { 0L } + values.takeLast(TRAIL)
        shape.rewind()
        val end = size.width + if (still) 0f else flow.behind * step
        list.forEachIndexed { i, v ->
            val x = end - (list.lastIndex - i) * step
            if (i == 0) shape.moveTo(x, y(v)) else {
                val mid = x - step / 2
                shape.cubicTo(mid, y(list[i - 1]), mid, y(v), x, y(v))
            }
        }
        clipRect {
            drawPath(shape, color, style = Stroke(line, cap = StrokeCap.Round))
            shape.lineTo(end, size.height)
            shape.lineTo(end - list.lastIndex * step, size.height)
            shape.close()
            drawPath(shape, Brush.verticalGradient(listOf(color.copy(alpha = .26f), color.copy(alpha = .03f))))
        }
    }
}

/** Where a [Trail] is: how many seconds of it are still to flow in, and the speed at its top. */
internal class Drift {
    var behind by mutableFloatStateOf(0f)
        private set
    var most by mutableFloatStateOf(0f)
        private set
    private var known = 0

    /** Another second came in. The first look at a line that is already there shows it as it is. */
    fun take(size: Int, top: Float) {
        if (known == 0) most = top
        if (known > 0) behind = (behind + 1).coerceAtMost(2f)
        known = size
    }

    fun settle(top: Float) {
        behind = 0f
        most = top
    }

    fun moves(top: Float) = behind > 0 || abs(most - top) > top * .005f

    fun step(dt: Float, top: Float) {
        // Seconds don't come exactly on time. A line that falls behind flows a little faster instead of jumping.
        behind = (behind - dt * (.7f + .35f * behind.coerceAtLeast(.6f))).coerceAtLeast(0f)
        most += (top - most) * (1 - exp(-dt / .4f))
    }
}

/** How many seconds [Trail] shows. */
const val TRAIL = 24
private const val QUIET = 60_000L

/** A speed that glides to its new value instead of jumping there. [text] writes it. */
@Composable
fun rememberGliding(value: Long, text: (Long) -> String): State<String> {
    val at = animateFloatAsState(value.toFloat(), tween(850, easing = LinearEasing), label = "speed")
    val write by rememberUpdatedState(text)
    return remember { derivedStateOf { write(at.value.toLong()) } }
}

/** A number whose changed digits roll. It's read out by what holds it, and moves without being laid out again. */
@Composable
fun Rolling(text: String, style: TextStyle, modifier: Modifier = Modifier) {
    val ink = LocalContentColor.current
    val measurer = rememberTextMeasurer(1)
    val density = LocalDensity.current
    // Each digit takes its own width, since large ones spaced alike look apart.
    val look = style.copy(letterSpacing = (-.02).em)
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

@Composable
fun ActionFace(@DrawableRes icon: Int, text: String, tint: Color, working: Boolean = false) = Column(
    Modifier.padding(horizontal = 4.dp, vertical = 6.dp), Arrangement.spacedBy(4.dp, Alignment.CenterVertically), Alignment.CenterHorizontally,
) {
    if (working) Box(Modifier.size(grown(22.dp)), Alignment.Center) { Reaching() } else Glyph(icon, size = 22.dp, tint = tint)
    Fit(text, MaterialTheme.typography.labelSmall)
}
