// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import app.tunray.android.joined
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.foundation.horizontalScroll
import androidx.compose.ui.text.TextLayoutResult
import app.tunray.android.unit
import app.tunray.android.ms
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.semantics.text
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.unit.Density
import androidx.compose.ui.semantics.selected
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import app.tunray.android.App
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
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Speeds
import app.tunray.android.flagged
import app.tunray.android.inGroup
import app.tunray.android.iso
import app.tunray.android.mbps
import app.tunray.android.speed
import app.tunray.android.t
import app.tunray.android.unbroken
import app.tunray.android.usable
import app.tunray.android.vpn.Link
import app.tunray.android.vpn.NetworkWatch
import app.tunray.android.vpn.Tunnel
import kotlinx.coroutines.delay

/** Everything Home shows, so tests can render it without an engine. */
data class HomeState(
    val s: Snapshot,
    val status: Status,
    val link: Link,
    val broken: String? = null,
    val speeds: Speeds = Speeds(),
)

@Composable
fun HomeScreen(model: AppModel, wide: Boolean) {
    val s by Engine.state.collectAsState()
    val status by Tunnel.status.collectAsState()
    val link by NetworkWatch.link.collectAsState()
    val broken by App.broken.collectAsState()
    val speeds by Engine.speeds.collectAsState()
    HomeContent(model, wide, HomeState(s, status, link, broken, speeds))
}

/** The tunnel, with what the connection is doing written over its floor. */
@Composable
fun HomeContent(model: AppModel, wide: Boolean, h: HomeState) {
    Answer(model, h)
    BoxWithConstraints(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
        val room = LocalRoom.current
        val side = LocalLayoutDirection.current
        val low = maxHeight < 480.dp
        val list = wide && !low && h.s.servers.isNotEmpty()
        // A wide screen keeps the tunnel to one part, so its rings stay whole.
        val part = when {
            list -> maxWidth - 400.dp
            low -> maxWidth * .56f
            else -> maxWidth
        }
        val exit = if (low) maxHeight * .46f else maxHeight * if (list) .36f else .3f
        Box(Modifier.align(if (low) Alignment.TopEnd else Alignment.TopStart).width(part).fillMaxHeight()) {
            Scene(h.status, LocalGlass.current.dark, exit, Modifier.fillMaxSize())
            if (low || list) SideVeil(start = low)
        }
        val stuck = h.status == Status.Blocked || h.status == Status.Off && (model.problem != null || h.broken != null)
        val speed = model.speedShown && h.status == Status.On
        val half = Modifier.align(if (low) Alignment.TopEnd else Alignment.TopStart).width(part).fillMaxHeight()
        // The shade goes under the words and the figure over them, so neither is washed out.
        if (speed) SpeedShade(exit, half)
        if (speed && low) Box(half) { SpeedNumber(model, h, exit) }
        val start = room.calculateStartPadding(side)
        val end = room.calculateEndPadding(side)
        val gap = if (maxWidth < 340.dp) 16.dp else 24.dp
        Row(Modifier.fillMaxSize()) {
            Box(if (list) Modifier.width(part).fillMaxHeight() else Modifier.fillMaxSize()) {
                Column(Modifier.fillMaxSize()) {
                    // On its side a phone needs this height for what went wrong and the ways out of it.
                    if (!low || !stuck) Row(
                        Modifier.zIndex(1f).align(Alignment.CenterHorizontally).widthIn(max = if (low) Dp.Unspecified else 620.dp).fillMaxWidth().padding(start = start + gap, top = room.calculateTopPadding() + 4.dp, end = if (list) gap else end + 16.dp).heightIn(min = 48.dp),
                        Arrangement.spacedBy(9.dp), Alignment.CenterVertically,
                    ) {
                        Glyph(R.drawable.ic_mark, size = 26.dp)
                        Text("TunRay", Modifier.weight(1f), textAlign = readingSide(), style = MaterialTheme.typography.titleLarge.copy(fontSize = 18.sp))
                        if (!list) Round(R.drawable.ic_plus, t("Add servers"), 48.dp) { model.adding = true }
                    }
                    Foot(
                        model, h, low, list,
                        Modifier.weight(1f).then(if (low) Modifier.align(Alignment.Start).fillMaxWidth(LOW_PART) else Modifier.align(Alignment.CenterHorizontally).widthIn(max = 620.dp).fillMaxWidth()),
                        PaddingValues(start + gap, if (low && stuck) room.calculateTopPadding() + 12.dp else if (largeText()) 12.dp else 0.dp, if (low) 0.dp else if (list) gap else end + gap, room.calculateBottomPadding() + if (low) 14.dp else 20.dp),
                    )
                }
            }
            if (list) Nearby(model, h, Modifier.weight(1f).fillMaxHeight().padding(top = room.calculateTopPadding() + 12.dp, end = end + 16.dp, bottom = room.calculateBottomPadding() + 16.dp))
        }
        if (speed && !low) Box(half) { SpeedNumber(model, h, exit) }
    }
}

