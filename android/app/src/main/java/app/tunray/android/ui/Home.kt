// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.border
import app.tunray.android.countryName
import app.tunray.android.quickOf
import android.os.SystemClock
import app.tunray.android.engine.Server
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.text
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.tunray.android.App
import app.tunray.android.Message
import app.tunray.android.Pick
import app.tunray.android.Plan
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Race
import app.tunray.android.Status
import app.tunray.android.byDelay
import app.tunray.android.bytes
import app.tunray.android.clock
import app.tunray.android.digits
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Speeds
import app.tunray.android.engine.Testing
import app.tunray.android.flagged
import app.tunray.android.inGroup
import app.tunray.android.iso
import app.tunray.android.joined
import app.tunray.android.land
import app.tunray.android.ms
import app.tunray.android.open
import app.tunray.android.planOf
import app.tunray.android.raceOf
import app.tunray.android.roughly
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
@Immutable
data class HomeState(
    val s: Snapshot,
    val status: Status,
    val link: Link,
    val broken: String? = null,
    /** Whether the engine has said which servers there are. */
    val ready: Boolean = true,
    val speeds: Speeds = Speeds(),
    /** The speeds of the last seconds, the oldest first. */
    val trail: List<Speeds> = emptyList(),
    /** The country the phone is in, as two letters. It's only drawn on the map. */
    val home: String? = null,
    val race: Race? = null,
    /** The live numbers in a running app, in place of [speeds] and [trail]. */
    val flowing: State<Flowing>? = null,
) {
    val flow get() = flowing?.value ?: Flowing(speeds, trail, s.conn.traffic)
}

/** What of the state redraws Home. The totals are among the live numbers, and of the checks only the last one shows. */
private fun forHome(s: Snapshot) = s.copy(conn = s.conn.copy(traffic = null), health = s.health.takeLast(1))

@Composable
fun HomeScreen(model: AppModel, wide: Boolean) {
    val s by rememberState(::forHome)
    val status by Tunnel.status.collectAsState()
    val link by NetworkWatch.link.collectAsState()
    val broken by App.broken.collectAsState()
    val ready by Engine.ready.collectAsState()
    val flowing = rememberFlowing(model)
    val home = rememberCountry(link)
    LaunchedEffect(status) {
        if (status != Status.On) model.trail = emptyList()
        if (status == Status.Connecting) model.asked = SystemClock.elapsedRealtime()
        if (status == Status.On && model.asked > 0) {
            model.took = SystemClock.elapsedRealtime() - model.asked
            model.asked = 0
            delay(4000)
        }
        model.took = null
    }
    // A first answer can come before this sees the test begin.
    val since = remember(s.testing == null) { System.currentTimeMillis() - 300 }
    HomeContent(model, wide, HomeState(s, status, link, broken, ready, home = home, race = remember(s, since) { raceOf(s, since) }, flowing = flowing))
}

private class Focus(h: HomeState, pick: Pick) {
    val live = h.s.servers.firstOrNull { it.id == h.s.conn.liveId }
    private val target = h.s.servers.firstOrNull { it.id == h.s.conn.targetId }
    val idle = h.status == Status.Off || h.status == Status.Blocked
    val chosen = h.s.servers.firstOrNull { it.id == pick.server }
    val shown = if (idle) chosen else live ?: target ?: chosen
    val scope = if (pick.server == null) pick.group else ""
    val best = h.s.servers.usable().inGroup(scope).open().filter { it.real?.ok == true }.byDelay().firstOrNull()
    val name = shown?.let { flagged(it.name).second }
    /** What the map shows. Until the server to connect to is known, it stays where it was. */
    val country = (h.s.conn.exit?.country?.takeIf { h.status == Status.On }) ?: (shown ?: best)?.land
}

@Composable
fun HomeContent(model: AppModel, wide: Boolean, h: HomeState) {
    Answer(model, h)
    val pick by Prefs.pick.collectAsState()
    val focus = remember(h.s, h.status, pick) { Focus(h, pick) }
    BoxWithConstraints(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
        val room = LocalRoom.current
        val side = LocalLayoutDirection.current
        val low = maxHeight < 480.dp
        val list = wide && !low && h.s.servers.isNotEmpty()
        val start = room.calculateStartPadding(side)
        val end = room.calculateEndPadding(side)
        val top = room.calculateTopPadding()
        val bottom = room.calculateBottomPadding()
        val none = h.ready && h.s.servers.isEmpty() && h.status == Status.Off && h.broken == null
        val failed = (h.status == Status.Off || h.status == Status.Blocked) && (model.problem != null || h.broken != null) || h.status == Status.Blocked
        val bar = 56.dp
        val map = @Composable { modifier: Modifier, covered: Dp ->
            Box(modifier) {
                CountryMap(h.s.servers, focus.country.takeIf { h.race == null || h.status == Status.On }, h.home, h.race, h.status, failed, top + bar, covered, Modifier.fillMaxSize()) { model.use(Pick(it.group, it.id)) }
                TopRow(model, h, pick, Modifier.padding(start = if (low) 8.dp else 16.dp, top = top, end = 12.dp + if (list) 0.dp else end).height(bar), mark = !low)
            }
        }
        if (low) {
            Row(Modifier.fillMaxSize().padding(start = start)) {
                Foot(model, h, focus, pick, none, failed, true, false, Modifier.weight(.58f).fillMaxHeight(), PaddingValues(16.dp, top + 12.dp, 16.dp, bottom + 12.dp))
                map(Modifier.weight(.42f).fillMaxHeight(), 0.dp)
            }
            return@BoxWithConstraints
        }
        val quick = when {
            list || none -> 0
            maxHeight >= 800.dp -> 2
            maxHeight >= 700.dp -> 1
            else -> 0
        }
        val most = maxHeight - top - bar - 24.dp
        Row(Modifier.fillMaxSize().padding(start = start)) {
            Column(Modifier.weight(1f)) {
                map(Modifier.weight(1f).fillMaxWidth(), LAP)
                Box(Modifier.heightIn(max = most).over(LAP).fillMaxWidth().clip(RoundedCornerShape(topStart = LAP, topEnd = LAP)).background(MaterialTheme.colorScheme.background).edge(LocalInk.current.pinEdge.let { it.copy(alpha = it.alpha * .4f) }), Alignment.TopCenter) {
                    Foot(model, h, focus, pick, none, failed, false, quick > 0, Modifier.widthIn(max = 620.dp).fillMaxWidth(), PaddingValues(16.dp, 18.dp, 16.dp, bottom + 16.dp), quick == 2)
                }
            }
            if (list) Nearby(model, h, pick, Modifier.width(400.dp).fillMaxHeight().background(MaterialTheme.colorScheme.background).padding(start = 8.dp, top = top + 8.dp, end = end + 16.dp), bottom + 16.dp)
        }
    }
}

