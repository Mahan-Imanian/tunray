// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.ui.unit.sp
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tunray.android.App
import app.tunray.android.I18n
import app.tunray.android.Message
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Status
import app.tunray.android.bytes
import app.tunray.android.clock
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Outcome
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Speeds
import app.tunray.android.iso
import app.tunray.android.speed
import app.tunray.android.t
import app.tunray.android.vpn.Link
import app.tunray.android.vpn.NetworkWatch
import app.tunray.android.vpn.Tunnel
import java.util.Locale
import kotlinx.coroutines.delay

/** Everything Home shows, so tests can render it without an engine. */
data class HomeState(
    val s: Snapshot,
    val status: Status,
    val link: Link,
    val broken: String? = null,
    val speeds: Speeds = Speeds(),
    val history: List<Long> = emptyList(),
)

@Composable
fun HomeScreen(model: AppModel, wide: Boolean) {
    val s by Engine.state.collectAsState()
    val status by Tunnel.status.collectAsState()
    val link by NetworkWatch.link.collectAsState()
    val broken by App.broken.collectAsState()
    val speeds by Engine.speeds.collectAsState()
    val history by Engine.downHistory.collectAsState()
    HomeContent(model, wide, HomeState(s, status, link, broken, speeds, history))
}

@Composable
fun HomeContent(model: AppModel, wide: Boolean, h: HomeState) {
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().heightIn(min = 64.dp).padding(start = 20.dp, end = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            if (!wide) Mark()
            Text("TunRay", Modifier.weight(1f), style = MaterialTheme.typography.titleLarge)
            IconAction(R.drawable.ic_plus, t("Add servers")) { model.adding = true }
        }
        if (wide) {
            Row(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 32.dp), Arrangement.spacedBy(40.dp)) {
                Column(Modifier.weight(1f).fillMaxHeight(), Arrangement.Center) {
                    Headline(h)
                    Spacer(Modifier.height(28.dp))
                    Controls(model, h)
                }
                Column(
                    Modifier.weight(1f).fillMaxHeight().verticalScroll(rememberScrollState()).padding(vertical = 16.dp),
                    Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
                ) { Details(model, h) }
            }
        } else {
            Column(Modifier.weight(1f).align(Alignment.CenterHorizontally).widthIn(max = 560.dp).fillMaxWidth()) {
                Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), Arrangement.spacedBy(12.dp)) {
                    Headline(h, Modifier.padding(horizontal = 4.dp, vertical = 12.dp))
                    Details(model, h)
                    Spacer(Modifier.height(4.dp))
                }
                Controls(model, h, Modifier.padding(16.dp, 12.dp))
            }
        }
    }
}

