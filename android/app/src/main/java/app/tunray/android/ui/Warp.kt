// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tunray.android.Pick
import app.tunray.android.R
import app.tunray.android.WarpSteps
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.WarpScan
import app.tunray.android.iso
import app.tunray.android.ms
import app.tunray.android.t
import kotlinx.coroutines.delay

/** Looks for a WARP connection that works here, shows every try as it happens, and adds what it finds. [byHand] is the other way to set it up. */
@Composable
fun WarpButton(model: AppModel, s: Snapshot, modifier: Modifier = Modifier, byHand: (() -> Unit)? = null, onDone: (() -> Unit)? = null) {
    val last = s.warpScan?.takeIf { !it.background }
    // One that ended before this was opened is old news.
    val old = rememberSaveable { if (last?.running == false) last.startedAt else 0L }
    val scan = last?.takeIf { it.startedAt != old }
    val times by Engine.warpTimes.collectAsState()
    val feel = rememberFeel()
    val open = scan?.lanes.orEmpty().sumOf { l -> l.tries.count { it } }
    val felt = remember { intArrayOf(open) }
    LaunchedEffect(open) {
        if (open > felt[0]) feel.step()
        felt[0] = open
    }
    val ran = remember { booleanArrayOf(false) }
    LaunchedEffect(scan?.stage) {
        if (ran[0] && scan?.stage == "done") feel.done()
        ran[0] = scan?.running == true
    }
    fun search() = model.run { Engine.request("scan_warp") }
    Column(modifier, Arrangement.spacedBy(12.dp)) {
        WarpBoard(scan, times = times, small = byHand == null)
        AnimatedContent(
            if (scan?.running == true) "run" else scan?.stage.orEmpty(), label = "warp",
            transitionSpec = { (fadeIn(tween(200, 80)) togetherWith fadeOut(tween(100))) using SizeTransform(false) { _, _ -> tween(260, easing = Ease) } },
        ) { stage ->
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val found = scan?.found.orEmpty().filter { f -> s.servers.any { it.id == f.id } }
                fun use(id: String) {
                    val server = s.servers.firstOrNull { it.id == id } ?: return
                    onDone?.invoke()
                    model.open(Tab.Home)
                    model.use(Pick(server.group, server.id))
                }
                when {
                    stage == "run" -> QuietButton(t("Cancel"), Modifier.fillMaxWidth(), R.drawable.ic_x_mark) { model.run { Engine.request("cancel_warp_scan") } }
                    stage == "done" && found.isNotEmpty() -> Duo(Half(R.drawable.ic_power, t("Connect")) { use(found.first().id) }, Half(R.drawable.ic_arrow_path, t("Search again")) { search() })
                    else -> {
                        if (stage == "failed") scan?.let { stopped(it, s.servers.any { o -> o.warp == null }) }?.let { Prose(it, Modifier.padding(4.dp).semantics { liveRegion = LiveRegionMode.Polite }, MaterialTheme.colorScheme.error) }
                        val again = stage == "failed"
                        if (byHand != null) Duo(
                            Half(if (again) R.drawable.ic_arrow_path else R.drawable.ic_magnifying_glass, if (again) t("Try again") else t("Scan"), if (again) t("Try again") else t("Scan automatically")) { search() },
                            Half(R.drawable.ic_adjustments_vertical, t("By hand"), t("Set it up by hand"), onClick = byHand),
                        ) else MainButton(if (again) t("Try again") else t("Scan automatically"), Modifier.fillMaxWidth(), icon = R.drawable.ic_magnifying_glass) { search() }
                    }
                }
            }
        }
    }
}

private fun noKeys(others: Boolean) =
    if (others) t("WARP needs keys from Cloudflare, and this network blocks that step or your internet is down. Connect to one of your servers first, then try again.")
    else t("WARP needs keys from Cloudflare, and this network blocks that step or your internet is down. Set WARP up once on another network, such as a phone hotspot. TunRay keeps the keys, so it can look again here.")