private val LAP = 28.dp

private fun Modifier.edge(color: Color) = drawWithContent {
    drawContent()
    val r = LAP.toPx()
    clipRect(bottom = r) { drawRoundRect(color, Offset(0f, .5f.dp.toPx()), Size(size.width, size.height + r), CornerRadius(r), Stroke(1.dp.toPx())) }
}

/** Draws this over the foot of what stands before it. */
private fun Modifier.over(by: Dp) = layout { item, room ->
    val lap = by.roundToPx()
    val p = item.measure(room.copy(maxHeight = room.maxHeight + if (room.hasBoundedHeight) lap else 0))
    layout(p.width, (p.height - lap).coerceAtLeast(0)) { p.place(0, -lap) }
}

@Composable
private fun Answer(model: AppModel, h: HomeState) {
    val feel = rememberFeel()
    val since = h.s.conn.since
    // A failure is felt when it happens, not again on every return to Home.
    val known = remember { arrayOf(model.problem) }
    LaunchedEffect(model.problem) {
        if (model.problem != null && model.problem != known[0]) feel.refused()
        known[0] = model.problem
    }
    LaunchedEffect(since, h.status) {
        if (h.status != Status.On || since == null || since == model.celebrated) return@LaunchedEffect
        model.celebrated = since
        if (System.currentTimeMillis() - since < 5_000) feel.done()
    }
}

