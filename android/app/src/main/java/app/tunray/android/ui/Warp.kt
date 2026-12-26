// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.WarpLane
import app.tunray.android.engine.WarpScan
import app.tunray.android.iso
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
                    if (scan?.stage == "failed") Text(t("Nothing got through on this network. Try again later, or on another network."), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                    if (found) Text(t("Found {n} that work", "n" to scan.found.size), style = MaterialTheme.typography.bodyMedium, color = LocalSignal.current.goText)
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
    StepBar(step)
    if (scan.lanes.any { it.tries.isNotEmpty() }) {
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) { scan.lanes.forEach { Lane(it) } }
    }
    OutlinedButton(cancel, Modifier.fillMaxWidth().heightIn(min = 48.dp), shape = RoundedCornerShape(14.dp), border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)) {
        Glyph(R.drawable.ic_x_mark)
        Spacer(Modifier.width(8.dp))
        Text(t("Cancel"))
    }
}

/** Four steps; the current one fills with a moving light. */
@Composable
private fun StepBar(step: Int) {
    val reduce by Prefs.reduceMotion.collectAsState()
    val done = MaterialTheme.colorScheme.primary
    val track = MaterialTheme.colorScheme.outlineVariant
    // Read while drawing, so the light moves without recomposing anything.
    val sweep = if (reduce) null else rememberInfiniteTransition(label = "bar").animateFloat(0f, 1f, infiniteRepeatable(tween(1300, easing = LinearEasing)), label = "sweep")
    Canvas(Modifier.fillMaxWidth().height(6.dp)) {
        val gap = 4.dp.toPx()
        val w = (size.width - gap * 3) / 4
        val r = CornerRadius(size.height / 2)
        for (i in 0 until 4) {
            val x = if (layoutDirection == androidx.compose.ui.unit.LayoutDirection.Rtl) size.width - (i + 1) * w - i * gap else i * (w + gap)
            drawRoundRect(track, Offset(x, 0f), Size(w, size.height), r)
            if (i < step) {
                drawRoundRect(done, Offset(x, 0f), Size(w, size.height), r)
            } else if (i == step) {
                // The step in progress: a light that runs along it.
                val head = w * (sweep?.value ?: .5f)
                val len = w * .45f
                val a = (head - len).coerceAtLeast(0f)
                val from = if (layoutDirection == androidx.compose.ui.unit.LayoutDirection.Rtl) x + w - head else x + a
                drawRoundRect(done.copy(alpha = .35f), Offset(x, 0f), Size(w, size.height), r)
                drawRoundRect(done, Offset(from, 0f), Size(head - a, size.height), r)
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Lane(lane: WarpLane) {
    if (lane.tries.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(
                when (lane.lane) {
                    "wireguard" -> "WireGuard"
                    "http2" -> iso("MASQUE · HTTP/2")
                    else -> iso("MASQUE · HTTP/3")
                },
                Modifier.weight(1f), textAlign = readingSide(), style = MaterialTheme.typography.bodyMedium,
            )
            val ok = lane.tries.count { it }
            Text(
                if (lane.bestMs != null) iso("${lane.bestMs} ms") else t("{n} tried", "n" to lane.tries.size),
                style = MaterialTheme.typography.bodySmall.tabular,
                color = if (ok > 0) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        val go = MaterialTheme.colorScheme.primary
        val miss = MaterialTheme.colorScheme.outline.copy(alpha = .55f)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            lane.tries.forEachIndexed { i, answered ->
                key(i) {
                    // Each try pops in as its answer arrives.
                    AnimatedVisibility(remember { MutableTransitionState(false).apply { targetState = true } }, enter = scaleIn(tween(220, easing = Ease)) + fadeIn(tween(160))) {
                        Box(Modifier.size(8.dp).clip(CircleShape).background(if (answered) go else miss))
                    }
                }
            }
        }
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
