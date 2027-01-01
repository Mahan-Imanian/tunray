// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.tunray.android.Prefs
import app.tunray.android.WarpPace
import app.tunray.android.WarpSteps
import app.tunray.android.WarpTimes
import app.tunray.android.digits
import app.tunray.android.engine.WarpLane
import app.tunray.android.engine.WarpScan
import app.tunray.android.ms
import app.tunray.android.t
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.min
import kotlin.math.sin

/**
 * The search for a WARP connection as one ring. Each quarter is a step and fills at the pace it usually takes, and the ring
 * swells where an address answered. When WARP is ready the pieces melt into one.
 */
@Composable
internal fun WarpBoard(scan: WarpScan?, modifier: Modifier = Modifier, times: WarpTimes? = null, small: Boolean = false) {
    val running = scan?.running == true
    val done = scan?.stage == "done"
    val failed = scan?.stage == "failed"
    val step = if (done) 4 else if (running) WarpSteps.indexOf(scan.stage).coerceAtLeast(0) else -1
    val usual by Prefs.warpPace.collectAsState()
    val mine = times?.takeIf { it.startedAt == scan?.startedAt }
    val began = if (step in 0..3) mine?.began?.get(step)?.takeIf { it > 0 } ?: scan!!.startedAt else 0
    val spent = secondsSince(began) * 1000
    val best = scan?.best?.takeIf { it.bestMs != null }
    val scheme = MaterialTheme.colorScheme
    val density = LocalDensity.current
    val wide = if (small || LocalWindowInfo.current.containerDpSize.height < 700.dp) 250.dp else 344.dp
    CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(1.15f))) {
        Column(modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.size(wide), Alignment.Center) {
                Ring(step, usual, began, scan?.lanes.orEmpty(), failed)
                Box(Modifier.size(wide * .558f).disc(), Alignment.Center) {
                    val said = when {
                        done -> best?.bestMs?.let { Triple(wayName(best.lane), digits(it), ms(it).substringAfter(' ', "")) }
                        failed -> Triple("", "!", "")
                        running && WarpPace.late(usual[step], spent) -> Triple(t("Longer than usual"), "", "")
                        running -> WarpPace.round(WarpPace.left(usual, step, spent))?.let { around(t("About {n} s left", "n" to it), it) } ?: Triple(t("A few seconds left"), "", "")
                        else -> (WarpPace.round(usual.sum()) ?: 5).let { around(t("About {n} s", "n" to it), it).copy(first = t("Usually takes")) }
                    }
                    if (said != null) AnimatedContent(said, label = "left", transitionSpec = { fadeIn(tween(220, 60)) togetherWith fadeOut(tween(100)) }, contentAlignment = Alignment.Center) { Told(it, wide, failed) }
                }
            }
            Column(
                Modifier.padding(horizontal = 8.dp).semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(2.dp), Alignment.CenterHorizontally,
            ) {
                val title = if (done) t("WARP is ready") else if (failed) failure(scan.error) else if (running) stageName(scan.stage) else t("Find the fastest WARP")
                AnimatedContent(title, label = "title", transitionSpec = { fadeIn(tween(200, 60)) togetherWith fadeOut(tween(100)) }, contentAlignment = Alignment.Center) {
                    Text(it, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
                }
                val note = when {
                    done -> mine?.ended?.takeIf { it > 0 }?.let { t("Found in {n} s", "n" to ((it - mine.startedAt + 500) / 1000).toInt()) } ?: t("Found")
                    failed && scan.error != null && scan.error != "nothing" -> if (scan.tried == 0) null else t("{n} addresses tried", "n" to scan.tried)
                    failed -> t("Try another network")
                    step >= 1 -> t("{n} addresses tried", "n" to scan!!.tried)
                    else -> t("WireGuard, HTTP/2 and HTTP/3 together")
                }
                if (note != null) Text(note, color = scheme.onSurfaceVariant, textAlign = TextAlign.Center, style = MaterialTheme.typography.bodyMedium.tabular)
            }
            Row(Modifier.padding(top = 16.dp).fillMaxWidth().background(scheme.onSurface.copy(alpha = .06f), RoundedCornerShape(30.dp)).padding(4.dp)) {
                for (code in listOf("wireguard", "http2", "http3")) {
                    val lane = scan?.lanes?.firstOrNull { it.lane == code } ?: WarpLane(code)
                    val first = lane.lane == best?.lane
                    Protocol(lane, first, step >= 2 && lane.bestMs == null || step >= 3 && !first, Modifier.weight(1f))
                }
            }
        }
    }
}

