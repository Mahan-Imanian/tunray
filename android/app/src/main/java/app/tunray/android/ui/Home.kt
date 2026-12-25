// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.animation.togetherWith
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.fadeOut
import androidx.compose.animation.fadeIn
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.background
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
import app.tunray.android.Pick
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Status
import app.tunray.android.byDelay
import app.tunray.android.bytes
import app.tunray.android.clock
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Outcome
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Speeds
import app.tunray.android.iso
import app.tunray.android.speed
import app.tunray.android.t
import app.tunray.android.unbroken
import app.tunray.android.usable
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
        // On a phone or a narrow tablet the title lines up with the column below it.
        Row(Modifier.fillMaxWidth().then(if (wide) Modifier else Modifier.wrapContentWidth().widthIn(max = 560.dp).fillMaxWidth()).heightIn(min = 64.dp).padding(start = if (wide) 32.dp else 20.dp, end = if (wide) 20.dp else 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            // The rail shows the logo unless it's short on room.
            val win = LocalWindowInfo.current.containerDpSize
            if (win.width < 600.dp || win.height < 480.dp) Mark()
            Text("TunRay", Modifier.weight(1f), textAlign = readingSide(), style = MaterialTheme.typography.titleLarge)
            IconAction(R.drawable.ic_plus, t("Add servers")) { model.adding = true }
        }
        if (wide) {
            Row(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 32.dp), Arrangement.spacedBy(40.dp)) {
                val left = rememberScrollState()
                val right = rememberScrollState()
                // The button stays pinned under its column, so a landscape phone always shows it.
                Column(Modifier.weight(1f).fillMaxHeight()) {
                    Column(Modifier.weight(1f).fadeEnd(left).verticalScroll(left).padding(vertical = 16.dp)) {
                        Hero(model, h, if (LocalWindowInfo.current.containerDpSize.height < 480.dp) 124.dp else 220.dp)
                        if (h.s.servers.isNotEmpty()) TrafficWhenOn(h, Modifier.padding(top = 20.dp))
                        SpeedWhenOn(model, h, Modifier.padding(top = 12.dp))
                    }
                    Controls(model, h, wide, Modifier.padding(bottom = 12.dp))
                }
                Column(
                    Modifier.weight(1f).fillMaxHeight().fadeEnd(right).verticalScroll(right).padding(vertical = 16.dp),
                    Arrangement.spacedBy(12.dp),
                ) {
                    Details(model, h, wide)
                    Quick(model, h)
                }
            }
        } else {
            Column(Modifier.weight(1f).align(Alignment.CenterHorizontally).widthIn(max = 560.dp).fillMaxWidth()) {
                val scroll = rememberScrollState()
                Column(Modifier.weight(1f).fadeEnd(scroll).verticalScroll(scroll).padding(horizontal = 16.dp), Arrangement.spacedBy(12.dp)) {
                    Hero(model, h, orbSize(), Modifier.padding(horizontal = 4.dp, vertical = if (short()) 4.dp else 8.dp))
                    Details(model, h, wide)
                }
                Controls(model, h, wide, Modifier.padding(16.dp, if (short()) 8.dp else 12.dp))
            }
        }
    }
}

/** The orb with the status under it. Without servers there's nothing to connect, so the plain headline stays. */
@Composable
private fun Hero(model: AppModel, h: HomeState, size: Dp, modifier: Modifier = Modifier) {
    // A new install has nothing to connect yet, so the way to add servers leads instead.
    if (h.s.servers.isEmpty() && h.status == Status.Off) return
    val go = h.status == Status.Off || h.status == Status.Blocked
    // Only a connection made just now is celebrated, not one Home finds again on return.
    val since = h.s.conn.since
    val fresh = since?.takeIf { h.status == Status.On && it != model.celebrated && System.currentTimeMillis() - it < 5_000 }
    // The glow and the bloom reach past the orb, so the scrolling column leaves them room above it.
    val orb: @Composable (Dp, Modifier) -> Unit = { d, m -> Orb(h.status, d, actionName(h.status), { if (go) model.connect() else model.onDisconnect() }, m.padding(top = d * .28f), fresh) { model.celebrated = it } }
    if (size < 130.dp) {
        // Short screens put the orb beside the words, so the status isn't pushed under the button.
        Row(modifier.fillMaxWidth(), Arrangement.spacedBy(20.dp), Alignment.CenterVertically) {
            orb(96.dp, Modifier.padding(start = 8.dp, bottom = 8.dp))
            Headline(model, h, Modifier.weight(1f))
        }
        return
    }
    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) {
        orb(size, Modifier)
        Headline(model, h, center = true)
    }
}

