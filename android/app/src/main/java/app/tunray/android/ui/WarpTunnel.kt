// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.withInfiniteAnimationFrameMillis
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.engine.WarpLane
import app.tunray.android.engine.WarpScan
import app.tunray.android.iso
import app.tunray.android.ms
import app.tunray.android.t
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.sin
import kotlinx.coroutines.delay

private class Stone(val bore: Color, val near: Color, val far: Color, val floorNear: Color, val floorFar: Color, val lit: Color, val litFar: Color, val frame: Color, val day: Color, val ink: Color, val label: Color)

private val Night = Stone(
    Color(0xFF0D1415), Color(0xFF263132), Color(0xFF61716F), Color(0xFF192223), Color(0xFF7E908D),
    Color(0xFF2BA594), Color(0xFF7BE8D8), Color(0xFF0B1112), Color(0xFFEEF4F3), Color(0xFF0B1112), Color(0xFFEEF4F3),
)
private val Day = Stone(
    Color(0xFF91A4A0), Color(0xFFC3D0CD), Color(0xFFEAF1EF), Color(0xFFDDE7E4), Color(0xFFFFFFFF),
    Color(0xFF067064), Color(0xFF14998A), Color(0xFF3C4F4B), Color(0xFFFFFFFF), Color(0xFF0D1A18), Color(0xFF0D1A18),
)

/** Rings in sight, and the panels in one ring and the next, whose joints don't meet. */
private const val SIGHT = 9
private const val EVEN = 9
private const val PAIR = EVEN * 2 + 1

/** Rings that stand from the start. */
private const val ENTRANCE = 2
private const val LAY = 320f

/** Half of the floor's width, as an angle from straight down. */
private const val FLOOR = 40f

private fun firstOf(ring: Int) = ring / 2 * PAIR + if (ring % 2 == 1) EVEN else 0

private fun ringOf(panel: Int) = panel / PAIR * 2 + if (panel % PAIR >= EVEN) 1 else 0

private class Slab(val ok: Boolean, val since: Long)

/** Every try in the order it came, and when its panel went in. The ones from before it was opened stand already. */
private class Wall {
    private var laid = emptyList<Slab>()
    private val seen = IntArray(3)
    private var fresh = true

    fun take(lanes: List<WarpLane>, now: Long): List<Slab> {
        if (lanes.sumOf { it.tries.size } < laid.size) {
            laid = emptyList()
            seen.fill(0)
        }
        val next = lanes.take(3).flatMapIndexed { i, lane -> (seen[i] until lane.tries.size).map { Triple(it, i, lane.tries[it]) } }.sortedWith(compareBy({ it.first }, { it.second }))
        laid = laid + next.mapIndexed { i, one -> Slab(one.third, if (fresh || now == 0L) 0 else now + 45L * i) }
        lanes.take(3).forEachIndexed { i, lane -> seen[i] = lane.tries.size }
        fresh = false
        return laid
    }
}

/**
 * The search as a tunnel being built towards Cloudflare. Every address tried lays a panel in its wall, a teal one when it
 * answered. The way out comes closer with each step, and the fastest answer stands in it.
 */