/** What ended a search before it was through. Null when it tried everything. */
internal fun stopped(scan: WarpScan, servers: Boolean): String? = when {
    scan.error == null || scan.error == "nothing" -> null
    scan.error == "keys" -> noKeys(servers)
    "integrity check" in scan.error -> t("The Xray engine failed its integrity check.") + " " + t("Install TunRay again from its GitHub page.")
    else -> t(scan.error)
}

internal fun stageName(stage: String) = when (stage) {
    "keys" -> t("Getting keys")
    "search" -> t("Searching")
    "confirm" -> t("Checking the best")
    else -> t("Testing data")
}

/** The search on Home, while its panel is closed or while it stands in for a WARP server that didn't connect. */
@Composable
internal fun Searching(scan: WarpScan) {
    val rescue = scan.background && scan.repair != null
    val title = if (rescue) t("Finding another way into WARP") else t("Looking for a WARP connection")
    val note = if (rescue) t("TunRay connects by itself when it finds one.") else scan.best?.bestMs?.let { t("Fastest now") + ": " + iso(ms(it)) } ?: stageName(scan.stage)
    Row(Modifier.fillMaxWidth().heightIn(min = SLOT).padding(16.dp, 12.dp).semantics(mergeDescendants = true) {}, Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
        val scheme = MaterialTheme.colorScheme
        val turn = round(1100, true)
        val part by animateFloatAsState((WarpSteps.indexOf(scan.stage).coerceAtLeast(0) + if (scan.best != null) .75f else .35f) / WarpSteps.size, tween(600, easing = Ease), label = "part")
        Box(Modifier.size(52.dp).drawBehind {
            val wide = 3.dp.toPx()
            val box = Size(size.width - wide, size.height - wide)
            drawArc(scheme.outlineVariant, 0f, 360f, false, Offset(wide / 2, wide / 2), box, style = Stroke(wide))
            drawArc(scheme.primary, -90f + (turn?.value ?: 0f), 360 * part, false, Offset(wide / 2, wide / 2), box, style = Stroke(wide, cap = StrokeCap.Round))
        }, Alignment.Center) { Glyph(R.drawable.ic_cloud, tint = scheme.primary) }
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.titleSmall)
            Prose(note, color = scheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
        }
    }
}

/** Says how a search ended when its panel was closed meanwhile. */
@Composable
internal fun TellWarp(model: AppModel) {
    val s by Engine.state.collectAsState()
    val scan = s.warpScan?.takeIf { !it.background }
    val ran = remember { booleanArrayOf(false) }
    LaunchedEffect(scan?.stage) {
        if (ran[0] && !model.adding) when (scan?.stage) {
            "done" -> scan.found.firstOrNull()?.let { best ->
                model.say(Note(t("WARP is ready"), iso(wayName(best.lane) + ", " + ms(best.ms)), Tone.Good, act = t("Connect")) {
                    Engine.state.value.servers.firstOrNull { it.id == best.id }?.let { model.use(Pick(it.group, it.id)) }
                })
            }
            "failed" -> model.say(Note(t("No WARP connection found"), stopped(scan, s.servers.any { it.warp == null }) ?: t("Nothing got through on this network. Try again later, or on another network."), Tone.Bad))
        }
        ran[0] = scan?.running == true
    }
}

internal fun wayName(lane: String) = when (lane) {
    "wireguard" -> "WireGuard"
    "http2" -> "HTTP/2"
    else -> "HTTP/3"
}

/** Seconds since [since], counted while it's shown. */
@Composable
internal fun secondsSince(since: Long): Long {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(since) {
        while (true) {
            now = System.currentTimeMillis()
            delay(1000 - now % 1000)
        }
    }
    return if (since <= 0) 0 else ((now - since) / 1000).coerceAtLeast(0)
}