@Composable
private fun Headline(model: AppModel, h: HomeState, modifier: Modifier = Modifier, center: Boolean = false) {
    val dot by animateColorAsState(nodeColor(h.status), tween(250, easing = Ease), label = "dot")
    val side = if (center) Alignment.CenterHorizontally else Alignment.Start
    Column(modifier.then(if (center) Modifier.fillMaxWidth() else Modifier), Arrangement.spacedBy(6.dp), side) {
        Row(Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            if (!center) Canvas(Modifier.size(grown(12.dp))) { drawCircle(dot) }
            val style = if (center) MaterialTheme.typography.headlineLarge.copy(fontWeight = FontWeight.SemiBold) else MaterialTheme.typography.displaySmall
            AnimatedContent(
                statusName(h.status), Modifier.weight(1f, fill = false), label = "status",
                transitionSpec = { (fadeIn(tween(220, 60)) + slideInVertically(tween(320, easing = Ease)) { it / 3 }) togetherWith fadeOut(tween(120)) },
            ) { name ->
                Text(
                    name, Modifier.semantics { heading() }, style = style, maxLines = 1, softWrap = false,
                    textAlign = if (center) TextAlign.Center else null,
                    autoSize = TextAutoSize.StepBased(12.sp, style.fontSize),
                )
            }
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
        // The card below says it in full.
        if (note != null && model.problem != null) return@Column
        if (note != null) Text(note, style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = if (center) TextAlign.Center else null)
        else if (since != null) Clock(since)
        if (center && h.status == Status.On && !largeText() && LocalWindowInfo.current.containerDpSize.height <= 880.dp) Rates(h)
        // Which server is in use stays on the first screen, and a tap leads to the others.
        val server = h.s.servers.firstOrNull { it.id == h.s.conn.liveId }
        if (h.status == Status.On && server != null) {
            val press = remember { MutableInteractionSource() }
            Row(
                Modifier.padding(top = 6.dp).squish(press).clip(RoundedCornerShape(50)).background(MaterialTheme.colorScheme.surfaceContainerHigh)
                    .clickable(press, null, role = Role.Button, onClickLabel = t("Servers")) { model.open(Tab.Servers) }.heightIn(min = 40.dp).padding(start = 14.dp, end = 8.dp),
                Arrangement.spacedBy(4.dp), Alignment.CenterVertically,
            ) {
                Text(unbroken(server.name), Modifier.widthIn(max = 220.dp), style = MaterialTheme.typography.labelLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Glyph(R.drawable.ic_chevron_right_mini, size = 18.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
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
    Text(t("for {time}", "time" to iso(clock(now - since))), style = MaterialTheme.typography.bodyLarge.tabular, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
private fun Details(model: AppModel, h: HomeState, wide: Boolean) {
    val problem = model.problem
    if (h.broken != null) {
        Problem(Message(t("The engine behind the connection didn't start."), t("Try again, or restart TunRay if it keeps failing."), h.broken))
    } else if (problem != null && h.status != Status.On) {
        // Where room is short the card keeps its first sentence, so the route below still shows.
        Problem(if (largeText()) problem.copy(body = firstSentence(problem.body)) else problem) { model.problem = null }
    }
    // At large text the way out follows the message, or it would sit far below it.
    if (h.status == Status.Blocked && !wide && largeText()) LetOut(model)
    if (h.s.servers.isEmpty()) {
        Start(model, h.s)
        return
    }
    // The speed test is what people check most once connected, so it comes first.
    if (!wide) SpeedWhenOn(model, h)
    Route(model, h)
    if (!wide) TrafficWhenOn(h)
    // A tall portrait screen has room the speeds alone would leave empty.
    if (!wide && LocalWindowInfo.current.containerDpSize.height > 880.dp) Quick(model, h)
}

@Composable
private fun firstSentence(text: String?): String? {
    if (text == null) return null
    val end = Regex("""[.!?。！？](?=\s|$)""").find(text) ?: return text
    return text.substring(0, end.range.last + 1)
}

@Composable
private fun SpeedWhenOn(model: AppModel, h: HomeState, modifier: Modifier = Modifier) =
    AnimatedVisibility(h.status == Status.On, modifier) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            SpeedPanel(model, h)
            // WARP users change their address often, so it sits with the speed test.
            if (h.s.servers.firstOrNull { it.id == h.s.conn.liveId }?.warp != null) Panel {
                SettingRow(t("New IP address"), note = t("Reconnects to WARP for another address"), icon = R.drawable.ic_arrow_path, trailing = {}) { model.newWarpIp() }
            }
        }
    }

@Composable
private fun TrafficWhenOn(h: HomeState, modifier: Modifier = Modifier) =
    AnimatedVisibility(h.status == Status.On || h.status == Status.Reconnecting, modifier) { Traffic(h) }

/** The quickest servers, on screens with room for them. */
@Composable
private fun Quick(model: AppModel, h: HomeState) {
    val live = if (h.status == Status.Off) null else h.s.conn.liveId ?: h.s.conn.targetId
    val best = h.s.servers.filter { it.id != live && it.real?.ok == true }.usable().byDelay().take(3)
    if (best.isEmpty()) return
    Panel {
        Text(t("Fastest servers"), Modifier.padding(20.dp, 14.dp, 20.dp, 6.dp).semantics { heading() }, MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.titleSmall)
        best.forEachIndexed { i, server ->
            if (i > 0) Line(20.dp)
            Row(
                Modifier.fillMaxWidth().clickable(role = Role.Button) { model.pick(Pick(server.group, server.id)) }.heightIn(min = 56.dp).padding(horizontal = 20.dp, vertical = 8.dp),
                Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
            ) {
                Text(unbroken(server.name), Modifier.weight(1f), textAlign = readingSide(), style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Delay(server.real)
            }
        }
    }
}

/** The first screen of a new install: the two ways to get servers. */
@Composable
private fun Start(model: AppModel, s: Snapshot) = Panel {
    Column(Modifier.padding(20.dp), Arrangement.spacedBy(12.dp)) {
        Text(t("Bring your servers"), Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineSmall.copy(fontWeight = FontWeight.SemiBold))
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

/** This device, the server and the internet as stops on one line. The line fills as each part is proven to work. */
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
            t("This device"), networkName(h.link), top = null, bottom = first,
            node = if (h.link == Link.None) LocalSignal.current.warn else if (h.status == Status.Off || h.status == Status.Blocked) rest else nodeColor(h.status),
        )
        Stop(
            label = if (shown != null) groupName(shown.group) else if (pick.group.isEmpty()) t("All groups") else groupName(pick.group),
            value = shown?.name?.let(::unbroken) ?: t("Fastest server"),
            top = first, bottom = second, node = if (up || busy) nodeColor(h.status) else rest,
            strong = true, whole = shown != null, hint = t("Change server"), onClick = { model.open(Tab.Servers) },
        ) {
            val window = LocalWindowInfo.current.containerDpSize
            val roomy = window.width >= 350.dp && window.height >= 480.dp
            val ms = if (up) s.health.lastOrNull()?.ms ?: s.conn.verifiedMs else null
            if (ms != null) Delay(Outcome("ok", ms), signal = roomy) else if (shown?.real != null && !busy) Delay(shown.real, signal = roomy)
        }
        val exit = s.conn.exit
        Stop(
            t("Internet"),
            when {
                up && exit != null -> listOfNotNull(
                    exit.country?.let { Locale.Builder().setRegion(it).build().getDisplayCountry(I18n.locale) }, iso(exit.ip),
                ).joinToString(if (largeText()) "\n" else " · ")
                up -> t("Through your server")
                h.status == Status.Blocked -> t("Blocked")
                h.status == Status.Off -> t("Directly, without a server")
                else -> t("Waiting")
            },
            top = second, bottom = null, node = if (up || h.status == Status.Blocked) nodeColor(h.status) else rest,
        )
    }
}

@Composable
private fun nodeColor(status: Status) = when (status) {
    Status.On -> MaterialTheme.colorScheme.primary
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
    // A server name: at large text it shrinks to fit one line rather than break inside a word.
    whole: Boolean = false,
    hint: String? = null,
    onClick: (() -> Unit)? = null,
    trailing: @Composable () -> Unit = {},
) {
    val large = largeText()
    Row(
        Modifier.fillMaxWidth().then(if (onClick != null) Modifier.clickable(onClickLabel = hint, role = Role.Button, onClick = onClick) else Modifier)
            .height(IntrinsicSize.Min).heightIn(min = if (short()) 52.dp else 64.dp).padding(start = 20.dp, end = 16.dp),
        Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
    ) {
        Track(top, bottom, node)
        Column(Modifier.weight(1f).padding(vertical = if (short()) 5.dp else 10.dp), Arrangement.spacedBy(1.dp)) {
            Text(label, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                value, style = if (strong) MaterialTheme.typography.titleMedium else MaterialTheme.typography.bodyLarge,
                // A word too long for the line ends in an ellipsis rather than breaking in the middle.
                maxLines = if (large && whole) 1 else 2, overflow = TextOverflow.Ellipsis, textAlign = readingSide(),
                autoSize = if (large && whole) TextAutoSize.StepBased(12.sp, (if (strong) MaterialTheme.typography.titleMedium else MaterialTheme.typography.bodyLarge).fontSize) else null,
            )
            if (large) trailing()
        }
        if (!large) trailing()
        if (onClick != null) Glyph(R.drawable.ic_chevron_right_mini, size = 20.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
private fun Track(top: Leg?, bottom: Leg?, node: Color) {
    val go = MaterialTheme.colorScheme.primary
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
    Canvas(Modifier.width(grown(12.dp) + 2.dp).fillMaxHeight()) {
        val x = size.width / 2
        val mid = size.height / 2
        val r = size.width / 2 - 1.dp.toPx()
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

/** The speeds in one line, so they show above the fold. */
@Composable
private fun Rates(h: HomeState) = Row(Modifier.semantics(mergeDescendants = true) {}, Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
    for ((icon, value) in listOf(R.drawable.ic_arrow_down_micro to h.speeds.down, R.drawable.ic_arrow_up_micro to h.speeds.up)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Glyph(icon, size = 16.dp, tint = MaterialTheme.colorScheme.primary)
            Text(iso(speed(value)), style = MaterialTheme.typography.titleSmall.tabular)
        }
    }
}

@Composable
private fun Traffic(h: HomeState) = Panel {
    Column(Modifier.padding(16.dp, 14.dp), Arrangement.spacedBy(12.dp)) {
        val rates: @Composable (Modifier) -> Unit = {
            Rate(R.drawable.ic_arrow_down_micro, t("Download@traffic"), h.speeds.down, h.s.conn.traffic?.down, it)
            Rate(R.drawable.ic_arrow_up_micro, t("Upload"), h.speeds.up, h.s.conn.traffic?.up, it)
        }
        if (largeText()) rates(Modifier.fillMaxWidth()) else Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp)) { rates(Modifier.weight(1f)) }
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
private fun Controls(model: AppModel, h: HomeState, wide: Boolean, modifier: Modifier = Modifier) {
    if (h.s.servers.isEmpty() && h.status == Status.Off) return
    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        val go = h.status == Status.Off || h.status == Status.Blocked
        val scheme = MaterialTheme.colorScheme
        val container by animateColorAsState(if (go) scheme.primary else scheme.surfaceContainerHighest, tween(200, easing = Ease), label = "button")
        val content by animateColorAsState(if (go) scheme.onPrimary else scheme.onSurface, tween(200, easing = Ease), label = "label")
        val press = remember { MutableInteractionSource() }
        Button(
            { if (go) model.connect() else model.onDisconnect() },
            Modifier.fillMaxWidth().squish(press).heightIn(min = if (short()) 56.dp else 68.dp),
            shape = RoundedCornerShape(22.dp), colors = ButtonDefaults.buttonColors(container, content), interactionSource = press,
        ) {
            Glyph(if (h.status == Status.Connecting) R.drawable.ic_x_mark_solid else R.drawable.ic_power_mini, size = 24.dp)
            Spacer(Modifier.width(12.dp))
            Text(
                actionName(h.status),
                Modifier.weight(1f, fill = false), style = MaterialTheme.typography.titleLarge, maxLines = 1, softWrap = false,
                autoSize = TextAutoSize.StepBased(10.sp, MaterialTheme.typography.titleLarge.fontSize),
            )
        }
        if (h.status == Status.Blocked && (wide || !largeText())) LetOut(model)
    }
}

@Composable
private fun LetOut(model: AppModel) = QuietButton(t("Disconnect and let traffic out"), Modifier.fillMaxWidth()) { model.onDisconnect() }

fun actionName(status: Status) = when (status) {
    Status.Off -> t("Connect")
    Status.Blocked -> t("Connect again")
    Status.Connecting -> t("Cancel")
    Status.On, Status.Reconnecting -> t("Disconnect")
}

/** The orb gives up height first, so the route and speeds stay in view. */
@Composable
private fun orbSize(): Dp {
    val tall = LocalWindowInfo.current.containerDpSize.height
    return when {
        tall < 600.dp -> 120.dp
        tall < 760.dp -> 152.dp
        else -> 184.dp
    }
}

/** A small phone, where every row has to give up some air. */
@Composable
private fun short() = LocalWindowInfo.current.containerDpSize.height < 600.dp
