// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableLongStateOf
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
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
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
import app.tunray.android.Pick
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.digits
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.WarpLane
import app.tunray.android.engine.WarpScan
import app.tunray.android.iso
import app.tunray.android.ms
import app.tunray.android.speed
import app.tunray.android.t
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.cos
import kotlinx.coroutines.delay

private val Order = listOf("keys", "search", "confirm", "upload")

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
                WarpProgress(scan, onDone != null) { model.run { Engine.request("cancel_warp_scan") } }
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    val found = scan?.stage == "done" && scan.found.isNotEmpty()
                    if (found && onDone != null) {
                        MainButton(t("Done"), Modifier.fillMaxWidth()) { onDone() }
                        QuietButton(t("Search again"), Modifier.fillMaxWidth(), R.drawable.ic_arrow_path) { model.run { Engine.request("scan_warp") } }
                    } else {
                        QuietButton(if (scan?.stage == "failed") t("Try again") else t("Find a WARP connection"), Modifier.fillMaxWidth(), R.drawable.ic_cloud) {
                            model.run { Engine.request("scan_warp") }
                        }
                    }
                    if (scan?.stage == "failed") Prose(if (scan.error == "keys") noKeys(s.servers.any { it.warp == null }) else t("Nothing got through on this network. Try again later, or on another network."), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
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
                    if (found) Prose(t("Found {n} that work", "n" to scan.found.size), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.primary)
                }
            }
        }
    }
}

@Composable
private fun WarpProgress(scan: WarpScan, onSheet: Boolean, cancel: () -> Unit) = Column(
    Modifier.fillMaxWidth().padding(vertical = 4.dp),
    Arrangement.spacedBy(14.dp),
) {
    val feel = rememberFeel()
    val open = scan.lanes.count { it.bestMs != null }
    val felt = remember { intArrayOf(open) }
    LaunchedEffect(open) {
        if (open > felt[0]) feel.step()
        felt[0] = open
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        AnimatedContent(
            stageName(scan.stage), Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, label = "stage",
            transitionSpec = { fadeIn(tween(200, 60)) togetherWith fadeOut(tween(100)) },
        ) { Text(it, style = MaterialTheme.typography.titleMedium) }
        Elapsed(scan.startedAt)
    }
    Ways(scan)
    val since = secondsSince(scan.startedAt)
    AnimatedContent(news(scan, since), label = "news", transitionSpec = { (fadeIn(tween(260, 90)) togetherWith fadeOut(tween(120))) using SizeTransform(false) { _, _ -> tween(260, easing = Ease) } }) {
        // Room for two lines, so the steps below stay where they are.
        val room = with(LocalDensity.current) { MaterialTheme.typography.bodyMedium.lineHeight.toDp() * 2 }
        Prose(it, Modifier.fillMaxWidth().heightIn(min = room), MaterialTheme.colorScheme.onSurfaceVariant)
    }
    Steps(scan)
    if (onSheet) Prose(t("You can close this. The search goes on, and Home shows it."), Modifier.fillMaxWidth(), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
    QuietButton(t("Cancel"), Modifier.fillMaxWidth(), R.drawable.ic_x_mark, onClick = cancel)
}

private fun noKeys(others: Boolean) =
    if (others) t("WARP needs keys from Cloudflare, and this network blocks that step or your internet is down. Connect to one of your servers first, then try again.")
    else t("WARP needs keys from Cloudflare, and this network blocks that step or your internet is down. Set WARP up once on another network, such as a phone hotspot. TunRay keeps the keys, so it can look again here.")

private fun stageName(stage: String) = when (stage) {
    "keys" -> t("Getting keys from Cloudflare…")
    "search" -> t("Trying ways to reach WARP…")
    "confirm" -> t("Checking the best ones…")
    else -> t("Making sure it carries data…")
}

/** What the search has learned so far, in a sentence. It says only what happened. */
internal fun news(scan: WarpScan, seconds: Long): String {
    val best = scan.best
    return when (scan.stage) {
        "keys" -> if (seconds < 4) t("These let your phone in without an account.") else t("Cloudflare is slow to answer, so TunRay is asking in other ways too.")
        "search" -> if (best != null) t("{way} works here. Looking for a faster one.", "way" to iso(wayName(best.lane)))
        else if (scan.tried < 60) t("TunRay tries different addresses, ports and kinds of connection at once.")
        else t("Nothing got through yet, so TunRay keeps changing the address and the port.")
        "confirm" -> if (best?.bestMs != null) t("The best one answers in {ms}. Making sure it stays that way.", "ms" to iso(ms(best.bestMs))) else t("Making sure they answer every time.")
        else -> t("Last step. Only a connection that carries data is kept.")
    }
}

/** The four steps, with what each one came to. */
@Composable
private fun Steps(scan: WarpScan) {
    val scheme = MaterialTheme.colorScheme
    val at = Order.indexOf(scan.stage).coerceAtLeast(0)
    val turn = round(1100, true)
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        for ((i, name) in listOf(t("Keys from Cloudflare"), t("Ways into WARP"), t("The best ones checked"), t("Data gets through")).withIndex()) {
            val tone by animateColorAsState(if (i < at) scheme.onSurface else if (i == at) scheme.primary else scheme.onSurfaceVariant.copy(alpha = .7f), tween(250), label = "step")
            val done by animateFloatAsState(if (i < at) 1f else 0f, spring(.6f, 420f), label = "step done")
            val result = when {
                i == 1 && scan.tried > 0 -> t("{ok} of {n} answered", "ok" to digits(scan.lanes.sumOf { l -> l.tries.count { it } }), "n" to digits(scan.tried))
                i == 2 && at > 2 -> scan.best?.bestMs?.let { iso(ms(it)) }
                else -> null
            }
            Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}, Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Box(Modifier.size(20.dp), Alignment.Center) {
                    Canvas(Modifier.fillMaxSize()) {
                        val ring = Stroke(2.dp.toPx(), cap = StrokeCap.Round)
                        val r = size.minDimension / 2 - 1.dp.toPx()
                        drawCircle(scheme.outlineVariant, r, style = ring)
                        if (i == at) drawArc(scheme.primary, turn?.value ?: 0f, 110f, false, Offset(center.x - r, center.y - r), Size(2 * r, 2 * r), style = ring)
                        if (done > 0f) drawCircle(scheme.primary, size.minDimension / 2 * done.coerceAtMost(1.15f))
                    }
                    if (i < at) Glyph(R.drawable.ic_check_micro, size = 14.dp, tint = scheme.onPrimary)
                }
                Text(name, Modifier.weight(1f), tone, style = if (i == at) MaterialTheme.typography.titleSmall else MaterialTheme.typography.bodyMedium)
                if (result != null) Text(result, color = scheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium.tabular, maxLines = 1, softWrap = false)
            }
        }
    }
}

