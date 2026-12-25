// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Dp
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Status
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

/** The logo's own gradient, so the orb turns into the TunRay icon when connected. */
private val BrandLight = Color(0xFF3CC9BB)
private val Brand = Color(0xFF119A90)
private val BrandDeep = Color(0xFF075D59)

/**
 * The big status orb on Home. It charges while connecting, blooms into the logo's colours once connected, and
 * breathes slowly while it stays on. Tapping it does what the main button does.
 */
@Composable
fun Orb(status: Status, size: Dp, label: String, onClick: () -> Unit, modifier: Modifier = Modifier, fresh: Long? = null, celebrated: (Long) -> Unit = {}) {
    val reduce by Prefs.reduceMotion.collectAsState()
    val scheme = MaterialTheme.colorScheme
    val signal = LocalSignal.current
    val haptics = LocalHapticFeedback.current
    val on = status == Status.On
    val busy = status == Status.Connecting || status == Status.Reconnecting

    // How much of the logo colour shows: 0 off, 1 connected.
    val lit by animateFloatAsState(if (on) 1f else 0f, tween(if (on) 650 else 320, easing = FastOutSlowInEasing), label = "lit")
    val ring by animateFloatAsState(if (on || status == Status.Blocked) 1f else 0f, tween(700, easing = FastOutSlowInEasing), label = "ring")
    val bloom = remember { Animatable(1f) }
    val pop = remember { Animatable(1f) }
    LaunchedEffect(fresh) {
        if (fresh == null) return@LaunchedEffect
        celebrated(fresh)
        haptics.performHapticFeedback(HapticFeedbackType.Confirm)
        if (reduce) return@LaunchedEffect
        bloom.snapTo(0f)
        pop.animateTo(.94f, tween(90, easing = FastOutSlowInEasing))
        coroutineScope {
            launch { pop.animateTo(1f, spring(Spring.DampingRatioMediumBouncy, Spring.StiffnessLow)) }
            bloom.animateTo(1f, tween(1100, easing = FastOutSlowInEasing))
        }
    }
    val loop = rememberInfiniteTransition(label = "orb")
    val spin = if (busy && !reduce) loop.animateFloat(0f, 360f, infiniteRepeatable(tween(1100, easing = LinearEasing)), label = "spin").value else 0f
    val breathe = if ((on || busy) && !reduce) loop.animateFloat(0f, 1f, infiniteRepeatable(tween(if (on) 2600 else 900, easing = FastOutSlowInEasing), RepeatMode.Reverse), label = "breathe").value else .5f

    val press = remember { MutableInteractionSource() }
    val pressed by press.collectIsPressedAsState()
    val squeeze by animateFloatAsState(if (pressed) .95f else 1f, spring(Spring.DampingRatioMediumBouncy, Spring.StiffnessMedium), label = "press")

    val mark = painterResource(R.drawable.ic_mark)
    val arcColor = when (status) {
        Status.Reconnecting -> signal.warn
        Status.Blocked -> scheme.error
        else -> Brand
    }
    val track = scheme.outlineVariant.copy(alpha = .55f)
    val rest = scheme.surfaceContainerHigh
    val restMark = scheme.onSurfaceVariant

    Canvas(
        modifier
            .size(size)
            .graphicsLayer { scaleX = squeeze * pop.value; scaleY = squeeze * pop.value }
            .clickable(press, indication = null, role = Role.Button, onClickLabel = label, onClick = onClick),
    ) {
        val c = center
        val r = this.size.minDimension / 2
        val stroke = r * .075f
        val inner = r * .74f

        // Light around the orb while connected, strongest at the ring, so the screen itself feels on.
        if (lit > 0f) {
            val glow = BrandLight.copy(alpha = (.10f + .12f * breathe) * lit)
            drawCircle(Brush.radialGradient(.55f to Color.Transparent, .64f to glow, 1f to Color.Transparent, center = c, radius = r * 1.5f), r * 1.5f, c)
        }
        // The one-time bloom: a ring of light that leaves the orb when it connects, thinning as it goes.
        if (bloom.value < 1f) {
            val b = bloom.value
            drawCircle(BrandLight.copy(alpha = (1 - b) * .6f), r * (.9f + .7f * b), c, style = Stroke(r * .06f * (1f - .8f * b)))
        }

        // The track, then how far round the ring has come.
        val ringR = r - stroke
        drawCircle(track, ringR, c, style = Stroke(stroke))
        val box = Size(ringR * 2, ringR * 2)
        val origin = Offset(c.x - ringR, c.y - ringR)
        if (busy) {
            // A comet: clear at its tail, solid at its head.
            rotate(spin - 90f, c) {
                drawArc(
                    Brush.sweepGradient(0f to arcColor.copy(alpha = 0f), .31f to arcColor, .32f to arcColor.copy(alpha = 0f), center = c), 0f, 110f, false, origin, box,
                    style = Stroke(stroke, cap = StrokeCap.Round),
                )
            }
        }
        if (ring > 0f) {
            val brush = if (status == Status.Blocked) Brush.linearGradient(listOf(arcColor, arcColor)) else Brush.sweepGradient(listOf(BrandLight, Brand, BrandDeep, BrandLight), c)
            drawArc(brush, -90f, 360f * ring, false, origin, box, style = Stroke(stroke, cap = StrokeCap.Round))
        }

        // The face: grey at rest, the logo's gradient when connected.
        val face = inner * (1f + if (busy) .025f * (breathe - .5f) else 0f)
        drawCircle(rest, face, c)
        if (lit > 0f) {
            drawCircle(
                Brush.linearGradient(listOf(BrandLight, Brand, BrandDeep), Offset(c.x - face, c.y - face), Offset(c.x + face, c.y + face)),
                face, c, alpha = lit,
            )
            // The same top light the icon has.
            drawCircle(
                Brush.radialGradient(listOf(Color.White.copy(alpha = .22f * lit), Color.Transparent), Offset(c.x - face * .4f, c.y - face * .55f), face),
                face, c,
            )
        }
        val glyph = face * 1.02f
        translate(c.x - glyph / 2, c.y - glyph / 2) {
            with(mark) { draw(Size(glyph, glyph), colorFilter = ColorFilter.tint(lerp(restMark, Color.White, lit))) }
        }
        if (busy && !reduce) {
            // A light at the comet's head.
            val a = Math.toRadians((spin + 20).toDouble())
            val dot = Offset(c.x + ringR * kotlin.math.cos(a).toFloat(), c.y + ringR * kotlin.math.sin(a).toFloat())
            drawCircle(Brush.radialGradient(listOf(arcColor.copy(alpha = .5f), Color.Transparent), dot, stroke * 2.6f), stroke * 2.6f, dot)
        }
    }
}