@Composable
private fun TopRow(model: AppModel, h: HomeState, pick: Pick, modifier: Modifier, mark: Boolean) = Capped(1.3f) {
    Row(modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
        if (mark) Glyph(R.drawable.ic_mark, size = 28.dp)
        Spacer(Modifier.weight(1f))
        val group = h.s.servers.firstOrNull { it.id == h.s.conn.liveId }?.group ?: h.s.servers.firstOrNull { it.id == pick.server }?.group ?: pick.group
        val now = System.currentTimeMillis()
        val plan = remember(h.s.subs, group) { planOf(h.s.subs.firstOrNull { it.name == group }, now) ?: if (group.isEmpty()) h.s.subs.firstNotNullOfOrNull { planOf(it, now) } else null }
        if (plan != null) {
            val press = remember { MutableInteractionSource() }
            Box(Modifier.squish(press).clickable(press, null, onClickLabel = t("Servers"), role = Role.Button) { model.open(Tab.Servers) }.semantics(mergeDescendants = true) {}.height(48.dp), Alignment.Center) {
                Row(Modifier.clip(CircleShape).background(MaterialTheme.colorScheme.background).heightIn(min = 40.dp).padding(start = 11.dp, end = 16.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) { PlanWords(plan, true) }
            }
        }
        val press = remember { MutableInteractionSource() }
        Box(Modifier.squish(press).size(48.dp).clickable(press, null, role = Role.Button) { model.adding = true }.clearAndSetSemantics { contentDescription = t("Add servers") }, Alignment.Center) {
            Box(Modifier.size(40.dp).clip(CircleShape).background(MaterialTheme.colorScheme.background), Alignment.Center) { Glyph(R.drawable.ic_plus, size = 22.dp) }
        }
    }
}

/** "60 GB left" and "11 days", with a ring that shows how much of the plan that is. */
@Composable
internal fun PlanWords(plan: Plan, strong: Boolean) {
    val type = MaterialTheme.typography
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    plan.part?.let { Ring(it, if (strong) 20.dp else 18.dp) }
    plan.left?.let { Text(t("{size} left", "size" to iso(bytes(it).replace(".0 ", " ").replace(".0\u00A0", "\u00A0"))), color = if (strong) LocalContentColor.current else quiet, style = if (strong) type.labelMedium.copy(fontWeight = type.titleSmall.fontWeight) else type.labelMedium, maxLines = 1, softWrap = false) }
    plan.days?.let {
        if (!strong && plan.left != null) Text("·", color = quiet, style = type.labelMedium)
        Text(daysWords(it), color = if (it < 0) MaterialTheme.colorScheme.error else if (it < 3) LocalInk.current.slow else quiet, style = type.labelMedium, maxLines = 1, softWrap = false)
    }
}

internal fun daysWords(days: Long) = when {
    days < 0 -> t("expired")
    days == 0L -> t("Last day")
    else -> t("{n} days", "n" to days)
}

/** Everything under the map. Where it doesn't all fit it scrolls, and the main button never does. */
@Composable
private fun Foot(model: AppModel, h: HomeState, focus: Focus, pick: Pick, none: Boolean, failed: Boolean, low: Boolean, quick: Boolean, modifier: Modifier, room: PaddingValues, titled: Boolean = false) {
    if (none) return Start(model, h.s, low, modifier, room)
    val pinned = low || largeText()
    val problem = when {
        h.broken != null -> Message(t("The engine behind the connection didn't start."), t("Try again, or restart TunRay if it keeps failing."), h.broken)
        h.status == Status.Off || h.status == Status.Blocked -> model.problem
        else -> null
    } ?: if (h.status == Status.Blocked) Message(t("The connection ended"), t("Your apps are kept off the internet while TunRay tries again.")) else null
    val side = PaddingValues(start = room.calculateStartPadding(LocalLayoutDirection.current), end = room.calculateEndPadding(LocalLayoutDirection.current))
    Column(modifier.padding(top = room.calculateTopPadding(), bottom = room.calculateBottomPadding()), Arrangement.spacedBy(12.dp)) {
        val scroll = rememberScrollState()
        val words: @Composable ColumnScope.() -> Unit = {
            Head(model, h, focus, problem != null, Modifier.padding(side))
            Middle(model, h, focus, problem, Modifier.padding(side))
        }
        val rest: @Composable ColumnScope.() -> Unit = { if (quick) Quick(model, h, focus, pick, titled, side) }
        if (pinned) {
            Column(Modifier.weight(1f, fill = low).fadeEnd(scroll).verticalScroll(scroll), Arrangement.spacedBy(12.dp)) {
                words()
                if (!failed) Actions(model, h, focus, pick, false, quick, Modifier.padding(side))
                rest()
            }
            if (failed) Actions(model, h, focus, pick, true, quick, Modifier.padding(side))
            MainRow(model, h, focus, Modifier.padding(side))
        } else {
            words()
            Actions(model, h, focus, pick, failed, quick, Modifier.padding(side))
            MainRow(model, h, focus, Modifier.padding(side))
            rest()
        }
    }
}

@Composable
private fun Head(model: AppModel, h: HomeState, focus: Focus, trouble: Boolean, modifier: Modifier) {
    val press = remember { MutableInteractionSource() }
    val narrow = LocalWindowInfo.current.containerDpSize.width < 360.dp
    Column(modifier.fillMaxWidth().heightIn(min = 60.dp).squish(press).clickable(press, null, onClickLabel = t("Change server"), role = Role.Button) { model.open(Tab.Servers) }) {
        Row(Modifier.heightIn(min = 36.dp), Arrangement.spacedBy(12.dp), Alignment.Top) {
            val style = MaterialTheme.typography.headlineLarge
            Text(
                focus.name?.let(::unbroken) ?: t("Fastest server"), Modifier.weight(1f).semantics { heading() }, style = style, textAlign = readingSide(),
                maxLines = if ((largeText() || narrow) && (focus.name?.length ?: 99) > 14) 2 else 1, overflow = TextOverflow.Ellipsis, autoSize = WholeWords(style.fontSize.value, 18f),
            )
            val shown = focus.shown ?: focus.best.takeIf { focus.idle }
            val delay = if (h.status == Status.On) h.s.health.lastOrNull()?.ms ?: h.s.conn.verifiedMs else shown?.real.answered.takeIf { focus.idle }
            if (delay != null) DelayPill(delay)
        }
        FlowRow(Modifier.heightIn(min = 24.dp), Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            if (focus.shown != null && focus.country != null) Flag(focus.country, grown(20.dp))
            // The time it took is told where it says something for the connection.
            val took = model.took?.takeIf { h.status == Status.On && it < 3000 }
            State(h, trouble, took)
            val since = h.s.conn.since
            if (h.status == Status.On && since != null && took == null) Clock(since)
            if (h.status == Status.On) h.s.conn.exit?.let { Text(iso(it.ip), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium.tabular, maxLines = 1, overflow = TextOverflow.Ellipsis) }
        }
    }
}

@Composable
private fun DelayPill(delay: Int) {
    val said = t("Delay") + ", " + ms(delay)
    Row(
        Modifier.clip(CircleShape).background(MaterialTheme.colorScheme.surfaceContainer).heightIn(min = 36.dp).padding(horizontal = 12.dp).clearAndSetSemantics { contentDescription = said },
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        Bars(delay)
        Figure(ms(delay), MaterialTheme.typography.titleSmall.copy(fontSize = 15.sp), if (delay >= SLOW) LocalInk.current.slow else LocalContentColor.current)
    }
}

@Composable
private fun Figure(value: String, style: TextStyle, color: Color = LocalContentColor.current) = CompositionLocalProvider(LocalContentColor provides color, LocalLayoutDirection provides LayoutDirection.Ltr) {
    Row(Modifier, Arrangement.spacedBy(4.dp)) {
        Rolling(value.substringBefore(' '), style, Modifier.alignByBaseline())
        Text(value.substringAfter(' ', ""), Modifier.alignByBaseline(), color = if (color == MaterialTheme.colorScheme.onSurface || color == MaterialTheme.colorScheme.onBackground) MaterialTheme.colorScheme.onSurfaceVariant else color, style = MaterialTheme.typography.labelSmall, maxLines = 1, softWrap = false)
    }
}

/** A live speed that stands still until it changes, then turns into the new one in place. It is never blank between the two. */
@Composable
private fun Still(value: String, style: TextStyle) = CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
    AnimatedContent(value, label = "live speed", transitionSpec = { fadeIn(tween(120)) togetherWith fadeOut(tween(100, 60)) using null }) { WithUnit(it, style) }
}

@Composable
private fun WithUnit(said: String, style: TextStyle) = Row(Modifier, Arrangement.spacedBy(4.dp)) {
    Text(said.substringBefore(' '), Modifier.alignByBaseline(), style = style.tabular, maxLines = 1, softWrap = false)
    Text(said.substringAfter(' ', ""), Modifier.alignByBaseline(), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelSmall, maxLines = 1, softWrap = false)
}

/** A speed that glides from second to second, with its unit after it, small. */
@Composable
private fun Gliding(value: Long, mega: Boolean, style: TextStyle) = CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
    val said by rememberGliding(value) { speed(it, mega) }
    WithUnit(said, style)
}

@Composable
private fun State(h: HomeState, trouble: Boolean, took: Long?) {
    val scheme = MaterialTheme.colorScheme
    val color by animateColorAsState(
        when {
            trouble -> scheme.error
            h.status == Status.On || h.status == Status.Connecting -> scheme.primary
            h.status == Status.Reconnecting -> LocalInk.current.slow
            else -> scheme.onSurfaceVariant
        },
        tween(180, easing = Ease), label = "state",
    )
    // Only the state is read out when it changes. The clock beside it changes every second.
    val said = if (took == null) statusName(h.status) else t("Connected in {n} s", "n" to iso("%.1f".format(Locale.US, maxOf(took, 100) / 1000f)))
    if (h.status != Status.On) StateMark(h.status, trouble, color)
    AnimatedContent(said, Modifier.clearAndSetSemantics { text = AnnotatedString(said); liveRegion = LiveRegionMode.Polite }, label = "status", transitionSpec = { fadeIn(tween(200, 60)) togetherWith fadeOut(tween(100)) using SizeTransform(clip = false) }) {
        Text(it, color = color, style = MaterialTheme.typography.titleSmall, maxLines = 1, softWrap = false)
    }
}