/** The search on Home, while its panel is closed or while it stands in for a WARP server that didn't connect. */
@Composable
internal fun Searching(scan: WarpScan) {
    val since = secondsSince(scan.startedAt)
    val rescue = scan.background && scan.repair != null
    val title = if (rescue) t("Finding another way into WARP") else t("Looking for a WARP connection")
    // What comes of the wait goes first.
    val note = if (rescue && scan.tried < 12) t("TunRay connects by itself when it finds one.") else news(scan, since)
    Row(Modifier.fillMaxWidth().heightIn(min = SLOT).padding(16.dp, 12.dp).semantics(mergeDescendants = true) {}, Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
        val scheme = MaterialTheme.colorScheme
        val turn = round(1100, true)
        val part by animateFloatAsState((Order.indexOf(scan.stage).coerceAtLeast(0) + if (scan.best != null) .75f else .35f) / Order.size, tween(600, easing = Ease), label = "part")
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
            "failed" -> model.say(Note(t("No WARP connection found"), t("Nothing got through on this network. Try again later, or on another network."), Tone.Bad))
        }
        ran[0] = scan?.running == true
    }
}

private val LANE = 40.dp

/** The search as a race: the best answer so far, and a row for each kind of WARP connection with a tick for every address tried. The fastest is on top. */
@Composable
private fun Ways(scan: WarpScan) {
    val scheme = MaterialTheme.colorScheme
    val still by Prefs.reduceMotion.collectAsState()
    val lanes = scan.lanes.take(3)
    val best = scan.best
    val late = scan.stage == "confirm" || scan.stage == "upload"
    val order = lanes.sortedBy { it.bestMs ?: Int.MAX_VALUE }.map { it.lane }
    val density = LocalDensity.current
    val beat = pulse(1400, 0)
    val from = TransformOrigin(if (LocalLayoutDirection.current == LayoutDirection.Rtl) 1f else 0f, .5f)
    CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(1.3f))) {
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(scheme.surfaceContainer).padding(16.dp, 14.dp, 16.dp, 10.dp), Arrangement.spacedBy(8.dp)) {
            val label = if (best == null) t("Addresses tried") else t("Fastest now")
            val value = if (best?.bestMs != null) iso(ms(best.bestMs)) else digits(scan.tried)
            Row(Modifier.fillMaxWidth().clearAndSetSemantics { contentDescription = "$label, $value" }, verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(label, color = scheme.onSurfaceVariant, style = MaterialTheme.typography.labelLarge)
                    AnimatedContent(best != null, label = "best", transitionSpec = { (fadeIn(tween(220, 60)) + scaleIn(tween(260, 60, Ease), .9f, from)) togetherWith fadeOut(tween(100)) }) { found ->
                        CompositionLocalProvider(LocalContentColor provides if (found) scheme.primary else scheme.onSurface) {
                            Text(if (found) iso(ms(best?.bestMs ?: 0)) else digits(scan.tried), style = MaterialTheme.typography.displaySmall.tabular, maxLines = 1, softWrap = false)
                        }
                    }
                }
                Bars(best?.bestMs, beat = beat.takeIf { best == null }, width = 44.dp)
            }
            Box(Modifier.fillMaxWidth().height(LANE * lanes.size)) {
                for (lane in lanes) key(lane.lane) {
                    val place by animateFloatAsState(order.indexOf(lane.lane).toFloat(), if (still) snap() else spring(.85f, 260f), label = "place")
                    LaneRow(lane, lane.lane == best?.lane, late, beat, Modifier.graphicsLayer { translationY = place * LANE.toPx() })
                }
            }
        }
    }
}