@Composable
internal fun WarpTunnel(scan: WarpScan?, modifier: Modifier = Modifier) = Column(modifier) {
    val still by Prefs.reduceMotion.collectAsState()
    val stone = if (LocalInk.current.dark) Night else Day
    val running = scan?.running == true
    val failed = scan?.stage == "failed"
    val best = scan?.best?.bestMs ?: 0
    val at = if (scan?.stage == "done") 4 else if (running) WarpSteps.indexOf(scan.stage) else -1

    val now = remember { mutableLongStateOf(0) }
    val wall = remember { Wall() }
    val lanes = scan?.lanes.orEmpty()
    val laid = remember(lanes) { wall.take(lanes, if (still) 0 else now.longValue) }
    val beat = pulse(1500, 200, running)
    LaunchedEffect(still, running) {
        if (!still && running) while (true) withInfiniteAnimationFrameMillis { now.longValue = it }
    }

    val face = ringOf(ENTRANCE / 2 * PAIR + laid.size).toFloat()
    val step = animateFloatAsState((face - 4.5f).coerceAtLeast(0f), if (still) snap() else tween(900, easing = Ease), label = "forward")
    val tall = (LocalWindowInfo.current.containerDpSize.height * .4f).coerceIn(188.dp, 320.dp)
    val part = when (at) {
        1 -> .165f
        2 -> .19f
        3 -> .22f
        4 -> .32f
        else -> .15f
    }
    val exit = animateDpAsState((tall * part).coerceAtLeast(42.dp), if (still) snap() else tween(800, easing = Ease), label = "exit")
    val aside = DpOffset(tall * .1f, tall * -.05f)
    val name = if (running) stageName(scan.stage) else null
    val said = listOfNotNull(name, best.takeIf { it > 0 }?.let { iso(ms(it)) }).joinToString(", ")
    val path = remember { Path() }

    Box(Modifier.fillMaxWidth().height(tall).clip(RoundedCornerShape(28.dp)).background(stone.bore).clearAndSetSemantics { if (said.isNotEmpty()) contentDescription = said; liveRegion = LiveRegionMode.Polite }) {
        Canvas(Modifier.fillMaxSize()) {
            val end = Offset(center.x + aside.x.toPx(), center.y + aside.y.toPx())
            val core = exit.value.toPx()
            val edge = hypot(size.width, size.height) / 2 * 1.2f
            val cam = step.value
            val last = 1 / (1 + SIGHT * .5f)
            fun nearness(ring: Float) = ((1 / (1 + (ring - cam) * .5f) - last) / (1 - last))
            fun middle(k: Float) = Offset(end.x + (center.x - end.x) * k, end.y + (center.y - end.y) * k)
            fun reach(k: Float) = core + (edge - core) * k
            fun spot(k: Float, angle: Float): Offset {
                val a = angle * PI.toFloat() / 180
                return middle(k) + Offset(cos(a), sin(a)) * reach(k)
            }
            fun box(k: Float) = Rect(middle(k), reach(k))
            val lead = beat?.value ?: 0f
            val from = floor(cam).toInt()
            for (ring in from + SIGHT - 1 downTo (from - 1).coerceAtLeast(0)) {
                val far = nearness((ring + 1f).coerceAtMost(cam + SIGHT))
                val near = nearness((ring + .06f).coerceAtLeast(cam - .9f))
                val deep = 1 - far.coerceIn(0f, 1f)
                val shine = deep * deep * deep
                // The floor. While there are no tries to show, light walks along it to the way out.
                val walk = if (beat != null && at != 1) (1 - abs(lead * (SIGHT + 2) - 1 - (ring - cam)) / 1.6f).coerceIn(0f, 1f) else 0f
                val l = 90 + FLOOR
                val r = 90 - FLOOR
                path.rewind()
                path.moveTo(spot(near, l))
                path.lineTo(spot(far, l))
                path.lineTo(spot(far, r))
                path.lineTo(spot(near, r))
                path.close()
                drawPath(path, lerp(lerp(stone.floorNear, stone.floorFar, shine), lerp(stone.lit, stone.litFar, shine), walk * .75f))

                val odd = ring % 2 == 1
                val count = if (odd) EVEN + 1 else EVEN
                val each = (360 - 2 * FLOOR) / EVEN
                for (p in 0 until count) {
                    val index = firstOf(ring) + p - ENTRANCE / 2 * PAIR
                    if (index >= laid.size) {
                        if (index > laid.size || at != 1 || beat == null) continue
                    }
                    val into = when {
                        index < 0 -> 1f
                        index == laid.size -> .25f * (1 - cos(2 * PI.toFloat() * lead)) / 2
                        laid[index].since == 0L -> 1f
                        else -> ((now.longValue - laid[index].since) / LAY).coerceIn(0f, 1f)
                    }
                    if (into <= 0f) continue
                    val a = l + each * (if (odd) (p - .5f).coerceAtLeast(0f) else p.toFloat())
                    val b = l + each * (if (odd) (p + .5f).coerceAtMost(EVEN.toFloat()) else p + 1f)
                    // It comes in from the side of the viewer and settles.
                    val settle = (1 - into) * (1 - into)
                    val k1 = near + (near - far) * .5f * settle
                    val k0 = far + (near - far) * .5f * settle
                    val start = a + .7f
                    val sweep = b - a - 1.4f
                    path.rewind()
                    path.arcTo(box(k1), start, sweep, true)
                    path.arcTo(box(k0), start + sweep, -sweep, false)
                    path.close()
                    val turn = ((a + b) / 2 - 270) / 140
                    val side = .5f - .5f * turn
                    val ok = index >= 0 && index < laid.size && laid[index].ok
                    val wall = lerp(stone.near, stone.far, (shine * .85f + side * .22f).coerceIn(0f, 1f))
                    drawPath(path, if (ok) lerp(stone.lit, stone.litFar, (shine + side * .2f).coerceIn(0f, 1f)) else wall, alpha = into.coerceIn(0f, 1f))
                }
            }
            drawCircle(stone.frame, core + 1.dp.toPx(), end)
            drawCircle(if (failed) stone.near else stone.day, core - 4.dp.toPx(), end)
        }
        // The number waits for its panel.
        var shown by remember { mutableIntStateOf(best) }
        LaunchedEffect(best, still) {
            if (!still && best > 0) delay(LAY.toLong())
            shown = best
        }
        val density = LocalDensity.current
        CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(1.2f))) {
            AnimatedContent(
                if (failed) -1 else shown, Modifier.align(Alignment.Center).absoluteOffset(aside.x, aside.y), contentAlignment = Alignment.Center, label = "end",
                transitionSpec = { (fadeIn(tween(200, 80)) + scaleIn(spring(.7f, 400f), .8f)) togetherWith fadeOut(tween(90)) },
            ) { at ->
                if (at <= 0) Glyph(if (at < 0) R.drawable.ic_x_mark else R.drawable.ic_cloud, size = 34.dp, tint = if (at < 0) stone.label else stone.ink)
                else Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    val text = ms(at)
                    val unit = text.trimStart { it.isDigit() }
                    Text(iso(text.removeSuffix(unit)), color = stone.ink, style = MaterialTheme.typography.headlineMedium.tabular, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                    Text(unit.trim(), color = stone.ink.copy(alpha = .7f), style = MaterialTheme.typography.labelMedium, maxLines = 1, softWrap = false)
                }
            }
        }
    }
    if (name != null) Row(Modifier.fillMaxWidth().padding(4.dp, 12.dp, 4.dp, 0.dp).clearAndSetSemantics {}, Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        AnimatedContent(name, Modifier.weight(1f), label = "step", transitionSpec = { fadeIn(tween(200, 60)) togetherWith fadeOut(tween(100)) }) { Text(it, style = MaterialTheme.typography.titleMedium) }
        val s = secondsSince(scan!!.startedAt)
        Text(iso("%d:%02d".format(s / 60, s % 60)), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.titleMedium.tabular)
    }
}

private fun Path.moveTo(to: Offset) = moveTo(to.x, to.y)

private fun Path.lineTo(to: Offset) = lineTo(to.x, to.y)