/** The phone answers a connection made just now with one tap of its own, not one Home finds again on return. */
@Composable
private fun Answer(model: AppModel, h: HomeState) {
    val haptics = LocalHapticFeedback.current
    val since = h.s.conn.since
    LaunchedEffect(since, h.status) {
        if (h.status != Status.On || since == null || since == model.celebrated) return@LaunchedEffect
        model.celebrated = since
        if (System.currentTimeMillis() - since < 5_000) haptics.performHapticFeedback(HapticFeedbackType.Confirm)
    }
}

/** The words and buttons at the foot of the tunnel. What doesn't fit scrolls, and the main button never does. */
@Composable
private fun Foot(model: AppModel, h: HomeState, low: Boolean, list: Boolean, modifier: Modifier, room: PaddingValues) {
    val ground = MaterialTheme.colorScheme.background
    var top by remember { mutableFloatStateOf(0f) }
    val scroll = rememberScrollState()
    Box(
        modifier.then(
            if (low) Modifier else Modifier.drawBehind {
                // The floor darkens just above the words, wherever they begin, across the whole width.
                val from = top - 110.dp.toPx()
                val wide = size.width * 3
                drawRect(
                    Brush.verticalGradient(0f to ground.copy(alpha = 0f), .4f to ground.copy(alpha = .72f), .56f to ground.copy(alpha = .95f), 1f to ground, startY = from, endY = top + 120.dp.toPx()),
                    Offset(-size.width, from), Size(wide, size.height - from),
                )
            },
        ),
        if (low) Alignment.Center else Alignment.BottomCenter,
    ) {
        Column(Modifier.fillMaxWidth().padding(room).onPlaced { top = it.positionInParent().y }) {
            Column(Modifier.weight(1f, fill = false).melt(scroll).verticalScroll(scroll)) { Words(model, h, low, list) }
            if (low && h.s.servers.isEmpty() && h.status == Status.Off && h.broken == null) QuickStart(model)
            Controls(model, h, Modifier.padding(top = if (low) 12.dp else 20.dp))
        }
    }
}

@Composable
private fun BoxScope.SideVeil(start: Boolean) {
    val ground = MaterialTheme.colorScheme.background
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val stops = arrayOf(0f to ground, .12f to ground.copy(alpha = .9f), 1f to ground.copy(alpha = 0f))
    val flip = start == rtl
    Box(
        Modifier.align(if (start) Alignment.CenterStart else Alignment.CenterEnd).fillMaxHeight().fillMaxWidth(if (start) .62f else .3f)
            .background(Brush.horizontalGradient(*if (flip) stops.map { (1 - it.first) to it.second }.reversed().toTypedArray() else stops)),
    )
}