@Composable
private fun LaneRow(lane: WarpLane, first: Boolean, late: Boolean, beat: State<Float>?, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    val still by Prefs.reduceMotion.collectAsState()
    val out = late && !first
    val seen by animateFloatAsState(if (out) .4f else 1f, tween(300), label = "seen")
    val ink by animateColorAsState(if (first) scheme.onSurface else scheme.onSurfaceVariant, tween(250), label = "ink")
    val count = animateFloatAsState(lane.tries.size.toFloat(), if (still) snap() else tween(320, easing = Ease), label = "count")
    val name = wayName(lane.lane)
    val value = if (lane.bestMs != null) iso(ms(lane.bestMs)) else null
    Row(modifier.fillMaxWidth().height(LANE).graphicsLayer { alpha = seen }.clearAndSetSemantics { contentDescription = "$name, " + (value ?: t("{n} tried", "n" to lane.tries.size)) }, Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        val bold = if (first) FontWeight.SemiBold else FontWeight.Medium
        Text(iso(name), Modifier.width(grown(80.dp)), ink, style = MaterialTheme.typography.bodyMedium, fontWeight = bold, maxLines = 1, softWrap = false)
        Tape(lane.tries, count, beat.takeIf { !out }, late, Modifier.weight(1f).height(24.dp))
        Text(value ?: "–", Modifier.widthIn(min = grown(60.dp)), if (first) scheme.primary else scheme.onSurfaceVariant, textAlign = TextAlign.End, style = MaterialTheme.typography.labelLarge.tabular, fontWeight = bold, maxLines = 1, softWrap = false)
    }
}

/** A tick for every try: tall when it answered, short when not. The next one beats, and once there is no room the oldest leave. */
@Composable
private fun Tape(tries: List<Boolean>, count: State<Float>, beat: State<Float>?, late: Boolean, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    Canvas(modifier) {
        val step = 6.dp.toPx()
        val wide = 3.dp.toPx()
        val room = ((size.width - wide) / step).toInt()
        val n = count.value
        val gone = (n - room + 1).coerceAtLeast(0f)
        val rtl = layoutDirection == LayoutDirection.Rtl
        fun tick(slot: Float, high: Float, color: Color) {
            val x = slot * step
            if (x < -wide || x > size.width - wide / 2) return
            drawRoundRect(color, Offset(if (rtl) size.width - x - wide else x, (size.height - high) / 2), Size(wide, high), CornerRadius(wide / 2))
        }
        val wave = beat?.value?.let { (1 - cos(2 * PI.toFloat() * it)) / 2 } ?: .5f
        for (i in gone.toInt()..gone.toInt() + room) {
            val slot = i - gone
            val edge = if (gone > 0) (slot + 1).coerceIn(0f, 1f) else 1f
            val up = (n - i).coerceIn(0f, 1f)
            val ok = tries.getOrNull(i)
            when {
                ok == null || up == 0f -> if (!late && i == ceil(n).toInt() && beat != null) tick(slot, wide + 7.dp.toPx() * wave, scheme.primary.copy(alpha = .35f + .5f * wave)) else tick(slot, wide, scheme.outline.copy(alpha = .35f))
                ok -> {
                    // While the best ones are checked, a light runs along what answered.
                    val lit = if (late && beat != null) 1 - (abs(beat.value * (room + 8) - 4 - slot) / 4).coerceAtMost(1f) else 0f
                    tick(slot, wide + (size.height - wide) * up, lerp(scheme.primary, scheme.onSurface, lit * .6f).copy(alpha = edge))
                }
                else -> tick(slot, wide + 5.dp.toPx() * up, scheme.onSurfaceVariant.copy(alpha = .55f * edge))
            }
        }
    }
}

private fun wayName(lane: String) = when (lane) {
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

@Composable
private fun Elapsed(since: Long) {
    if (since <= 0) return
    val s = secondsSince(since)
    Text(iso("%d:%02d".format(s / 60, s % 60)), style = MaterialTheme.typography.bodyMedium.tabular, color = MaterialTheme.colorScheme.onSurfaceVariant)
}