/** What stands before the number, the number and its unit, from a whole sentence: "About 20 s left". */
private fun around(said: String, n: Int): Triple<String, String, String> {
    // Texts come with marks that keep words on one line.
    fun plain(text: String) = text.replace("\u2060", "").replace('\u00A0', ' ')
    val whole = plain(said)
    val part = plain(t("{n} s", "n" to n))
    val number = digits(n)
    val at = whole.indexOf(part)
    if (at < 0 || number !in part) return Triple(whole, "", "")
    return Triple(whole.take(at).trim() + "\n" + whole.drop(at + part.length).trim(), number, part.replace(number, "").trim())
}

private fun failure(error: String?) = when (error) {
    null, "nothing" -> t("Nothing got through")
    "keys" -> t("Couldn't get keys from Cloudflare")
    else -> t("Something stopped the scan")
}

@Composable
private fun Told(said: Triple<String, String, String>, wide: Dp, failed: Boolean) {
    val scheme = MaterialTheme.colorScheme
    val quiet = MaterialTheme.typography.titleSmall
    val (words, number, unit) = said
    if (number.isEmpty()) return Text(words, Modifier.padding(horizontal = 18.dp), textAlign = TextAlign.Center, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
    val size = if (wide < 300.dp) 48.sp else 68.sp
    Column(Modifier.semantics(mergeDescendants = true) {}, horizontalAlignment = Alignment.CenterHorizontally) {
        if (!failed) Text(words.substringBefore('\n').ifEmpty { " " }, color = scheme.onSurfaceVariant, style = quiet, maxLines = 1, softWrap = false)
        Row(horizontalArrangement = Arrangement.spacedBy(5.dp)) {
            Text(number, Modifier.alignByBaseline(), if (failed) scheme.error else scheme.onSurface, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.displayLarge.copy(fontSize = size, lineHeight = size * 1.08f).tabular, maxLines = 1, softWrap = false)
            if (unit.isNotEmpty()) Text(unit, Modifier.alignByBaseline(), scheme.onSurfaceVariant, style = MaterialTheme.typography.titleMedium, maxLines = 1, softWrap = false)
        }
        if (!failed) Text(words.substringAfter('\n', "").ifEmpty { " " }, color = scheme.onSurfaceVariant, style = quiet, maxLines = 1, softWrap = false)
    }
}

@Composable
private fun Modifier.disc() = if (!LocalInk.current.dark) raised(CircleShape) else background(Brush.verticalGradient(listOf(Color(0x24FFFFFF), Color(0x0AFFFFFF))), CircleShape)

@Composable
private fun Protocol(lane: WarpLane, first: Boolean, out: Boolean, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    val name = wayName(lane.lane)
    val seen by animateFloatAsState(if (out) .5f else 1f, tween(300), label = "seen")
    val value = lane.bestMs?.let { ms(it) }
    val ink by animateColorAsState(if (first) chosenInk() else scheme.onSurface, tween(300), label = "ink")
    Column(
        modifier.graphicsLayer { alpha = seen }.then(if (first) Modifier.chosen(RoundedCornerShape(26.dp)) else Modifier).heightIn(min = 60.dp).padding(horizontal = 6.dp, vertical = 8.dp)
            .clearAndSetSemantics { contentDescription = "$name, " + (value ?: t("{n} tried", "n" to lane.tries.size)) },
        Arrangement.Center, Alignment.CenterHorizontally,
    ) {
        Text(name, color = if (first) ink else scheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium, maxLines = 1, softWrap = false)
        if (value != null) Figure(value, MaterialTheme.typography.titleMedium.tabular, ink)
    }
}

private const val PIECES = 72
private const val QUARTER = PIECES / 4
private const val WAVE = 1100L

/** The ring is drawn in a square of this size, whatever size it gets on the screen. */
private const val FIELD = 344f

/** The pieces of the ring: how far each one stands out, how fast that changes and how much of its colour it has. */
private class Pieces {
    val out = FloatArray(PIECES)
    val speed = FloatArray(PIECES)
    val lit = FloatArray(PIECES)
    val swell = FloatArray(PIECES)
    val waves = ArrayDeque<Pair<Float, Long>>()
    val seen = mutableMapOf<String, Int>()
    var ended = 0L
    var last = 0L
    var moving = false

    fun apart(i: Int, at: Float) = abs(i - at).let { min(it, PIECES - it) }

    fun clear() {
        swell.fill(0f)
        waves.clear()
        seen.clear()
    }

    /** An answer lifts the ring in the third of its protocol, higher for a lower ping, and sends a ripple both ways. */
    fun hear(lanes: List<WarpLane>, now: Long) {
        for ((n, code) in listOf("wireguard", "http2", "http3").withIndex()) {
            val lane = lanes.firstOrNull { it.lane == code } ?: continue
            for (i in (seen[code] ?: 0) until lane.tries.size) if (lane.tries[i]) {
                val at = (n * PIECES / 3 + 3 + i % 30 * .62f) % PIECES
                val high = 9 + 9 * ((200 - (lane.bestMs ?: 200)) / 140f).coerceIn(0f, 1f)
                for (p in swell.indices) apart(p, at).let { d -> swell[p] = maxOf(swell[p], high * exp(-d * d / 5)) }
                if (moving) waves += at to now
            }
            seen[code] = lane.tries.size
        }
    }

    fun move(now: Long, step: Int, full: Float, failed: Boolean, still: Boolean) {
        val dt = if (last == 0L) 0f else ((now - last) / 1000f).coerceIn(0f, .034f)
        last = now
        waves.removeAll { now - it.second > WAVE }
        if (step == 3) for (i in swell.indices) swell[i] *= 1 - dt * 1.6f
        val s = now % 1_000_000 / 1000f
        for (i in 0 until PIECES) {
            val aim = (full - i).coerceIn(0f, 1f)
            var rise = if (failed) -5f else swell[i]
            if (!still && !failed) {
                for ((at, since) in waves) {
                    val u = (now - since) / 1000f
                    val d = apart(i, at) - u * 26
                    rise += 7 * exp(-d * d / 7) * (1 - u / (WAVE / 1000f))
                }
                if (step < 0) rise += 1.6f + 1.6f * sin(s * 1.1f - i * 2 * PI.toFloat() / QUARTER)
                if (step in 0..3) (full - i).let { if (it > -.5f && it < 4) rise += 3.5f * exp(-(it - 1) * (it - 1) / 2.5f) }
                if (step == 2) rise += swell[i] * .22f * sin(s * 6.7f - i * .5f)
                if (step == 3 && i < full) rise += 2.6f * sin(s * 10.5f - i * .55f).coerceAtLeast(0f)
            }
            if (moving) {
                lit[i] += (aim - lit[i]) * min(1f, dt * 10)
                speed[i] += ((rise - out[i]) * 260 - speed[i] * 22) * dt
                out[i] += speed[i] * dt
            } else {
                lit[i] = aim
                out[i] = rise
            }
        }
    }
}

private fun blend(a: Color, b: Color, k: Float) = Color(a.red + (b.red - a.red) * k, a.green + (b.green - a.green) * k, a.blue + (b.blue - a.blue) * k)

private fun fall(top: Long, foot: Long) = Brush.verticalGradient(listOf(Color(top), Color(foot)), -140f, 140f)

private class RingInk(dark: Boolean) {
    val from = if (dark) Color(0xFF96F6E6) else Color(0xFF26B29E)
    val to = if (dark) Color(0xFF2FA897) else Color(0xFF006254)
    val rest = if (dark) Color(0xFF2B3A3B) else Color(0xFFFAFDFC)
    val bad = if (dark) Color(0xFF7A4A44) else Color(0xFFD6968E)
    val foot = if (dark) Color(0xFF001210) else Color(0xFF00322B)
    val shade = if (dark) .4f else .22f
    val lift = if (dark) .34f else .5f
    val bed = if (dark) fall(0x6B000000, 0x0DFFFFFF) else fall(0x240B3D36, 0x0A0B3D36)
    val brim = if (dark) fall(0x80000000, 0x2EFFFFFF) else fall(0x260B3D36, 0xFFFFFFFF)
    val edge = if (dark) fall(0xFF2FA594, 0xFF1B6F63) else fall(0xFF0A6B5D, 0xFF003E36)
    val tube = if (dark) fall(0xFFA5F7EA, 0xFF36A797) else fall(0xFF2CB7A3, 0xFF04685B)
    val gloss = if (dark) .06f else .045f
}

@Composable
private fun Ring(step: Int, usual: List<Long>, began: Long, lanes: List<WarpLane>, failed: Boolean) {
    val still by Prefs.reduceMotion.collectAsState()
    val dark = LocalInk.current.dark
    val ink = remember(dark) { RingInk(dark) }
    val pieces = remember { Pieces() }
    val now = remember { mutableLongStateOf(System.currentTimeMillis()) }
    val before = remember { intArrayOf(step) }
    SideEffect {
        if (step != before[0]) {
            // The ring closes in front of the user only when they saw it fill.
            if (step == 4) pieces.ended = now.longValue
            before[0] = step
        }
        if (step < 1 || step == 4) pieces.clear() else pieces.hear(lanes, now.longValue)
    }
    LaunchedEffect(step, still, failed) {
        if (still) return@LaunchedEffect
        val from = System.currentTimeMillis()
        try {
            // A ring that has nothing more to tell isn't drawn again.
            while ((step != 4 && !failed) || now.longValue - from < 2400) withInfiniteAnimationFrameMillis {
                pieces.moving = true
                now.longValue = System.currentTimeMillis()
            }
        } finally {
            pieces.moving = false
        }
    }
    if (still) secondsSince(began).let { now.longValue = began + it * 1000 }
    Canvas(Modifier.fillMaxSize()) {
        val at = now.longValue
        val part = if (step in 0..3) WarpPace.part(usual[step], (at - began).coerceAtLeast(0)) else 0f
        pieces.move(at, step, if (step == 4) PIECES.toFloat() else if (step < 0) 0f else (step + part) * QUARTER, failed, still)
        val closed = if (step != 4) 0f else if (still || pieces.ended == 0L) 9f else (at - pieces.ended) / 1000f
        withTransform({
            scale(size.width / FIELD, size.width / FIELD, Offset.Zero)
            translate(FIELD / 2, FIELD / 2)
        }) {
            drawCircle(ink.bed, 124f, Offset.Zero, style = Stroke(36f))
            drawCircle(ink.brim, 142f, Offset.Zero, style = Stroke(1f))
            if (step != 4 || closed < .9f) drawPieces(pieces, ink, failed, if (step == 4) closed else 0f)
            if (step == 4) drawClosed(ink, closed)
        }
    }
}

private fun DrawScope.drawPieces(pieces: Pieces, ink: RingInk, failed: Boolean, closed: Float) {
    for (i in 0 until PIECES) {
        val left = if (closed > 0) 1 - ((closed - .12f - i * .007f) * 5).coerceIn(0f, 1f) else 1f
        if (left <= 0) continue
        val turn = ((-90 + i / QUARTER * 90 + 3.6f + i % QUARTER * (82.8f / (QUARTER - 1))) * PI / 180).toFloat()
        val x = cos(turn)
        val y = sin(turn)
        val lit = pieces.lit[i]
        val body = blend(if (failed) ink.bad else ink.rest, blend(ink.from, ink.to, i / PIECES.toFloat()), lit)
        val inner = 113.5f - pieces.out[i].coerceAtLeast(0f) * .12f
        val outer = 134.5f + pieces.out[i]
        fun line(color: Color, a: Float, b: Float, wide: Float, dx: Float = 0f, dy: Float = 0f) =
            drawLine(color, Offset(x * a + dx, y * a + dy), Offset(x * b + dx, y * b + dy), wide, StrokeCap.Round)
        line(blend(body, ink.foot, ink.shade).copy(alpha = left), inner, outer, 7.6f, 0f, 1.1f)
        line(body.copy(alpha = left), inner, outer, 6.7f)
        val light = ink.lift * (.35f + .65f * lit) * left
        val across = 1.3f * abs(y)
        val along = 1.3f * abs(x)
        line(Color.White.copy(alpha = light * .4f), inner + 1, outer - 1, 3.6f, -across * .5f, -along * .5f)
        line(Color.White.copy(alpha = light * (.4f + .3f * (1 - y))), inner + 2, outer - 2, 1.6f, -across, -along)
    }
}

/** One smooth ring, [since] seconds after the search ended. It closes from the top, and a light goes round it once. */
private fun DrawScope.drawClosed(ink: RingInk, since: Float) {
    val k = ((since - .1f) / .55f).coerceIn(0f, 1f)
    if (k == 0f) return
    val round = 360 * (1 - (1 - k) * (1 - k) * (1 - k))
    fun arc(brush: Brush, radius: Float, wide: Float, from: Float, turn: Float, cap: StrokeCap = StrokeCap.Round) =
        drawArc(brush, from, turn, false, Offset(-radius, -radius), Size(radius * 2, radius * 2), style = Stroke(wide, cap = cap))
    withTransform({ (1 + .045f * sin(min(1f, since / .9f) * PI.toFloat())).let { scale(it, it, Offset.Zero) } }) {
        val cap = if (k < 1) StrokeCap.Round else StrokeCap.Butt
        arc(ink.edge, 124f, 31f, -90f, round, cap)
        arc(ink.tube, 124f, 29f, -90f, round, cap)
        if (k == 1f) {
            val top = SolidColor(Color.White.copy(alpha = ink.gloss))
            val low = SolidColor(Color.White.copy(alpha = ink.gloss * .65f))
            val shade = SolidColor(Color(0xFF001E1A).copy(alpha = .038f))
            for (j in 0..6) {
                arc(top, 131 - j * .25f, 13 - j * 1.7f, -167f + j * 2, 154f - j * 4)
                arc(low, 117 + j * .2f, 10 - j * 1.3f, 18f + j * 2.3f, 144f - j * 4.6f)
                arc(shade, 132 - j * .2f, 11 - j * 1.4f, 14f + j * 2.3f, 152f - j * 4.6f)
            }
            val pass = (since - .9f) / 1.1f
            if (pass > 0 && pass < 1) {
                val light = SolidColor(Color.White.copy(alpha = .07f * sin(pass * PI.toFloat())))
                for (j in 0..7) (19.5f * (1 - j / 8f)).let { arc(light, 124f, 27 - j * 1.5f, -90 + 360 * pass - it, it * 2) }
            }
        }
    }
    if (since < 1) drawCircle(ink.to.copy(alpha = .6f * (1 - since)), 142 + 24 * since, Offset.Zero, style = Stroke(2.5f * (1 - since)))
}