@Composable
private fun Words(model: AppModel, h: HomeState, low: Boolean, list: Boolean) {
    if (h.s.servers.isEmpty() && h.status == Status.Off && h.broken == null) return Start(model, h.s, low)
    val pick by Prefs.pick.collectAsState()
    val settings by Engine.settings.collectAsState()
    val s = h.s
    val live = s.servers.firstOrNull { it.id == s.conn.liveId }
    val target = s.servers.firstOrNull { it.id == s.conn.targetId }
    val chosen = s.servers.firstOrNull { it.id == pick.server }
    val idle = h.status == Status.Off || h.status == Status.Blocked
    val problem = when {
        h.broken != null -> Message(t("The engine behind the connection didn't start."), t("Try again, or restart TunRay if it keeps failing."), h.broken)
        idle -> model.problem
        else -> null
    }
    State(h, problem != null)
    if (problem != null || h.status == Status.Blocked) {
        val said = problem ?: Message(t("The connection ended"), t("Your apps are kept off the internet while TunRay tries again."))
        Title(said.title, trouble = true, failed = true)
        // The buttons below say what to do, so a short screen keeps only what happened.
        val brief = brief()
        val body = if (brief) (if (canPass(model)) joined(firstSentence(said.body).orEmpty(), t("The button below turns on “Get past site filters”.")) else firstSentence(said.body)) else if (canPass(model)) joined(firstSentence(said.body).orEmpty(), t("TunRay can turn on “Get past site filters” and try again. If that fails, use another server or network.")) else said.body
        val why = if (low && largeText()) emptyList() else listOfNotNull(body, said.detail)
        for (text in why) Text(text, Modifier.padding(top = 6.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyLarge)
        if (h.broken == null && s.servers.isNotEmpty() && !brief) WaysOut(model, s, pick)
        return
    }
    if (model.speedShown && h.status == Status.On) {
        Title(if (model.speedTesting) t("Testing {name}", "name" to iso(flagged(live?.name.orEmpty()).second)) else unbroken(flagged(live?.name.orEmpty()).second), trouble = true)
        Text(if (model.speedTesting) t("Uses up to {mb} MB", "mb" to settings.number("speed_mb", 10)) else t("Download speed, tested just now"), Modifier.padding(top = 6.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyLarge)
        return
    }
    val shown = if (idle) chosen else live ?: target ?: chosen
    val (flag, name) = shown?.let { flagged(it.name) } ?: (null to t("Fastest server"))
    val press = remember { MutableInteractionSource() }
    Column(Modifier.fillMaxWidth().squish(press).clickable(press, null, onClickLabel = t("Change server"), role = Role.Button) { model.open(Tab.Servers) }) {
        Title(unbroken(name))
        Row(Modifier.padding(top = 4.dp), Arrangement.spacedBy(7.dp), Alignment.CenterVertically) {
            if (flag != null) Flag(flag, grown(20.dp))
            Text(
                under(h, shown, pick), Modifier.weight(1f, fill = false), MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.bodyLarge, maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = readingSide(),
            )
            Glyph(R.drawable.ic_chevron_right_mini, size = 18.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
    // One height for all of these keeps the name above in its place while a connection is made.
    val space = if (largeText() || low) 0.dp else if (LocalWindowInfo.current.containerDpSize.height < 700.dp) 78.dp else 94.dp
    AnimatedContent(h.status, Modifier.fillMaxWidth().heightIn(min = space), { fadeIn(tween(200, 60, Ease)) togetherWith fadeOut(tween(100)) using null }, label = "below") { status ->
        when (status) {
            Status.On -> Numbers(h, Modifier.padding(top = if (low) 12.dp else 22.dp))
            Status.Reconnecting -> Text(t("Apps using the VPN wait until it's back."), Modifier.padding(top = 10.dp), style = MaterialTheme.typography.bodyLarge)
            Status.Off -> if (!list) Picks(model, s, pick, Modifier.padding(top = if (low) 12.dp else 22.dp))
            else -> Unit
        }
    }
}

/** Too little height for more than the words and the buttons. */
@Composable
private fun brief() = LocalWindowInfo.current.containerDpSize.height < 700.dp || largeText()

private fun firstSentence(text: String?): String? {
    if (text == null) return null
    val end = Regex("""[.!?](?=\s|$)|[。！？]""").find(text) ?: return text
    return text.substring(0, end.range.last + 1)
}

/** Lets the foot of a scrolling column melt into the tunnel while there is more below it. */
private fun Modifier.melt(scroll: ScrollState) = graphicsLayer {
    compositingStrategy = if (scroll.maxValue in 1 until Int.MAX_VALUE) CompositingStrategy.Offscreen else CompositingStrategy.Auto
}.drawWithContent {
    drawContent()
    val h = 28.dp.toPx()
    val left = (scroll.maxValue - scroll.value).coerceIn(0, h.toInt()) / h
    if (left > 0 && scroll.maxValue < Int.MAX_VALUE) drawRect(Brush.verticalGradient(listOf(Color.Black, Color.Black.copy(alpha = 1 - left)), size.height - h, size.height), Offset(0f, size.height - h), Size(size.width, h), blendMode = BlendMode.DstIn)
}

/** The line under the server's name: where it belongs, or what is being waited for. */
@Composable
private fun under(h: HomeState, shown: Server?, pick: Pick): String {
    val s = h.s
    val waiting = t("Waiting for the internet to come back")
    val testing = s.testing?.takeIf { !it.background && it.kind == "real" && it.total > 1 }
    return when (h.status) {
        Status.On -> listOfNotNull(shown?.group?.let(::groupName), s.conn.exit?.let { iso(it.ip) }).joinToString(if (largeText()) "\n" else " · ")
        Status.Connecting -> when {
            h.link == Link.None -> waiting
            testing != null -> t("Testing {done} of {total}", "done" to testing.done, "total" to testing.total)
            s.conn.targetId == null -> t("Finding the fastest server")
            else -> t("Checking that the server answers")
        }
        Status.Reconnecting -> when {
            h.link == Link.None -> waiting
            shown != null && shown.group.isNotEmpty() -> t("Trying every server in {name}", "name" to iso(groupName(shown.group)))
            else -> t("Trying your other servers")
        }
        else -> if (shown != null) groupName(shown.group) else {
            val n = t("{n} servers", "n" to s.servers.usable().inGroup(pick.group).size)
            if (pick.group.isEmpty()) n else iso(groupName(pick.group)) + " · " + n
        }
    }
}

@Composable
private fun State(h: HomeState, trouble: Boolean) {
    val color by animateColorAsState(if (trouble && h.status == Status.Off) LocalGlass.current.alarm else stateColor(h.status), tween(250, easing = Ease), label = "state")
    Row(
        Modifier.padding(bottom = 6.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        Box(Modifier.size(grown(8.dp)).drawBehind { drawCircle(color) })
        // Only the state is read out when it changes. The clock beside it changes every second.
        val said = statusName(h.status)
        AnimatedContent(said, Modifier.clearAndSetSemantics { text = AnnotatedString(said); liveRegion = LiveRegionMode.Polite }, label = "status", transitionSpec = { fadeIn(tween(200, 60)) togetherWith fadeOut(tween(100)) }) {
            Text(it, color = color, style = MaterialTheme.typography.labelLarge)
        }
        val since = h.s.conn.since
        if (h.status == Status.On && since != null) Clock(since)
    }
}

/** The largest words on the screen: a server's name, or what went wrong. Long ones shrink before they wrap. */
@Composable
private fun Title(text: String, trouble: Boolean = false, failed: Boolean = false) {
    val window = LocalWindowInfo.current.containerDpSize
    val tight = window.height < 700.dp
    val type = MaterialTheme.typography
    val style = if (trouble) if (tight) type.headlineLarge else type.displaySmall else if (window.height < 480.dp) type.displaySmall else if (tight) type.displayMedium else type.displayLarge
    // These are large already, so they grow only a little with the system's text size.
    val scale = LocalDensity.current.fontScale.let { if (it > 1.15f) 1.15f / it else 1f }
    val most = style.fontSize * scale
    val least = most * .68f
    val measurer = rememberTextMeasurer()
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val room = constraints.maxWidth
        // One line if a smaller size allows it, and two lines otherwise.
        val one = remember(text, style, room, least) { measurer.measure(text, style.copy(fontSize = least), maxLines = 1, softWrap = false).size.width <= room }
        val large = if (one) most else most * .8f
        Text(
            text, Modifier.fillMaxWidth().semantics { heading(); if (failed) liveRegion = LiveRegionMode.Polite }, style = style.copy(fontSize = large, lineHeight = 1.12.em), textAlign = readingSide(),
            maxLines = if (one) 1 else if (trouble) 3 else 2, overflow = TextOverflow.Ellipsis,
            autoSize = TextAutoSize.StepBased(least * .8f, large, 1.sp),
        )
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
private fun stateColor(status: Status) = when (status) {
    Status.On, Status.Connecting -> MaterialTheme.colorScheme.primary
    Status.Reconnecting -> LocalSignal.current.warnText
    Status.Blocked -> LocalGlass.current.alarm
    Status.Off -> MaterialTheme.colorScheme.onSurfaceVariant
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
    Text(iso(clock(now - since)), style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Medium).tabular, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

/** A flag cut round, the way server lists show them. */
@Composable
fun Flag(flag: String, size: Dp) = Box(Modifier.size(size).clip(CircleShape), Alignment.Center) {
    val font = with(LocalDensity.current) { (size * 1.85f).toSp() }
    // Its own style, since the Persian typeface sits lower on the line and would push the flag out of the circle.
    val style = TextStyle(fontFamily = FontFamily.Default, fontSize = font, lineHeight = font, platformStyle = PlatformTextStyle(includeFontPadding = false), lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None))
    Text(flag, Modifier.wrapContentSize(unbounded = true).clearAndSetSemantics {}, style = style, maxLines = 1, softWrap = false)
}

/** What the connection carries now, and how long it takes to answer. */
@Composable
private fun Numbers(h: HomeState, modifier: Modifier) {
    val tight = LocalWindowInfo.current.containerDpSize.height < 700.dp
    val ms = h.s.health.lastOrNull()?.ms ?: h.s.conn.verifiedMs
    val total = h.s.conn.traffic
    val cells: @Composable (Modifier) -> Unit = {
        Number(t("Download@traffic"), speed(h.speeds.down), it, R.drawable.ic_arrow_down_micro, total?.down.takeIf { !tight })
        Number(t("Upload"), speed(h.speeds.up), it, R.drawable.ic_arrow_up_micro, total?.up.takeIf { !tight })
        Number(t("Delay"), if (ms != null) ms(ms) else "–", it)
    }
    if (largeText()) Column(modifier, Arrangement.spacedBy(6.dp)) { cells(Modifier.fillMaxWidth()) }
    else Row(modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp)) { cells(Modifier.weight(1f)) }
}

@Composable
private fun Number(label: String, value: String, modifier: Modifier, icon: Int? = null, total: Long? = null) {
    // At large text each figure sits beside its label, on one line.
    if (largeText()) Row(modifier.semantics(mergeDescendants = true) {}, Arrangement.spacedBy(8.dp), Alignment.CenterVertically) { NumberParts(label, value, icon, null, Modifier.weight(1f)) }
    else Column(modifier.semantics(mergeDescendants = true) {}, Arrangement.spacedBy(2.dp)) { NumberParts(label, value, icon, total, Modifier) }
}

@Composable
private fun NumberParts(label: String, value: String, icon: Int?, total: Long?, modifier: Modifier) {
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    Row(modifier, Arrangement.spacedBy(3.dp), Alignment.CenterVertically) {
        if (icon != null) Glyph(icon, size = 14.dp, tint = quiet)
        Text(label, color = quiet, style = MaterialTheme.typography.labelMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
    val figure = value.substringBefore(' ')
    val unit = value.substringAfter(' ', "")
    Text(
        buildAnnotatedString {
            append(iso(figure))
            if (unit.isNotEmpty()) withStyle(SpanStyle(quiet, 13.sp, FontWeight.Medium)) { append("\u00A0" + iso(unit)) }
        },
        style = MaterialTheme.typography.headlineSmall.copy(fontWeight = FontWeight.SemiBold), maxLines = 1, softWrap = false,
        autoSize = TextAutoSize.StepBased(12.sp, MaterialTheme.typography.headlineSmall.fontSize),
    )
    if (total != null) Text(t("{size} in total", "size" to iso(bytes(total))), color = quiet, style = MaterialTheme.typography.labelSmall.tabular, maxLines = 1, overflow = TextOverflow.Ellipsis)
}

/** The quickest servers, each one tap from a connection. */
@Composable
private fun Picks(model: AppModel, s: Snapshot, pick: Pick, modifier: Modifier) {
    val best = remember(s.servers, pick) { s.servers.usable().filter { it.id != pick.server && it.real?.failed != true }.byDelay().take(8) }
    if (best.isEmpty()) return
    // The row runs to both edges of the screen, so a chip that continues is cut by the edge and not in the open.
    val window = LocalWindowInfo.current.containerDpSize
    val bleed = if (window.height < 480.dp || window.width > 668.dp) 0.dp else if (window.width < 340.dp) 16.dp else 24.dp
    val row = Modifier.layout { item, room ->
        val more = bleed.roundToPx()
        val p = item.measure(room.copy(minWidth = room.maxWidth + 2 * more, maxWidth = room.maxWidth + 2 * more))
        layout(room.maxWidth, p.height) { p.place(-more, 0) }
    }
    val state = rememberLazyListState()
    LazyRow(modifier.then(row).fadeSide { if (bleed == 0.dp && state.canScrollForward) Float.MAX_VALUE else 0f }, state, contentPadding = PaddingValues(horizontal = bleed), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (pick.server != null) item("fastest") { PickChip(null, t("Fastest server"), null) { model.use(Pick(pick.group)) } }
        items(best, { it.id }) { server ->
            val (flag, name) = flagged(server.name)
            PickChip(flag, unbroken(name), server.real) { model.use(Pick(server.group, server.id)) }
        }
    }
}

@Composable
private fun PickChip(flag: String?, name: String, real: Outcome?, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Row(
        Modifier.squish(press).glass(RoundedCornerShape(50)).clickable(press, null, onClickLabel = t("Connect"), role = Role.Button, onClick = onClick)
            .heightIn(min = 48.dp).padding(horizontal = 15.dp, vertical = 6.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        if (flag != null) Flag(flag, 22.dp)
        Text(name, Modifier.widthIn(max = 170.dp), style = MaterialTheme.typography.labelLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (real?.ok == true) Text(iso(ms(real.ms ?: 0)), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium.tabular, maxLines = 1)
        // Unlike the filters on Servers, a tap here connects.
        Glyph(R.drawable.ic_power_mini, size = 16.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

/** The same ways out as [WaysOut] in one row, for a screen too short for their notes. */
@Composable
private fun QuickWays(model: AppModel, s: Snapshot, pick: Pick) = Fitted { PillRow {
    val sub = s.subs.firstOrNull { it.name == pick.group }
    if (canPass(model)) WayPill(R.drawable.ic_power, t("Connect again"), t("Connect again")) { model.connect() }
    else if (canUpdate(s, pick)) WayPill(R.drawable.ic_arrow_path, if (model.updating) t("Updating…") else t("Update"), if (sub != null) t("Update {name}", "name" to iso(sub.name)) else t("Update your subscriptions"), !model.updating) { model.updateAndConnect(sub?.id) }
    WayPill(R.drawable.ic_server_stack, t("Servers"), t("Choose another server")) { model.open(Tab.Servers) }
    WayPill(R.drawable.ic_cloud, "WARP", t("Find a WARP connection")) { model.findWarp() }
} }

@Composable
private fun QuickStart(model: AppModel) = Fitted { PillRow {
    WayPill(R.drawable.ic_qr_code, t("Other ways to add servers"), t("Other ways to add servers")) { model.adding = true }
    WayPill(R.drawable.ic_cloud, "WARP", t("Find a WARP connection")) { model.findWarp() }
} }

/** How much of a phone on its side the words take. */
private const val LOW_PART = .62f

/** Buttons in rows, or in one row that scrolls where even two rows are too high. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PillRow(content: @Composable () -> Unit) {
    if (LocalWindowInfo.current.containerDpSize.height >= 480.dp) return FlowRow(Modifier.fillMaxWidth().padding(bottom = 8.dp), Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), Arrangement.spacedBy(8.dp)) { content() }
    val scroll = rememberScrollState()
    // The words keep to their part of the screen, and this row runs on over the tunnel.
    val more = LocalWindowInfo.current.containerDpSize.width * (1 - LOW_PART) - 16.dp - LocalRoom.current.calculateEndPadding(LocalLayoutDirection.current)
    val wide = Modifier.layout { item, room ->
        val p = item.measure(room.copy(minWidth = 0, maxWidth = room.maxWidth + more.roundToPx()))
        layout(room.maxWidth, p.height) { p.placeRelative(0, 0) }
    }
    Row(Modifier.padding(top = 8.dp, bottom = 8.dp).then(wide).fadeSide(scroll).horizontalScroll(scroll), Arrangement.spacedBy(8.dp)) { content() }
}

/** On its side a phone is too low for buttons at the largest text sizes, so there they grow only a little. */
@Composable
private fun Fitted(content: @Composable () -> Unit) {
    val density = LocalDensity.current
    val most = if (LocalWindowInfo.current.containerDpSize.height < 480.dp) 1.3f else 2f
    CompositionLocalProvider(LocalDensity provides Density(density.density, minOf(density.fontScale, most)), content = content)
}

@Composable
private fun WayPill(icon: Int, text: String, label: String, enabled: Boolean = true, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Row(
        Modifier.squish(press).glass(RoundedCornerShape(50)).clickable(press, null, enabled, role = Role.Button, onClick = onClick).heightIn(min = 48.dp).padding(horizontal = 14.dp)
            .clearAndSetSemantics { contentDescription = label },
        Arrangement.spacedBy(7.dp), Alignment.CenterVertically,
    ) {
        Glyph(icon, size = 18.dp)
        Text(text, style = MaterialTheme.typography.labelLarge, maxLines = 1)
    }
}

/** The network filters by site name, and the setting against that is still off. */
@Composable
private fun canPass(model: AppModel): Boolean {
    val settings by Engine.settings.collectAsState()
    return model.problem?.filtered == true && (settings["fragment"] as? kotlinx.serialization.json.JsonPrimitive)?.content != "true"
}

private fun canUpdate(s: Snapshot, pick: Pick) = s.subs.any { it.name == pick.group } || s.subs.isNotEmpty() && pick.group.isEmpty()

/** What to do about a connection that failed, one tap each. */
@Composable
private fun WaysOut(model: AppModel, s: Snapshot, pick: Pick) = Column(Modifier.padding(top = 10.dp)) {
    val sub = s.subs.firstOrNull { it.name == pick.group }
    if (canPass(model)) {
        Way(R.drawable.ic_power, t("Connect again"), t("Without changing the setting")) { model.connect() }
        Line(0.dp)
    } else if (canUpdate(s, pick)) {
        Way(R.drawable.ic_arrow_path, if (model.updating) t("Updating…") else if (sub != null) t("Update {name}", "name" to iso(sub.name)) else t("Update your subscriptions"), t("Get new servers from your provider, then connect"), !model.updating) {
            model.updateAndConnect(sub?.id)
        }
        Line(0.dp)
    }
    Way(R.drawable.ic_server_stack, t("Choose another server"), t("{n} servers", "n" to s.servers.usable().size)) { model.open(Tab.Servers) }
    Line(0.dp)
    Way(R.drawable.ic_cloud, t("Find a WARP connection"), t("Free, works without your servers")) { model.findWarp() }
}

@Composable
private fun Way(icon: Int, title: String, note: String, enabled: Boolean = true, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Row(
        Modifier.fillMaxWidth().squish(press).clickable(press, null, enabled, role = Role.Button, onClick = onClick).heightIn(min = 60.dp).padding(vertical = 9.dp),
        Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
    ) {
        Glyph(icon)
        Column(Modifier.weight(1f), Arrangement.spacedBy(1.dp)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            Text(note, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
        }
        Glyph(R.drawable.ic_chevron_right_mini, size = 18.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

/** The first screen of a new install. Most people arrive with a link already copied, so pasting it leads. */
@Composable
private fun Start(model: AppModel, s: Snapshot, low: Boolean) {
    Title(t("Bring your servers"))
    if (!low || !largeText()) Text(
        t("Paste a subscription or links from your provider, or scan a QR code."), Modifier.padding(top = 8.dp),
        MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyLarge,
    )
    if (!low) Column(Modifier.padding(top = 14.dp)) {
        Way(R.drawable.ic_qr_code, t("Other ways to add servers"), t("QR code, picture, file or typing")) { model.adding = true }
        Line(0.dp)
        if (s.warpScan?.let { it.running && !it.background } == true) WarpButton(model, s, Modifier.fillMaxWidth().padding(vertical = 10.dp))
        else Way(R.drawable.ic_cloud, t("No servers?"), t("Find a WARP connection")) { model.findWarp() }
    }
}

/** The one big control, in reach of the thumb. */
@Composable
private fun Controls(model: AppModel, h: HomeState, modifier: Modifier) = Column(modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp), Alignment.CenterHorizontally) {
    if (h.s.servers.isEmpty() && h.status == Status.Off) {
        val context = LocalContext.current
        BigButton(if (model.busy) t("Adding…") else t("Paste from the clipboard"), R.drawable.ic_clipboard, true, Modifier.fillMaxWidth(), !model.busy) { model.paste(clipboard(context)) }
        return@Column
    }
    val go = h.status == Status.Off || h.status == Status.Blocked
    if (go && h.broken == null && (h.status == Status.Blocked || model.problem != null) && brief()) {
        val pick by Prefs.pick.collectAsState()
        QuickWays(model, h.s, pick)
    }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
        // Connecting the same way would only fail again on a network that filters.
        if (go && h.broken == null && canPass(model)) BigButton(t("Get past the filter"), R.drawable.ic_funnel, true, Modifier.weight(1f)) { model.passFilters() }
        else BigButton(actionName(h.status), if (h.status == Status.Connecting) R.drawable.ic_x_mark_solid else R.drawable.ic_power_mini, go, Modifier.weight(1f)) {
            if (go) model.connect() else model.onDisconnect()
        }
        if (h.status == Status.On) {
            val live = h.s.servers.firstOrNull { it.id == h.s.conn.liveId }
            if (live?.warp != null) Round(R.drawable.ic_arrow_path, t("New IP address"), grown(BIG, 1.25f)) { model.newWarpIp() }
            SpeedButton(model, live)
        }
    }
    if (h.status == Status.Blocked) {
        val press = remember { MutableInteractionSource() }
        Box(Modifier.squish(press).clickable(press, null, role = Role.Button) { model.onDisconnect() }.heightIn(min = 48.dp).padding(horizontal = 16.dp), Alignment.Center) {
            Fitted { Text(t("Disconnect and let traffic out"), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelLarge, textAlign = TextAlign.Center) }
        }
    }
}

private val BIG = 64.dp

@Composable
private fun BigButton(text: String, icon: Int, solid: Boolean, modifier: Modifier, enabled: Boolean = true, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val glass = LocalGlass.current
    val fill by animateColorAsState(if (solid) scheme.onSurface else glass.fill, tween(220, easing = Ease), label = "fill")
    val ink by animateColorAsState(if (solid) scheme.surface else scheme.onSurface, tween(220, easing = Ease), label = "ink")
    val press = remember { MutableInteractionSource() }
    val short = LocalWindowInfo.current.containerDpSize.height < 600.dp
    Row(
        modifier.squish(press).clip(RoundedCornerShape(50)).background(fill).then(if (solid) Modifier else Modifier.border(1.dp, glass.edge, RoundedCornerShape(50)))
            .clickable(press, null, enabled, role = Role.Button, onClick = onClick).heightIn(min = if (short) 56.dp else grown(BIG, 1.25f)).padding(horizontal = 18.dp),
        Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally), Alignment.CenterVertically,
    ) {
        Glyph(icon, size = 22.dp, tint = ink)
        val style = MaterialTheme.typography.titleLarge.copy(fontSize = 18.sp)
        val lines = remember { arrayOfNulls<TextLayoutResult>(1) }
        Text(text, Modifier.weight(1f, fill = false).padding(vertical = 6.dp).hug(lines), ink, style = style.copy(lineHeight = 1.15.em), textAlign = TextAlign.Center, maxLines = if (' ' in text) 2 else 1, softWrap = ' ' in text, onTextLayout = { lines[0] = it }, autoSize = TextAutoSize.StepBased(12.sp, style.fontSize))
    }
}

@Composable
internal fun Round(icon: Int, label: String, size: Dp, fill: Color = LocalGlass.current.fill, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Box(Modifier.squish(press).size(size).glass(CircleShape, fill).clickable(press, null, onClickLabel = label, role = Role.Button, onClick = onClick), Alignment.Center) {
        Icon(painterResource(icon), label, Modifier.size(grown(24.dp, 1.25f)))
    }
}

/** Starts a speed test, and keeps the last speed this server reached, from this session or an earlier one. */
@Composable
private fun SpeedButton(model: AppModel, live: Server?) {
    val last = model.speedNow?.takeIf { it.server == live?.id }?.bytesPerSec ?: live?.speed?.bytesPerSec
    val press = remember { MutableInteractionSource() }
    val size = if (LocalWindowInfo.current.containerDpSize.height < 600.dp) grown(56.dp, 1.25f) else grown(BIG, 1.25f)
    val name = if (last != null) t("Speed test") + ", " + speed(last) else t("Speed test")
    Column(
        Modifier.squish(press).heightIn(min = size).widthIn(min = size).glass(RoundedCornerShape(50))
            .clickable(press, null, !model.speedTesting, onClickLabel = t("Test speed"), role = Role.Button) { model.testConnection() }
            .padding(horizontal = 14.dp).clearAndSetSemantics { contentDescription = name },
        Arrangement.Center, Alignment.CenterHorizontally,
    ) {
        Glyph(R.drawable.ic_bolt, size = 18.dp)
        val small = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp, lineHeight = 12.sp)
        if (last != null) {
            Text(iso(mbps(last)), style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold, lineHeight = 15.sp).tabular, maxLines = 1)
            if (!largeText()) Text(iso(unit("Mbps")), color = MaterialTheme.colorScheme.onSurfaceVariant, style = small, maxLines = 1)
        } else Text(t("Speed"), style = small.copy(fontSize = 11.sp), maxLines = 1)
    }
}

/** Darkens the tunnel behind [SpeedNumber]. */
@Composable
private fun SpeedShade(exit: Dp, modifier: Modifier) {
    val ground = MaterialTheme.colorScheme.background
    Box(modifier.drawBehind {
        val at = Offset(size.width * .515f, exit.toPx())
        val r = size.width.coerceAtMost(520.dp.toPx()) * .52f
        drawRect(Brush.radialGradient(0f to ground.copy(alpha = .9f), .5f to ground.copy(alpha = .68f), 1f to ground.copy(alpha = 0f), center = at, radius = r))
    })
}

/** The speed, as large as the tunnel, while a test runs and just after. */
@Composable
private fun SpeedNumber(model: AppModel, h: HomeState, exit: Dp) {
    val bytes = if (model.speedTesting) h.speeds.down else model.speedNow?.bytesPerSec ?: 0
    Box(Modifier.fillMaxSize()) {
        val high = if (LocalWindowInfo.current.containerDpSize.height < 700.dp) 72 else 104
        val font = with(LocalDensity.current) { high.dp.toSp() }
        Column(Modifier.fillMaxWidth().offset(y = exit - (high * .66f).dp).semantics(mergeDescendants = true) { if (!model.speedTesting) liveRegion = LiveRegionMode.Polite }, horizontalAlignment = Alignment.CenterHorizontally) {
            // Nothing has arrived yet, which isn't a speed of zero.
            Text(if (model.speedTesting && bytes < 12_500) "…" else mbps(bytes), style = MaterialTheme.typography.displayLarge.copy(fontSize = font, lineHeight = font, fontWeight = FontWeight.Medium).tabular, maxLines = 1, softWrap = false)
            Text(unit("Mbps"), color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.titleMedium)
        }
    }
}

/** On a tablet the servers sit beside the tunnel, so changing one never leaves Home. */
@Composable
private fun Nearby(model: AppModel, h: HomeState, modifier: Modifier) {
    val pick by Prefs.pick.collectAsState()
    val live = if (h.status == Status.Off) pick.server else h.s.conn.liveId ?: h.s.conn.targetId
    val servers = remember(h.s.servers) { h.s.servers.usable().byDelay() }
    Column(modifier.glass(RoundedCornerShape(32.dp))) {
        Row(Modifier.fillMaxWidth().padding(start = 24.dp, top = 12.dp, end = 12.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(t("Servers"), Modifier.weight(1f).semantics { heading() }, textAlign = readingSide(), style = MaterialTheme.typography.titleLarge)
            IconAction(R.drawable.ic_plus, t("Add servers")) { model.adding = true }
        }
        LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(8.dp, 0.dp, 8.dp, 12.dp)) {
            item("fastest") {
                val on = h.status == Status.Off && pick.server == null
                val press = remember { MutableInteractionSource() }
                Row(
                    Modifier.fillMaxWidth().squish(press).semantics { selected = on }.clickable(press, null, onClickLabel = t("Connect"), role = Role.Button) { model.use(Pick(pick.group)) }.heightIn(min = 68.dp).padding(horizontal = 16.dp, vertical = 8.dp),
                    Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
                ) {
                    Face(null, 32.dp, R.drawable.ic_rocket_launch, MaterialTheme.colorScheme.primary, on)
                    Column(Modifier.weight(1f)) {
                        Text(t("Fastest server"), style = MaterialTheme.typography.titleMedium)
                        Text(if (pick.group.isEmpty()) t("TunRay tests and picks for you") else groupName(pick.group), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
            items(servers, { it.id }) { server ->
                val (flag, name) = flagged(server.name)
                val on = server.id == live
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(if (on) MaterialTheme.colorScheme.primary.copy(alpha = .14f) else Color.Transparent)
                        .clickable(onClickLabel = t("Connect"), role = Role.Button) { model.use(Pick(server.group, server.id)) }.heightIn(min = 68.dp).padding(horizontal = 16.dp, vertical = 8.dp),
                    Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
                ) {
                    Face(flag, 32.dp)
                    Column(Modifier.weight(1f)) {
                        Text(unbroken(name), textAlign = readingSide(), style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(if (on && h.status == Status.On) statusName(h.status) else groupName(server.group), color = if (on) onTint(MaterialTheme.colorScheme.primary) else MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    Delay(server.real, tinted = on)
                }
            }
        }
    }
}

fun actionName(status: Status) = when (status) {
    Status.Off -> t("Connect")
    Status.Blocked -> t("Connect again")
    Status.Connecting -> t("Cancel")
    Status.On, Status.Reconnecting -> t("Disconnect")
}
