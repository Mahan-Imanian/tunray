// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.tunray.android.Pick
import app.tunray.android.R
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.WarpLane
import app.tunray.android.engine.WarpScan
import app.tunray.android.iso
import app.tunray.android.ms
import app.tunray.android.speed
import app.tunray.android.t
import kotlinx.coroutines.delay

private val Steps = listOf("keys", "search", "confirm", "upload")

/** Looks for a WARP connection that works here, shows every try as it happens, and adds what it finds. */
@Composable
fun WarpButton(model: AppModel, s: Snapshot, modifier: Modifier = Modifier, onDone: (() -> Unit)? = null) {
    val scan = s.warpScan?.takeIf { !it.background }
    Column(modifier, Arrangement.spacedBy(10.dp)) {
        AnimatedContent(
            scan?.running == true, label = "warp",
            transitionSpec = { (fadeIn(tween(220, 80)) + expandVertically(tween(300, easing = Ease))) togetherWith (fadeOut(tween(120)) + shrinkVertically(tween(260, easing = Ease))) },
        ) { running ->
            if (running && scan != null) {
                WarpProgress(scan) { model.run { Engine.request("cancel_warp_scan") } }
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    val found = scan?.stage == "done" && scan.found.isNotEmpty()
                    if (found && onDone != null) {
                        MainButton(t("Done"), Modifier.fillMaxWidth()) { onDone() }
                        // What it found can always be searched for again, on this network or a better one.
                        QuietButton(t("Search again"), Modifier.fillMaxWidth(), R.drawable.ic_arrow_path) { model.run { Engine.request("scan_warp") } }
                    } else {
                        QuietButton(if (scan?.stage == "failed") t("Try again") else t("Find a WARP connection"), Modifier.fillMaxWidth(), R.drawable.ic_cloud) {
                            model.run { Engine.request("scan_warp") }
                        }
                    }
                    if (scan?.stage == "failed") Text(if (scan.error == "keys") noKeys(s.servers.any { it.warp == null }) else t("Nothing got through on this network. Try again later, or on another network."), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                    if (found && scan != null) Panel {
                        for (f in scan.found) {
                            val server = s.servers.firstOrNull { it.id == f.id } ?: continue
                            SettingRow(iso(wayName(f.lane)), note = listOfNotNull(iso(ms(f.ms)), f.upload?.let { t("{speed} up", "speed" to iso(speed(it))) }).joinToString(" · "), trailing = { Glyph(R.drawable.ic_power, tint = MaterialTheme.colorScheme.primary) }) {
                                onDone?.invoke()
                                model.open(Tab.Home)
                                model.use(Pick(server.group, server.id))
                            }
                        }
                    }
                    if (found) Text(t("Found {n} that work", "n" to scan.found.size), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.primary)
                }
            }
        }
    }
}

@Composable
private fun WarpProgress(scan: WarpScan, cancel: () -> Unit) = Column(
    Modifier.fillMaxWidth().padding(vertical = 4.dp),
    Arrangement.spacedBy(14.dp),
) {
    val step = Steps.indexOf(scan.stage).coerceAtLeast(0)
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        AnimatedContent(
            when (scan.stage) {
                "keys" -> t("Getting keys from Cloudflare…")
                "search" -> t("Trying ways to reach WARP…")
                "confirm" -> t("Checking the best ones…")
                else -> t("Making sure it carries data…")
            },
            Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, label = "stage",
            transitionSpec = { fadeIn(tween(200, 60)) togetherWith fadeOut(tween(100)) },
        ) { Text(it, style = MaterialTheme.typography.titleMedium) }
        Elapsed(scan.startedAt)
    }
    Ways(scan)
    StepBar(step)
    QuietButton(t("Cancel"), Modifier.fillMaxWidth(), R.drawable.ic_x_mark, onClick = cancel)
}

private fun noKeys(others: Boolean) =
    if (others) t("WARP needs keys from Cloudflare, and this network blocks that step or your internet is down. Connect to one of your servers first, then try again.")
    else t("WARP needs keys from Cloudflare, and this network blocks that step or your internet is down. Set WARP up once on another network, such as a phone hotspot. TunRay keeps the keys, so it can look again here.")

/** Four steps, the current one half lit. */
@Composable
private fun StepBar(step: Int) {
    val done = MaterialTheme.colorScheme.primary
    val track = MaterialTheme.colorScheme.outlineVariant
    Canvas(Modifier.fillMaxWidth().height(6.dp)) {
        val gap = 4.dp.toPx()
        val w = (size.width - gap * 3) / 4
        for (i in 0 until 4) {
            val at = if (layoutDirection == LayoutDirection.Rtl) 3 - i else i
            drawRoundRect(if (i < step) done else if (i == step) done.copy(alpha = .45f) else track, Offset(at * (w + gap), 0f), Size(w, size.height), CornerRadius(size.height / 2))
        }
    }
}

private val HIGH = 148.dp

