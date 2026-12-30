// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.withInfiniteAnimationFrameMillis
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.tunray.android.I18n
import app.tunray.android.Lang
import app.tunray.android.Prefs
import app.tunray.android.WarpPace
import app.tunray.android.WarpSteps
import app.tunray.android.WarpTimes
import app.tunray.android.digits
import app.tunray.android.engine.WarpLane
import app.tunray.android.engine.WarpScan
import app.tunray.android.iso
import app.tunray.android.ms
import app.tunray.android.t
import kotlin.math.PI
import kotlin.math.cos

/** A name takes a smaller size before it is cut. */
private val Fit = TextAutoSize.StepBased(10.sp, 14.sp, .5.sp)

private const val ACROSS = 6
private const val DOWN = 5
private const val CELLS = ACROSS * DOWN
private const val POP = 340f

/** How many addresses a round tries at once, as in the engine's warp_scan.rs. */
private fun atOnce(lane: String) = when (lane) {
    "wireguard" -> 12
    "http2" -> 10
    else -> 8
}

/**
 * The search for a WARP connection: how long is left, the four steps with what each one took, and every address tried over
 * each protocol at the same time.
 */
@Composable
internal fun WarpBoard(scan: WarpScan?, modifier: Modifier = Modifier, times: WarpTimes? = null) {
    val running = scan?.running == true
    val done = scan?.stage == "done"
    val step = if (done) 4 else if (running) WarpSteps.indexOf(scan.stage) else -1
    val usual by Prefs.warpPace.collectAsState()
    val mine = times?.takeIf { it.startedAt == scan?.startedAt }
    val began = if (step in 0..3) mine?.began?.get(step)?.takeIf { it > 0 } ?: scan!!.startedAt else 0
    val spent = secondsSince(began) * 1000
    val best = scan?.best
    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp)) {
        val (small, big) = when {
            running && WarpPace.late(usual[step], spent) -> stageName(scan.stage) to t("Longer than usual")
            running -> stageName(scan.stage) to (WarpPace.round(WarpPace.left(usual, step, spent))?.let { t("About {n} s left", "n" to it) } ?: t("A few seconds left"))
            done -> t("WARP is ready") to (mine?.ended?.takeIf { it > 0 }?.let { t("Found in {n} s", "n" to ((it - mine.startedAt + 500) / 1000).toInt()) } ?: t("Found"))
            scan?.stage == "failed" -> t("No WARP connection found") to t("Nothing got through")
            else -> t("Usually takes") to t("About {n} s", "n" to (WarpPace.round(usual.sum()) ?: 5))
        }
        Column(Modifier.padding(horizontal = 4.dp).semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }) {
            Swap(small) { Text(it, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.titleSmall) }
            Swap(big) { Text(it, style = MaterialTheme.typography.headlineMedium.tabular, fontWeight = FontWeight.Bold) }
        }
        val density = LocalDensity.current
        CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(1.15f))) { Column {
            Track(step, usual, began, mine, scan?.stage == "failed")
            Spacer(Modifier.height(16.dp))
            val turn = pulse(1300, 0, running)
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                for (code in listOf("wireguard", "http2", "http3")) {
                    val lane = scan?.lanes?.firstOrNull { it.lane == code } ?: WarpLane(code)
                    Protocol(lane, step, lane.lane == best?.lane, turn, Modifier.weight(1f))
                }
            }
        } }
        if (step >= 1 || scan?.stage == "failed") Text(
            t("{n} addresses tried, {ok} answered", "n" to digits(scan?.tried ?: 0), "ok" to digits(scan?.lanes.orEmpty().sumOf { l -> l.tries.count { it } })),
            Modifier.fillMaxWidth(), MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center, style = MaterialTheme.typography.bodyMedium.tabular,
        ) else Text(t("Up to {n} at once over 3 protocols", "n" to digits(30)), Modifier.fillMaxWidth(), MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center, style = MaterialTheme.typography.bodyMedium)
    }
}

/** 1200 ms as 1.2, in the digits of the language. */
private fun tenths(ms: Long) = ((ms + 50) / 100).toInt().let { digits(it / 10) + (if (I18n.lang == Lang.Fa) "٫" else ".") + digits(it % 10) }

@Composable
private fun Swap(text: String, content: @Composable (String) -> Unit) =
    AnimatedContent(text, label = "text", transitionSpec = { fadeIn(tween(200, 60)) togetherWith fadeOut(tween(100)) }) { content(it) }