@Composable
private fun Headline(h: HomeState, modifier: Modifier = Modifier) {
    val dot by animateColorAsState(nodeColor(h.status), tween(250, easing = Ease), label = "dot")
    Column(modifier, Arrangement.spacedBy(6.dp)) {
        Row(Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Canvas(Modifier.size(12.dp)) { drawCircle(dot) }
            val style = MaterialTheme.typography.displaySmall
            Text(
                statusName(h.status), Modifier.weight(1f, fill = false).semantics { heading() }, style = style, maxLines = 1, softWrap = false,
                autoSize = TextAutoSize.StepBased(20.sp, style.fontSize),
            )
        }
        val group = h.s.servers.firstOrNull { it.id == h.s.conn.liveId }?.group.orEmpty()
        val since = h.s.conn.since
        val note = when (h.status) {
            Status.Off -> if (h.s.servers.isEmpty()) t("Add your servers to start") else t("Apps use your internet directly")
            Status.Connecting -> if (h.link == Link.None) t("Waiting for the internet to come back") else if (h.s.conn.targetId == null) t("Finding the fastest server") else t("Checking that the server answers")
            Status.On -> null
            Status.Reconnecting -> when {
                h.link == Link.None -> t("Waiting for the internet to come back")
                group.isNotEmpty() -> t("Trying every server in {name}", "name" to iso(groupName(group)))
                else -> t("Trying your other servers")
            }
            Status.Blocked -> t("The connection ended, and apps are kept off the internet")
        }
        if (note != null) Text(note, style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
        else if (since != null) Clock(since)
    }
}

fun statusName(status: Status) = when (status) {
    Status.Off -> t("Disconnected")
    Status.Connecting -> t("Connecting")
    Status.On -> t("Connected")
    Status.Reconnecting -> t("Reconnecting")
    Status.Blocked -> t("Traffic is blocked")
}

@Composable
private fun Clock(since: Long) {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(since) {
        while (true) {
            now = System.currentTimeMillis()
            delay(1000 - now % 1000)
        }
    }
    Text(t("for {time}", "time" to clock(now - since)), style = MaterialTheme.typography.bodyLarge.tabular, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
private fun Details(model: AppModel, h: HomeState) {
    val problem = model.problem
    if (h.broken != null) {
        Problem(Message(t("The engine behind the connection didn't start."), t("Try again, or restart TunRay if it keeps failing."), h.broken))
    } else if (problem != null && h.status != Status.On) {
        Problem(problem) { model.problem = null }
    }
    if (h.s.servers.isEmpty()) {
        Start(model, h.s)
        return
    }
    Route(model, h)
    AnimatedVisibility(h.status == Status.On || h.status == Status.Reconnecting) { Traffic(h) }
}

/** The first screen of a new install: the two ways to get servers. */
@Composable
private fun Start(model: AppModel, s: Snapshot) = Panel {
    Column(Modifier.padding(20.dp), Arrangement.spacedBy(12.dp)) {
        Text(t("Bring your servers"), style = MaterialTheme.typography.titleLarge)
        Text(
            t("Paste a subscription or links from your provider, or scan a QR code."),
            style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        MainButton(t("Add servers"), Modifier.fillMaxWidth(), R.drawable.ic_plus) { model.adding = true }
    }
    Line()
    Column(Modifier.padding(20.dp), Arrangement.spacedBy(12.dp)) {
        Text(t("No servers?"), style = MaterialTheme.typography.titleMedium)
        Text(
            t("TunRay can look for a free Cloudflare WARP connection that works on this network."),
            style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        WarpButton(model, s, Modifier.fillMaxWidth())
    }
}

/** This phone, the server and the internet as stops on one line. The line fills as each part is proven to work. */
@Composable
private fun Route(model: AppModel, h: HomeState) = Panel {
    val pick by Prefs.pick.collectAsState()
    val s = h.s
    val up = h.status == Status.On
    val busy = h.status == Status.Connecting || h.status == Status.Reconnecting
    val inUse = if (h.status == Status.Off) null else s.conn.liveId ?: s.conn.targetId
    val shown = s.servers.firstOrNull { it.id == (inUse ?: pick.server) }
    val rest = LocalSignal.current.rest
    val first = if (up) Leg.Live else if (busy) Leg.Moving else Leg.Rest
    val second = if (up) Leg.Live else Leg.Rest
    Column(Modifier.padding(vertical = 6.dp)) {
        Stop(
            t("This phone"), networkName(h.link), top = null, bottom = first,
            node = if (h.link == Link.None) LocalSignal.current.warn else if (h.status == Status.Off) rest else nodeColor(h.status),
        )
        Stop(
            label = if (shown != null) groupName(shown.group) else if (pick.group.isEmpty()) t("All groups") else groupName(pick.group),
            value = shown?.name ?: t("Fastest server"),
            top = first, bottom = second, node = if (up || busy) nodeColor(h.status) else rest,
            strong = true, hint = t("Change server"), onClick = { model.open(Tab.Servers) },
        ) {
            val ms = if (up) s.health.lastOrNull()?.ms ?: s.conn.verifiedMs else null
            if (ms != null) Delay(Outcome("ok", ms)) else if (shown?.real != null && !busy) Delay(shown.real)
        }
        val exit = s.conn.exit
        Stop(
            t("Internet"),
            when {
                up && exit != null -> listOfNotNull(
                    exit.country?.let { Locale.Builder().setRegion(it).build().getDisplayCountry(I18n.locale) }, iso(exit.ip),
                ).joinToString(" · ")
                up -> t("through your server")
                h.status == Status.Blocked -> t("blocked")
                h.status == Status.Off -> t("directly, without a server")
                else -> t("waiting")
            },
            top = second, bottom = null, node = if (up) nodeColor(h.status) else rest,
        )
    }
}

@Composable
private fun nodeColor(status: Status) = when (status) {
    Status.On -> LocalSignal.current.go
    Status.Reconnecting, Status.Blocked -> LocalSignal.current.warn
    Status.Connecting -> MaterialTheme.colorScheme.primary
    Status.Off -> LocalSignal.current.rest
}

private enum class Leg { Rest, Moving, Live }

fun networkName(link: Link) = when (link) {
    Link.None -> t("No internet")
    Link.Wifi -> t("Wi-Fi")
    Link.Cellular -> t("Mobile data")
    Link.Ethernet -> t("Ethernet")
    Link.Other -> t("Connected network")
}

@Composable
private fun Stop(
    label: String,
    value: String,
    top: Leg?,
    bottom: Leg?,
    node: Color,
    strong: Boolean = false,
    hint: String? = null,
    onClick: (() -> Unit)? = null,
    trailing: @Composable () -> Unit = {},
) {
    Row(
        Modifier.fillMaxWidth().then(if (onClick != null) Modifier.clickable(onClickLabel = hint, role = Role.Button, onClick = onClick) else Modifier)
            .height(IntrinsicSize.Min).heightIn(min = 64.dp).padding(start = 20.dp, end = 16.dp),
        Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
    ) {
        Track(top, bottom, node)
        Column(Modifier.weight(1f).padding(vertical = 10.dp), Arrangement.spacedBy(1.dp)) {
            Text(label, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                value, style = if (strong) MaterialTheme.typography.titleMedium else MaterialTheme.typography.bodyLarge,
                maxLines = if (strong) 2 else 1, overflow = TextOverflow.Ellipsis,
            )
        }
        trailing()
        if (onClick != null) Glyph(R.drawable.ic_chevron_right, size = 18.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
private fun Track(top: Leg?, bottom: Leg?, node: Color) {
    val go = LocalSignal.current.go
    val rest = LocalSignal.current.rest
    val busy = MaterialTheme.colorScheme.primary
    val moving = top == Leg.Moving || bottom == Leg.Moving
    val reduce by Prefs.reduceMotion.collectAsState()
    val shift = if (moving && !reduce) {
        rememberInfiniteTransition(label = "track")
            .animateFloat(0f, 1f, infiniteRepeatable(tween(900, easing = LinearEasing), RepeatMode.Restart), label = "shift").value
    } else {
        0f
    }
    Canvas(Modifier.width(14.dp).fillMaxHeight()) {
        val x = size.width / 2
        val mid = size.height / 2
        val r = 6.dp.toPx()
        val gap = r + 4.dp.toPx()
        fun leg(kind: Leg, from: Float, to: Float) {
            val w = 3.dp.toPx()
            if (kind != Leg.Moving) {
                drawLine(if (kind == Leg.Live) go else rest, Offset(x, from), Offset(x, to), w)
                return
            }
            val step = 10.dp.toPx()
            var y = from + (shift - 1) * step
            while (y < to) {
                val a = maxOf(y, from)
                val b = minOf(y + step / 2, to)
                if (b > a) drawLine(busy, Offset(x, a), Offset(x, b), w, StrokeCap.Round)
                y += step
            }
        }
        if (top != null) leg(top, 0f, mid - gap)
        if (bottom != null) leg(bottom, mid + gap, size.height)
        drawCircle(node, r, Offset(x, mid))
    }
}

@Composable
private fun Traffic(h: HomeState) = Panel {
    Column(Modifier.padding(16.dp, 14.dp), Arrangement.spacedBy(12.dp)) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp)) {
            Rate(R.drawable.ic_arrow_down, t("Download@traffic"), h.speeds.down, h.s.conn.traffic?.down, Modifier.weight(1f))
            Rate(R.drawable.ic_arrow_up, t("Upload"), h.speeds.up, h.s.conn.traffic?.up, Modifier.weight(1f))
        }
        if (h.history.size > 2) Spark(h.history)
    }
}

@Composable
private fun Rate(icon: Int, label: String, now: Long, total: Long?, modifier: Modifier) = Column(
    modifier.semantics(mergeDescendants = true) {}, Arrangement.spacedBy(2.dp),
) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Glyph(icon, size = 16.dp, tint = MaterialTheme.colorScheme.primary)
        Text(label, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
    Text(iso(speed(now)), style = MaterialTheme.typography.titleLarge.tabular)
    Text(t("{size} in total", "size" to iso(bytes(total ?: 0))), style = MaterialTheme.typography.bodySmall.tabular, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
private fun Spark(points: List<Long>) {
    val color = MaterialTheme.colorScheme.primary
    Canvas(Modifier.fillMaxWidth().height(44.dp)) {
        val top = points.max().coerceAtLeast(10_000).toFloat()
        val step = size.width / 59
        val start = size.width - step * (points.size - 1)
        val pad = 2.dp.toPx()
        val line = Path()
        points.forEachIndexed { i, v ->
            val x = start + i * step
            val y = size.height - pad - (size.height - 2 * pad) * (v / top)
            if (i == 0) line.moveTo(x, y) else line.lineTo(x, y)
        }
        val area = Path().apply {
            addPath(line)
            lineTo(size.width, size.height)
            lineTo(start, size.height)
            close()
        }
        drawPath(area, Brush.verticalGradient(listOf(color.copy(alpha = .22f), Color.Transparent)))
        drawPath(line, color, style = Stroke(2.dp.toPx(), cap = StrokeCap.Round))
    }
}

/** The one big control, in reach of the thumb. */
@Composable
private fun Controls(model: AppModel, h: HomeState, modifier: Modifier = Modifier) {
    if (h.s.servers.isEmpty() && h.status == Status.Off) return
    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        val go = h.status == Status.Off || h.status == Status.Blocked
        val scheme = MaterialTheme.colorScheme
        val container by animateColorAsState(if (go) scheme.primary else scheme.surfaceContainerHighest, tween(200, easing = Ease), label = "button")
        val content by animateColorAsState(if (go) scheme.onPrimary else scheme.onSurface, tween(200, easing = Ease), label = "label")
        Button(
            { if (go) model.connect() else model.onDisconnect() },
            Modifier.fillMaxWidth().heightIn(min = 68.dp),
            shape = RoundedCornerShape(22.dp), colors = ButtonDefaults.buttonColors(container, content),
        ) {
            Glyph(if (h.status == Status.Connecting) R.drawable.ic_x else R.drawable.ic_power, size = 24.dp)
            Spacer(Modifier.width(12.dp))
            Text(
                when (h.status) {
                    Status.Off -> t("Connect")
                    Status.Blocked -> t("Connect again")
                    Status.Connecting -> t("Cancel")
                    Status.On, Status.Reconnecting -> t("Disconnect")
                },
                Modifier.weight(1f, fill = false), style = MaterialTheme.typography.titleLarge, maxLines = 1, softWrap = false,
                autoSize = TextAutoSize.StepBased(16.sp, MaterialTheme.typography.titleLarge.fontSize),
            )
        }
        if (h.status == Status.Blocked) QuietButton(t("Disconnect and let traffic out"), Modifier.fillMaxWidth()) { model.onDisconnect() }
    }
}