/** A shape for each state without a connection, so its colour isn't the only sign. */
@Composable
private fun StateMark(status: Status, trouble: Boolean, color: Color) {
    Canvas(Modifier.size(grown(12.dp))) {
        val line = Stroke(2.dp.toPx(), cap = StrokeCap.Round)
        val r = size.width / 2 - line.width / 2
        if (trouble) {
            val a = size.width * .2f
            val b = size.width * .8f
            drawLine(color, Offset(a, a), Offset(b, b), line.width, StrokeCap.Round)
            drawLine(color, Offset(b, a), Offset(a, b), line.width, StrokeCap.Round)
        } else {
            drawCircle(color, r, style = line)
            if (status == Status.Connecting || status == Status.Reconnecting) drawCircle(color, r * .42f)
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
internal fun Clock(since: Long, color: Color = MaterialTheme.colorScheme.onSurfaceVariant) {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(since) {
        while (true) {
            now = System.currentTimeMillis()
            delay(1000 - now % 1000)
        }
    }
    Text(iso(clock(now - since)), style = MaterialTheme.typography.bodyMedium.tabular, color = color, maxLines = 1, softWrap = false)
}

/** What Home is about right now: the traffic, the test before a connection, or what went wrong. All are equally high, so nothing below moves. */
@Composable
private fun Middle(model: AppModel, h: HomeState, focus: Focus, problem: Message?, modifier: Modifier) {
    val race = rememberRace(h.race)
    val before = remember { arrayOf(h.status) }
    // The way to the internet is seen to close before the traffic takes its place.
    var closing by remember(h.status) { mutableStateOf(h.status == Status.On && (before[0] == Status.Connecting || before[0] == Status.Reconnecting)) }
    LaunchedEffect(h.status) {
        before[0] = h.status
        if (closing) delay(CLOSED)
        closing = false
    }
    val scan = h.s.warpScan?.takeIf { it.running && (h.status == Status.Off || h.status == Status.Blocked) && (!it.background || it.repair != null && problem != null) }
    val searched = remember { arrayOf(scan) }
    if (scan != null) searched[0] = scan
    val kind = when {
        scan != null -> 6
        problem != null -> 0
        model.speedShown && h.status == Status.On -> 1
        // Once a server is being connected to, its way is worth more than who won the test.
        race != null && (h.race != null || h.status != Status.Connecting && !closing) -> 5
        closing -> 4
        h.status == Status.On -> 2
        h.status == Status.Off -> 3
        else -> 4
    }
    AnimatedContent(kind, modifier.fillMaxWidth(), { fadeIn(tween(160, 40, Ease)) togetherWith fadeOut(tween(80)) using null }, label = "middle") { now ->
        when (now) {
            0 -> Trouble(model, problem ?: return@AnimatedContent)
            1 -> SpeedCard(model, h)
            2 -> Traffic(h) { model.pages += Page.Connection }
            3 -> Idle(model, focus)
            5 -> Racing(race ?: return@AnimatedContent)
            6 -> {
                val press = remember { MutableInteractionSource() }
                val shown = scan ?: searched[0] ?: return@AnimatedContent
                Card(Modifier.fillMaxWidth().then(if (shown.background) Modifier else Modifier.squish(press).clickable(press, null, role = Role.Button) { model.findWarp() })) { Searching(shown) }
            }
            else -> Progress(h, focus)
        }
    }
}

internal val SLOT = 92.dp

private const val CLOSED = 1600L

@Composable
private fun Card(modifier: Modifier = Modifier, shape: Shape = RoundedCornerShape(20.dp), content: @Composable BoxScope.() -> Unit) =
    Box(modifier.heightIn(min = SLOT).clip(shape).background(MaterialTheme.colorScheme.surfaceContainer), content = content)

@Composable
private fun Pair(first: @Composable (Modifier, Shape) -> Unit, second: @Composable (Modifier, Shape) -> Unit) {
    if (largeText()) Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(JOIN)) {
        first(Modifier.fillMaxWidth(), stackedShape(true, false, 20.dp, 8.dp))
        second(Modifier.fillMaxWidth(), stackedShape(false, true, 20.dp, 8.dp))
    } else Row(Modifier.fillMaxWidth().height(IntrinsicSize.Max), Arrangement.spacedBy(JOIN)) {
        first(Modifier.weight(1f).fillMaxHeight(), joinedShape(true, false, 20.dp))
        second(Modifier.weight(1f).fillMaxHeight(), joinedShape(false, true, 20.dp))
    }
}

@Composable
private fun Traffic(h: HomeState, onOpen: () -> Unit) {
    val flow = h.flow
    val total = flow.total
    Pair(
        { m, s -> Flow(t("Download@traffic"), R.drawable.ic_arrow_down_micro, flow.written.down, total?.down, flow.trail.map { it.down }, MaterialTheme.colorScheme.primary, m.clickable(onClickLabel = t("Connection health"), role = Role.Button, onClick = onOpen), s) },
        { m, s -> Flow(t("Upload"), R.drawable.ic_arrow_up_micro, flow.written.up, total?.up, flow.trail.map { it.up }, MaterialTheme.colorScheme.tertiary, m.clickable(onClickLabel = t("Connection health"), role = Role.Button, onClick = onOpen), s) },
    )
}

@Composable
private fun Flow(label: String, icon: Int, now: Long, total: Long?, trail: List<Long>, color: Color, modifier: Modifier, shape: Shape) {
    // The last few seconds pick the unit, so the number doesn't change its shape with every second.
    val mega = maxOf(now, trail.takeLast(4).maxOrNull() ?: 0) * 8 >= 1_000_000
    val written = roughly(now, mega)
    val said = listOfNotNull(label, written, total?.let { t("{size} in total", "size" to bytes(it)) }).joinToString(", ")
    Card(modifier.clearAndSetSemantics { contentDescription = said }, shape) {
        if (!largeText()) Trail(trail, color, Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(36.dp))
        Column(Modifier.padding(14.dp, 12.dp)) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
                val quiet = MaterialTheme.colorScheme.onSurfaceVariant
                Glyph(icon, size = 16.dp, tint = quiet)
                Text(label, Modifier.weight(1f), quiet, style = MaterialTheme.typography.labelMedium, maxLines = 1, softWrap = false)
                if (total != null && !largeText() && LocalWindowInfo.current.containerDpSize.width >= 400.dp) Text(iso(bytes(total)), color = quiet, style = MaterialTheme.typography.labelSmall.tabular, maxLines = 1, softWrap = false)
            }
            Still(written, MaterialTheme.typography.headlineSmall)
        }
    }
}