/** The four steps in a line. The running one fills at the pace it usually takes, and a finished one says how long it took. */
@Composable
private fun Track(step: Int, usual: List<Long>, began: Long, times: WarpTimes?, failed: Boolean) {
    val scheme = MaterialTheme.colorScheme
    val still by Prefs.reduceMotion.collectAsState()
    val now = remember(began) { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(began, still) { if (began > 0 && !still) while (true) withInfiniteAnimationFrameMillis { now.longValue = System.currentTimeMillis() } }
    if (still) secondsSince(began).let { now.longValue = began + it * 1000 }
    // How far each bar got, so the rest of it fills from there.
    val got = remember { FloatArray(4) }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp)) {
        for ((i, name) in listOf(t("Keys"), t("Search"), t("Check"), t("Data")).withIndex()) {
            val full by animateFloatAsState(if (i < step) 1f else 0f, if (still) snap() else tween(360, easing = Ease), label = "full")
            val tone by animateColorAsState(if (i == step) scheme.primary else if (i < step) scheme.onSurface else scheme.onSurfaceVariant, tween(250), label = "tone")
            val took = times?.took(i)?.takeIf { i < step }?.let { t("{n} s", "n" to tenths(it)) }
            Column(Modifier.weight(1f).clearAndSetSemantics { contentDescription = listOfNotNull(name, took).joinToString(", ") }, Arrangement.spacedBy(6.dp)) {
                Canvas(Modifier.fillMaxWidth().height(10.dp)) {
                    val round = CornerRadius(size.height / 2)
                    drawRoundRect(scheme.surfaceContainerHighest, cornerRadius = round)
                    if (i == step) got[i] = WarpPace.part(usual[i], (now.longValue - began).coerceAtLeast(0)) else if (i > step) got[i] = 0f
                    val part = got[i] + (1 - got[i]) * if (i < step) full else 0f
                    val wide = size.width * part
                    if (part > 0f) clipPath(Path().apply { addRoundRect(RoundRect(Rect(Offset.Zero, size), round)) }) {
                        drawRoundRect(if (failed) scheme.outline else scheme.primary, Offset(if (layoutDirection == LayoutDirection.Rtl) size.width - wide else 0f, 0f), Size(wide, size.height), round)
                    }
                }
                Column {
                    Text(name, color = tone, style = MaterialTheme.typography.labelLarge, fontWeight = if (i == step) FontWeight.Bold else FontWeight.Medium, maxLines = 1, softWrap = false, autoSize = Fit)
                    Text(took ?: "", color = scheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium.tabular, maxLines = 1, softWrap = false)
                }
            }
        }
    }
}

/** One protocol: a square for every address, filled when it answered. The ones being asked right now light up in turn. */
@Composable
private fun Protocol(lane: WarpLane, step: Int, first: Boolean, turn: State<Float>?, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    val still by Prefs.reduceMotion.collectAsState()
    val name = wayName(lane.lane)
    val hits = lane.tries.any { it }
    val out = step >= 2 && !hits || step >= 3 && !first
    val seen by animateFloatAsState(if (out) .45f else 1f, tween(300), label = "seen")
    val ground by animateColorAsState(if (first) scheme.primaryContainer else scheme.surfaceContainer, tween(300), label = "ground")
    val ink by animateColorAsState(if (first) scheme.onPrimaryContainer else scheme.onSurface, tween(300), label = "ink")
    val waiting = if (step == 1) atOnce(lane.lane) else 0
    // Whole rows leave at the top once there is no room.
    val gone = ((lane.tries.size + waiting - CELLS + ACROSS - 1).coerceAtLeast(0)) / ACROSS * ACROSS
    val pop = remember { Animatable(1f) }
    val old = remember { intArrayOf(lane.tries.size) }
    val fresh = remember(lane.tries.size) { old[0].also { old[0] = lane.tries.size } }
    LaunchedEffect(lane.tries.size) {
        if (still || fresh >= lane.tries.size) return@LaunchedEffect
        pop.snapTo(0f)
        pop.animateTo(1f, tween(POP.toInt(), easing = Ease))
    }
    val value = lane.bestMs?.let { iso(ms(it)) }
    Column(
        modifier.graphicsLayer { alpha = seen }.clip(RoundedCornerShape(20.dp)).background(ground).padding(12.dp)
            .clearAndSetSemantics { contentDescription = "$name, " + (value ?: t("{n} tried", "n" to lane.tries.size)) },
        Arrangement.spacedBy(10.dp),
    ) {
        // As high for a name that had to shrink, so the squares of all three line up.
        Box(Modifier.height(with(LocalDensity.current) { MaterialTheme.typography.labelLarge.lineHeight.toDp() }), Alignment.CenterStart) {
            Text(iso(name), color = ink, style = MaterialTheme.typography.labelLarge, maxLines = 1, softWrap = false, autoSize = Fit)
        }
        Canvas(Modifier.fillMaxWidth().aspectRatio(ACROSS / DOWN.toFloat())) {
            val gap = 3.dp.toPx()
            val side = (size.width - gap * (ACROSS - 1)) / ACROSS
            val high = (size.height - gap * (DOWN - 1)) / DOWN
            val at = turn?.value ?: 0f
            for (cell in 0 until CELLS) {
                val i = gone + cell
                val col = cell % ACROSS
                val row = cell / ACROSS
                val x = if (layoutDirection == LayoutDirection.Rtl) ACROSS - 1 - col else col
                val spot = Offset(x * (side + gap), row * (high + gap))
                val ok = lane.tries.getOrNull(i)
                fun box(color: Color, scale: Float = 1f) = drawRoundRect(color, Offset(spot.x + side * (1 - scale) / 2, spot.y + high * (1 - scale) / 2), Size(side * scale, high * scale), CornerRadius(3.dp.toPx() * scale))
                val wave = if (turn == null) 0f else (1 + cos(2 * PI.toFloat() * (at - (col + row * 2) / 14f))) / 2
                val into = if (i >= fresh) pop.value else 1f
                box(ink.copy(alpha = .09f))
                when {
                    ok == true -> box(if (step >= 2 && !out && turn != null) lerp(scheme.primary, ink, wave * wave * .45f) else scheme.primary, .4f + .6f * into)
                    ok == false -> box(ink.copy(alpha = .26f * into))
                    i < lane.tries.size + waiting -> box(scheme.primary.copy(alpha = if (turn == null) .2f else .12f + .38f * wave * wave))
                    step == 0 -> box(scheme.primary.copy(alpha = .22f * wave * wave))
                }
            }
        }
        Text(value ?: "–", color = if (first) ink else if (value != null) scheme.onSurface else scheme.onSurfaceVariant, style = MaterialTheme.typography.titleMedium.tabular, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
    }
}