/** The phone, Cloudflare, and a line for each kind of WARP connection. A light goes out along those without an answer, and an answer closes its line. */
@Composable
private fun Ways(scan: WarpScan) {
    val lanes = scan.lanes.take(3)
    val scheme = MaterialTheme.colorScheme
    val best = lanes.filter { it.bestMs != null }.minByOrNull { it.bestMs ?: 0 }?.lane
    val late = scan.stage == "confirm" || scan.stage == "upload"
    val run = pulse(1500, 700)
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val opens = List(3) { i -> animateFloatAsState(if (lanes.getOrNull(i)?.bestMs != null) 1f else 0f, tween(450, easing = Ease), label = "open") }
    val line = remember { Line() }
    Box(Modifier.fillMaxWidth().height(HIGH).clip(RoundedCornerShape(24.dp)).background(scheme.surfaceContainer)) {
        Canvas(Modifier.fillMaxSize()) {
            val near = 40.dp.toPx()
            val a = Offset(if (rtl) size.width - near else near, size.height / 2)
            val b = Offset(size.width - a.x, a.y)
            val dots = Stroke(1.5f.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 6.dp.toPx())), cap = StrokeCap.Round)
            for (i in 0 until lanes.size.coerceAtLeast(1)) {
                val lane = lanes.getOrNull(i)
                val lift = if (lanes.isEmpty()) 0f else (i - (lanes.size - 1) / 2f) * 44.dp.toPx() * 2
                line.set(a, b, Offset(size.width / 2, a.y + lift))
                val end = line.length
                val dim = if (late && lane?.lane != best) .3f else 1f
                drawPath(line.piece(0f, end), scheme.outline.copy(alpha = .5f * dim), style = dots)
                val open = opens[i].value
                if (open > 0) drawPath(line.piece(0f, end * open), scheme.primary.copy(alpha = dim), style = Stroke((if (lane?.lane == best) 3f else 2f).dp.toPx(), cap = StrokeCap.Round))
                val waits = if (late) lane?.lane == best else lane?.bestMs == null
                if (run != null && waits) comet(line, end * 1.3f * run.value, 0f, end, if (late) scheme.primaryContainer else scheme.primary)
            }
        }
        End(R.drawable.ic_device_phone_mobile, false, Modifier.align(Alignment.CenterStart).padding(start = 16.dp))
        End(R.drawable.ic_cloud, best != null, Modifier.align(Alignment.CenterEnd).padding(end = 16.dp))
        val density = LocalDensity.current
        CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(1.15f))) {
            lanes.forEachIndexed { i, lane ->
                WayName(lane, late && lane.lane != best, Modifier.align(Alignment.Center).offset(y = 44.dp * (i - (lanes.size - 1) / 2f)))
            }
        }
    }
}

@Composable
private fun End(icon: Int, lit: Boolean, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    val fill by animateColorAsState(if (lit) scheme.primary else scheme.surfaceContainerHighest, tween(300, easing = Ease), label = "end")
    Box(modifier.size(48.dp).clip(CircleShape).background(fill), Alignment.Center) { Glyph(icon, size = 24.dp, tint = if (lit) scheme.onPrimary else scheme.onSurface) }
}

private fun wayName(lane: String) = when (lane) {
    "wireguard" -> "WireGuard"
    "http2" -> "HTTP/2"
    else -> "HTTP/3"
}

/** A kind of connection with its best answer, or with how many tries it has had. */
@Composable
private fun WayName(lane: WarpLane, dim: Boolean, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    val ok = lane.bestMs != null
    val fill by animateColorAsState(if (ok) scheme.primaryContainer else scheme.surfaceContainerHighest, tween(250, easing = Ease), label = "way")
    val name = wayName(lane.lane)
    Row(modifier.clip(CircleShape).background(scheme.surfaceContainer).graphicsLayer { if (dim) alpha = .5f }.background(fill).height(32.dp).padding(horizontal = 12.dp).semantics(mergeDescendants = true) {}, Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        val color = if (ok) scheme.onPrimaryContainer else scheme.onSurfaceVariant
        Text(iso(name), color = color, style = MaterialTheme.typography.labelLarge, maxLines = 1, softWrap = false)
        if (lane.bestMs != null) Text(iso(ms(lane.bestMs)), color = color, style = MaterialTheme.typography.labelLarge.tabular, maxLines = 1, softWrap = false)
        else if (lane.tries.isNotEmpty()) Text(t("{n} tried", "n" to lane.tries.size), color = color, style = MaterialTheme.typography.labelMedium.tabular, maxLines = 1, softWrap = false)
    }
}

@Composable
private fun Elapsed(since: Long) {
    if (since <= 0) return
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(since) {
        while (true) {
            now = System.currentTimeMillis()
            delay(1000 - now % 1000)
        }
    }
    val s = ((now - since) / 1000).coerceAtLeast(0)
    Text(iso("%d:%02d".format(s / 60, s % 60)), style = MaterialTheme.typography.bodyMedium.tabular, color = MaterialTheme.colorScheme.onSurfaceVariant)
}