/** Not connected: where the apps' traffic goes now, and the server that answers fastest. */
@Composable
private fun Idle(model: AppModel, focus: Focus) = Pair(
    { m, s -> Fact(t("Your internet"), null, t("Direct (no VPN)"), m, s) },
    { m, s ->
        val best = focus.best
        val bars = @Composable { Bars(best?.real.answered, Modifier.padding(end = 2.dp), width = 16.dp) }
        if (best == null) Fact(t("Fastest now"), bars, t("Not tested"), m, s)
        else Fact(t("Fastest now"), bars, unbroken(flagged(best.name).second), m, s) { model.use(Pick(best.group, best.id)) }
    },
)

@Composable
private fun Fact(label: String, sign: (@Composable () -> Unit)?, value: String, modifier: Modifier, shape: Shape, onClick: (() -> Unit)? = null) {
    val press = remember { MutableInteractionSource() }
    Card(modifier.then(if (onClick == null) Modifier else Modifier.squish(press).clickable(press, null, onClickLabel = t("Connect"), role = Role.Button, onClick = onClick)).semantics(mergeDescendants = true) {}, shape) {
        Column(Modifier.padding(14.dp, 12.dp), Arrangement.spacedBy(8.dp)) {
            Row(Modifier, Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
                val quiet = MaterialTheme.colorScheme.onSurfaceVariant
                sign?.invoke()
                Text(label, color = quiet, style = MaterialTheme.typography.labelMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
            Text(value, textAlign = readingSide(), style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
private fun Progress(h: HomeState, focus: Focus) {
    val made = h.status == Status.On
    val began = remember(focus.shown?.id) { System.currentTimeMillis() }
    val (title, note) = if (made) t("Your traffic goes through {name}", "name" to (focus.name ?: t("Fastest server"))) to null else waiting(h, focus, secondsSince(began))
    val way = when {
        made -> Links.Made
        h.link == Link.None -> Links.Offline
        h.status == Status.Reconnecting -> Links.Lost
        else -> Links.Making
    }
    Card(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}) {
        Column(Modifier.fillMaxWidth().heightIn(min = SLOT).padding(16.dp, 8.dp), Arrangement.spacedBy(6.dp, Alignment.CenterVertically)) {
            WayOut(way, focus.shown, focus.country)
            Column {
                val large = largeText()
                Text(title, style = MaterialTheme.typography.titleSmall, maxLines = if (large) 3 else 1, overflow = TextOverflow.Ellipsis)
                if (note != null) Prose(note, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, maxLines = if (large) 4 else 2, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

@Composable
private fun Racing(race: Race) {
    val title = if (race.over) t("Fastest") else race.title()
    val said = race.best?.let { joined(title, t("Fastest now") + ": " + iso(flagged(it.name).second) + ", " + iso(race.result(it))) } ?: title
    Card(Modifier.fillMaxWidth().clearAndSetSemantics { contentDescription = said }) {
        Row(Modifier.fillMaxWidth().heightIn(min = SLOT).padding(20.dp, 12.dp), Arrangement.spacedBy(20.dp), Alignment.CenterVertically) { Testing(race, 48.dp) }
    }
}

private fun waiting(h: HomeState, focus: Focus, seconds: Long): Pair<String, String> {
    val testing = h.s.testing?.takeIf { !it.background && it.kind == "real" && it.total > 1 }
    val hold = t("Apps using the VPN wait until it's back.")
    return when {
        h.link == Link.None -> t("Waiting for the internet to come back") to if (h.status == Status.Reconnecting) hold else t("TunRay goes on by itself when it does.")
        h.status == Status.Reconnecting -> (focus.shown?.group?.takeIf { it.isNotEmpty() }?.let { t("Trying every server in {name}", "name" to iso(groupName(it))) } ?: t("Trying your other servers")) to hold
        testing != null -> t("Testing {done} of {total}", "done" to testing.done, "total" to testing.total) to t("Then the fastest one connects")
        focus.shown == null -> t("Finding the fastest server") to t("Then the fastest one connects")
        focus.shown.warp != null -> t("Opening a way to Cloudflare") to when {
            seconds < 5 -> t("This takes a few seconds")
            seconds < 11 -> t("Still waiting for Cloudflare to answer.")
            else -> t("If this way stays closed, TunRay looks for another by itself.")
        }
        else -> t("Checking that the server answers") to t("This takes a few seconds")
    }
}

@Composable
private fun Trouble(model: AppModel, problem: Message) {
    var open by remember { mutableStateOf(false) }
    val press = remember { MutableInteractionSource() }
    val scheme = MaterialTheme.colorScheme
    val body = firstSentence(problem.body).orEmpty().let { if (canPass(model)) joined(it, t("The button below turns on “Get past site filters”.")) else it }
    Row(
        Modifier.fillMaxWidth().squish(press).clip(RoundedCornerShape(20.dp)).background(scheme.errorContainer).clickable(press, null, onClickLabel = t("Details"), role = Role.Button) { open = true }
            .heightIn(min = SLOT).padding(start = 16.dp, top = 12.dp, end = 12.dp, bottom = 12.dp).semantics { liveRegion = LiveRegionMode.Polite },
        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
    ) {
        CompositionLocalProvider(LocalContentColor provides scheme.onErrorContainer) {
            Glyph(R.drawable.ic_exclamation_circle_mini, size = 22.dp)
            Column(Modifier.weight(1f)) {
                Text(problem.title, style = MaterialTheme.typography.titleMedium, maxLines = 4, overflow = TextOverflow.Ellipsis)
                if (body.isNotEmpty()) Prose(body, style = MaterialTheme.typography.bodySmall, maxLines = 8, overflow = TextOverflow.Ellipsis)
            }
            Glyph(R.drawable.ic_chevron_right_mini, size = 20.dp)
        }
    }
    if (open) Sheet({ open = false }, problem.title) {
        for (text in listOfNotNull(problem.body, if (canPass(model)) t("TunRay can turn on “Get past site filters” and try again. If that fails, use another server or network.") else null, problem.detail))
            Text(text, Modifier.padding(16.dp, 4.dp), scheme.onSurfaceVariant, style = MaterialTheme.typography.bodyLarge)
    }
}

private fun firstSentence(text: String?): String? {
    if (text == null) return null
    val end = Regex("""[.!?](?=\s|$)|[。！？]""").find(text) ?: return text
    return text.substring(0, end.range.last + 1)
}

/** The speed of the live connection while it's tested, and just after. */
@Composable
private fun SpeedCard(model: AppModel, h: HomeState) {
    val settings by Engine.settings.collectAsState()
    val flow = h.flow
    val bytes = if (model.speedTesting) flow.now.down else model.speedNow?.bytesPerSec ?: 0
    val label = if (model.speedTesting) t("Uses up to {mb} MB", "mb" to settings.number("speed_mb", 10)) else t("Download speed, tested just now")
    val said = label + ", " + speed(bytes)
    Card(Modifier.fillMaxWidth().clearAndSetSemantics { contentDescription = said; if (!model.speedTesting) liveRegion = LiveRegionMode.Polite }) {
        val dial = !largeText()
        if (dial && flow.trail.size > 1) Trail(flow.trail.map { it.down }, MaterialTheme.colorScheme.primary, Modifier.align(Alignment.BottomCenter).fillMaxWidth().padding(end = 92.dp).height(28.dp))
        if (dial) Box(Modifier.align(Alignment.CenterEnd).padding(end = 16.dp)) { Gauge(bytes, 64.dp) }
        Column(Modifier.padding(16.dp, 12.dp).padding(end = if (dial) 76.dp else 0.dp)) {
            Row(Modifier, Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
                if (!dial) Glyph(R.drawable.ic_speedometer, size = 16.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(label, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
            // Nothing has arrived yet, which isn't a speed of zero.
            if (model.speedTesting && bytes < 12_500) Box(Modifier.heightIn(min = 40.dp), Alignment.Center) { Reaching(36.dp) } else Gliding(bytes, true, MaterialTheme.typography.headlineLarge)
        }
    }
}

/** The one big control, alone in its row and at the same height in every state, so a thumb finds it without looking. */
@Composable
private fun MainRow(model: AppModel, h: HomeState, focus: Focus, modifier: Modifier) = Capped(1.3f) {
    val scheme = MaterialTheme.colorScheme
    val high = if (LocalWindowInfo.current.containerDpSize.height < 800.dp) 60.dp else 68.dp
    val filter = focus.idle && h.broken == null && canPass(model)
    val fill by animateColorAsState(if (focus.idle) scheme.primary else scheme.surfaceContainerHighest, tween(400, easing = FastOutSlowInEasing), label = "main")
    val ink by animateColorAsState(if (focus.idle) scheme.onPrimary else scheme.onSurface, tween(400, easing = FastOutSlowInEasing), label = "main ink")
    val feel = rememberFeel()
    val press = steady(focus.idle) {
        if (focus.idle) feel.press() else feel.release()
        // Connecting the same way would only fail again on a network that filters.
        if (filter) model.passFilters() else if (focus.idle) model.connect() else model.onDisconnect()
    }
    JoinedButton(true, true, high / 2, fill, ink, modifier.padding(vertical = 4.dp).fillMaxWidth().heightIn(min = high).testTag("main"), onClick = press) {
        Glyph(if (filter) R.drawable.ic_funnel else if (h.status == Status.Connecting) R.drawable.ic_x_mark else if (h.status == Status.Blocked) R.drawable.ic_arrow_path else R.drawable.ic_power, Modifier.padding(start = 20.dp))
        Fit(if (filter) t("Get past the filter") else actionName(h.status), MaterialTheme.typography.titleLarge, Modifier.padding(end = 20.dp))
    }
}

/** A second tap right after [does] turned the button into its opposite was meant for the first, so it does nothing. */
@Composable
internal fun steady(does: Any, onClick: () -> Unit): () -> Unit {
    val turned = remember { longArrayOf(Long.MIN_VALUE / 2) }
    val last = remember { arrayOf(does) }
    if (last[0] != does) {
        last[0] = does
        turned[0] = SystemClock.uptimeMillis()
    }
    return { if (SystemClock.uptimeMillis() - turned[0] >= 350) onClick() }
}

private class Action(val icon: Int, val text: String, val label: String = text, val enabled: Boolean = true, val working: Boolean = false, val onClick: () -> Unit)

@Composable
private fun Actions(model: AppModel, h: HomeState, focus: Focus, pick: Pick, failed: Boolean, quick: Boolean, modifier: Modifier) {
    var speeds by remember { mutableStateOf<List<String>?>(null) }
    val s = h.s
    val sub = s.subs.firstOrNull { it.name == pick.group }
    val all = failed.let {
        val servers = Action(R.drawable.ic_server_stack, t("Servers"), t("Choose another server")) { model.open(Tab.Servers) }
        val warp = Action(R.drawable.ic_cloud, "WARP", t("Find a WARP connection")) { model.findWarp() }
        // Quick switch starts with the fastest server. Without that row its button is here, and the apps stay under Rules.
        val apps = if (quick || s.servers.usable().size < 2) Action(R.drawable.ic_squares_2x2, t("Apps@list")) { model.pages += Page.Apps }
        else Action(R.drawable.ic_bars, t("Fastest"), t("Fastest server")) { model.use(Pick(focus.scope)) }
        val testing = s.testing?.takeIf { !it.background }
        // The test before a connection belongs to it. Cancel stops both.
        val busy = h.status == Status.Connecting || h.status == Status.Reconnecting
        val test = if (busy) Action(R.drawable.ic_signal, t("Test all"), t("Test servers"), false) {}
        else if (testing != null) Action(R.drawable.ic_x_mark, if (testing.total > 0) digits(testing.done) + "/" + digits(testing.total) else t("Testing…"), t("Stop")) { model.run { Engine.request("cancel_test") } }
        else Action(R.drawable.ic_signal, t("Test all"), t("Test servers")) { model.test(null) }
        if (it) listOf(
            if (canPass(model)) Action(R.drawable.ic_power, t("Try again"), t("Connect again")) { model.connect() }
            else if (canUpdate(s, pick)) Action(R.drawable.ic_arrow_path, if (model.updating) t("Updating…") else t("Update"), if (sub != null) t("Update {name}", "name" to iso(sub.name)) else t("Update your subscriptions"), !model.updating, model.updating) { model.updateAndConnect(sub?.id) }
            else test,
            servers, warp,
            if (h.status == Status.Blocked) Action(R.drawable.ic_power, t("Disconnect"), t("Disconnect and let traffic out")) { model.onDisconnect() } else apps,
        ) else listOf(
            test,
            Action(R.drawable.ic_speedometer, if (model.speedTesting) t("Testing…") else t("Speed test"), t("Test speed"), !busy && !model.speedTesting && testing == null, model.speedTesting) {
                if (h.status == Status.On) model.testConnection() else quickest(s).let { ids -> if (ids.size > 1) speeds = ids else if (ids.isNotEmpty()) model.test(ids, "speed") }
            },
            if (h.status == Status.On && focus.live?.warp != null) Action(R.drawable.ic_arrow_path_rounded_square, t("New IP"), t("New IP address")) { model.newWarpIp() }
            else if (s.subs.isNotEmpty()) s.subs.any { x -> x.updating }.let { updating -> Action(R.drawable.ic_arrow_path, if (updating) t("Updating…") else t("Update"), t("Update your subscriptions"), !updating, updating) { model.updateSubs(null) } }
            else warp,
            apps,
        )
    }
    val feel = rememberFeel()
    Capped(1.3f) {
        // Room for two lines on a phone, so a longer label in one state doesn't move the button above.
        val high = if (LocalWindowInfo.current.containerDpSize.width < 600.dp) 72.dp else 64.dp
        Row(modifier.fillMaxWidth().height(IntrinsicSize.Min), Arrangement.spacedBy(JOIN)) {
            all.forEachIndexed { i, a ->
                JoinedButton(i == 0, i == all.lastIndex, 20.dp, MaterialTheme.colorScheme.surfaceContainer, LocalContentColor.current, Modifier.weight(1f).fillMaxHeight().heightIn(min = high), a.label, a.enabled, { feel.step(); a.onClick() }) {
                    ActionFace(a.icon, a.text, MaterialTheme.colorScheme.onSurfaceVariant, a.working)
                }
            }
        }
    }
    speeds?.let { ids -> SpeedSheet(ids, s.servers.any { it.real?.ok == true }, { speeds = null }) { model.test(it, "speed") } }
}

/** The servers worth a speed test, the quickest first: the ones that answered, or all of them while none is tested. */
internal fun quickest(s: Snapshot) = s.servers.usable().let { all -> all.filter { it.real?.ok == true }.byDelay().ifEmpty { all } }.map { it.id }

@Composable
private fun Quick(model: AppModel, h: HomeState, focus: Focus, pick: Pick, titled: Boolean, side: PaddingValues) {
    val here = (focus.shown ?: focus.best)?.id
    val fastest = !focus.idle || pick.server != null
    val best = remember(h.s.servers, here, fastest, focus.best) { quickOf(h.s.servers, setOfNotNull(here, focus.best?.id.takeIf { fastest })) }
    if (best.isEmpty() && (!fastest || focus.best == null || focus.best.id == here)) return
    Column {
        if (titled) Row(Modifier.fillMaxWidth().padding(side).height(44.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(t("Quick switch"), Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.titleMedium)
            val press = remember { MutableInteractionSource() }
            Row(Modifier.squish(press).clickable(press, null, role = Role.Button) { model.open(Tab.Servers) }.heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.primary) {
                    Text(t("All {n}", "n" to h.s.servers.size), style = MaterialTheme.typography.labelLarge)
                    Glyph(R.drawable.ic_chevron_right_mini, size = 18.dp)
                }
            }
        }
        val row = rememberLazyListState()
        val first = best.firstOrNull()?.id
        // A card that comes in before the others stays in view, unless the row was scrolled by hand.
        val scrolled = remember { booleanArrayOf(false) }
        LaunchedEffect(row) { snapshotFlow { row.isScrollInProgress }.collect { if (!it) scrolled[0] = row.canScrollBackward } }
        LaunchedEffect(first, fastest) { if ((h.race != null || !scrolled[0]) && !row.isScrollInProgress) row.requestScrollToItem(0) }
        // The first coin lines up with the panels above it.
        val apart = (HOP - coinSize(titled)) / 2
        LazyRow(Modifier.fillMaxWidth(), row, contentPadding = LocalLayoutDirection.current.let { way -> PaddingValues(start = side.calculateStartPadding(way) - apart, end = side.calculateEndPadding(way) - apart) }) {
            // Connect already goes there while nothing else is picked.
            if (fastest) item("fastest") {
                Hop(Modifier, focus.best, t("Fastest"), h.race, titled, true) { model.use(Pick(focus.scope)) }
            }
            itemsIndexed(best, { _, server -> server.id }) { i, server ->
                // A country is named once. More servers in it go by their own names.
                val place = server.land?.takeIf { land -> server.warp == null && best.indexOfFirst { it.land == land && it.warp == null } == i }
                Hop(Modifier.animateItem(tween(200), spring(.75f, 300f), tween(120)), server, place?.let(::countryName) ?: unbroken(flagged(server.name).second), h.race, titled, false) { model.use(Pick(server.group, server.id)) }
            }
        }
    }
}

/** The least width of a place in Quick switch. A longer name takes more. */
private val HOP = 76.dp

private fun coinSize(tall: Boolean) = if (tall) 56.dp else 48.dp

/** A place one tap away, as the coin it is on the map, with its delay hanging from it. [lead] is the fastest of all. */
@Composable
private fun Hop(modifier: Modifier, server: Server?, name: String, race: Race?, tall: Boolean, lead: Boolean, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val type = MaterialTheme.typography
    val ink = LocalInk.current
    val press = remember { MutableInteractionSource() }
    val feel = rememberFeel()
    val waiting = race != null && !race.speed && !race.over && if (lead) race.answered.isEmpty() else race.answered.none { it.id == server?.id } && server?.id !in race.failed
    val delay = server?.real.answered
    val size = coinSize(tall)
    val turn = round(1100, waiting)
    val edge = scheme.primary
    Column(
        modifier.widthIn(HOP, 124.dp).squish(press).clickable(press, null, onClickLabel = t("Connect"), role = Role.Button) { feel.press(); onClick() }.padding(vertical = 4.dp)
            .clearAndSetSemantics { contentDescription = joined(if (lead) t("Fastest server") else server?.let { iso(flagged(it.name).second) }.orEmpty(), delay?.let { iso(ms(it)) } ?: t("Not tested")) },
        Arrangement.spacedBy(if (tall) 6.dp else 4.dp), Alignment.CenterHorizontally,
    ) {
        Box(Modifier.size(size + 8.dp, size + 14.dp), Alignment.TopCenter) {
            Box(
                Modifier.size(size + 8.dp).drawBehind {
                    if (turn != null) drawArc(edge, turn.value, 100f, false, Offset(1.dp.toPx(), 1.dp.toPx()), Size(this.size.width - 2.dp.toPx(), this.size.height - 2.dp.toPx()), style = Stroke(2.dp.toPx(), cap = StrokeCap.Round))
                },
                Alignment.Center,
            ) {
                if (lead) Box(Modifier.size(size).clip(CircleShape).background(scheme.primary), Alignment.Center) { Glyph(R.drawable.ic_bars, size = size * .44f, tint = scheme.onPrimary) }
                else if (server != null) Coin(server, size)
            }
            androidx.compose.animation.AnimatedVisibility(
                delay != null && !waiting, Modifier.align(Alignment.BottomCenter).wrapContentSize(unbounded = true),
                enter = scaleIn(spring(.6f, 420f), .5f) + fadeIn(tween(90)), exit = scaleOut(tween(110), .6f) + fadeOut(tween(110)),
            ) {
                Text(
                    iso(ms(delay ?: 0)),
                    Modifier.border(1.dp, ink.pinEdge, CircleShape).padding(1.dp).background(if (ink.dark) scheme.surfaceContainerHighest else Color.White, CircleShape).padding(horizontal = 7.dp, vertical = 1.dp),
                    if ((delay ?: 0) >= SLOW) ink.slow else scheme.onSurface, style = type.labelSmall.tabular, maxLines = 1, softWrap = false,
                )
            }
        }
        Text(name, Modifier.padding(horizontal = 7.dp), if (lead) scheme.primary else scheme.onSurface, textAlign = TextAlign.Center, style = type.labelMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

/** Text here is large already, so with the system's text size it grows only up to [most]. */
@Composable
private fun Capped(most: Float, content: @Composable () -> Unit) {
    val density = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(density.density, minOf(density.fontScale, most)), content = content)
}

@Composable
private fun canPass(model: AppModel): Boolean {
    val settings by Engine.settings.collectAsState()
    return model.problem?.filtered == true && (settings["fragment"] as? kotlinx.serialization.json.JsonPrimitive)?.content != "true"
}

private fun canUpdate(s: Snapshot, pick: Pick) = s.subs.any { it.name == pick.group } || s.subs.isNotEmpty() && pick.group.isEmpty()

/** The first screen of a new install. Most people arrive with a link already copied, so pasting it leads. */
@Composable
private fun Start(model: AppModel, s: Snapshot, low: Boolean, modifier: Modifier, room: PaddingValues) {
    val context = LocalContext.current
    val scroll = rememberScrollState()
    Column(modifier.padding(room), Arrangement.spacedBy(16.dp)) {
        Column(Modifier.weight(1f, fill = false).fadeEnd(scroll).verticalScroll(scroll), Arrangement.spacedBy(16.dp)) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(t("Bring your servers"), Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineLarge)
                Text(t("Paste a subscription or links from your provider, or scan a QR code."), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyLarge)
            }
            Panel {
                if (s.warpScan?.let { it.running && !it.background } == true) Box(Modifier.cell().padding(16.dp, 10.dp)) { WarpButton(model, s, Modifier.fillMaxWidth()) }
                else SettingRow(t("No servers?"), note = t("Find a WARP connection"), icon = R.drawable.ic_cloud) { model.findWarp() }
                SettingRow(t("Other ways to add servers"), note = t("QR code, picture, file or typing"), icon = R.drawable.ic_plus) { model.adding = true }
            }
        }
        Capped(1.3f) { MainButton(if (model.busy) t("Adding…") else t("Paste from the clipboard"), Modifier.fillMaxWidth().heightIn(min = if (low) 56.dp else 68.dp), R.drawable.ic_clipboard, !model.busy) { model.paste(clipboard(context)) } }
    }
}

/** On a tablet the servers sit beside the map, so changing one never leaves Home. */
@Composable
private fun Nearby(model: AppModel, h: HomeState, pick: Pick, modifier: Modifier, below: Dp) {
    val live = if (h.status == Status.Off) null else h.s.conn.liveId ?: h.s.conn.targetId
    val servers = remember(h.s.servers) { h.s.servers.usable().byDelay() }
    Column(modifier) {
        Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(start = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(t("Servers"), Modifier.weight(1f).semantics { heading() }, textAlign = readingSide(), style = MaterialTheme.typography.headlineSmall)
            Text(t("{n} servers", "n" to servers.size), Modifier.padding(end = 4.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
        }
        LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(bottom = below), verticalArrangement = Arrangement.spacedBy(JOIN)) {
            itemsIndexed(servers, { _, it -> it.id }) { i, server ->
                ServerRow(server, if (live == server.id) h.status else null, pick.server == server.id, i == 0, i == servers.lastIndex) { model.use(Pick(server.group, server.id)) }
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
