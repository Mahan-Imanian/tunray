// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.VisibilityThreshold
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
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
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Checkbox
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import app.tunray.android.Group
import app.tunray.android.Order
import app.tunray.android.Pick
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Race
import app.tunray.android.Show
import app.tunray.android.Status
import app.tunray.android.byDelay
import app.tunray.android.bytes
import app.tunray.android.engine.Conn
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Sub
import app.tunray.android.engine.Testing
import app.tunray.android.flagged
import app.tunray.android.groupsOf
import app.tunray.android.iso
import app.tunray.android.kind
import app.tunray.android.matches
import app.tunray.android.mbps
import app.tunray.android.planOf
import app.tunray.android.raceOf
import app.tunray.android.ranked
import app.tunray.android.shows
import app.tunray.android.speed
import app.tunray.android.speedRaceOf
import app.tunray.android.t
import app.tunray.android.unbroken
import app.tunray.android.underTest
import app.tunray.android.unit
import app.tunray.android.vpn.Tunnel
import app.tunray.android.way
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.map
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/** The parts of the state this screen shows, so byte counts and health checks don't redraw a long list. */
private fun trimmed(s: Snapshot) = Snapshot(s.servers, Conn(s.conn.phase, s.conn.liveId, s.conn.targetId, since = s.conn.since), s.testing, subs = s.subs)

@Composable
fun ServersScreen(model: AppModel, wide: Boolean) {
    val s by rememberState(::trimmed)
    val status by Tunnel.status.collectAsState()
    val pick by Prefs.pick.collectAsState()
    ServersContent(model, s, status, pick, wide)
}

@Composable
fun ServersContent(model: AppModel, s: Snapshot, status: Status, pick: Pick, wide: Boolean = false) {
    var shownId by rememberSaveable { mutableStateOf<String?>(null) }
    val live = if (status == Status.Off) null else s.conn.liveId ?: s.conn.targetId
    val empty = s.servers.isEmpty() && s.subs.isEmpty()
    val beside = wide && LocalWindowInfo.current.containerDpSize.width >= 960.dp && s.servers.isNotEmpty()
    if (!beside) return ServerList(model, s, status, pick, live, if (empty) Modifier.fillMaxSize() else Modifier.fillMaxSize().wrapContentWidth().widthIn(max = 720.dp), null, null)
    Row(Modifier.fillMaxSize().padding(end = 16.dp), Arrangement.spacedBy(8.dp)) {
        val shown = remember(s.servers, shownId, live, pick) { listOf(shownId, live, pick.server).firstNotNullOfOrNull { id -> s.servers.firstOrNull { it.id == id } } ?: s.servers.first() }
        ServerList(model, s, status, pick, live, Modifier.weight(1f).fillMaxHeight(), shown.id) { shownId = it }
        Box(Modifier.width(380.dp).fillMaxHeight().padding(top = 8.dp, bottom = LocalRoom.current.calculateBottomPadding() + 8.dp).clip(RoundedCornerShape(28.dp)).background(MaterialTheme.colorScheme.surfaceContainer)) {
            ServerPane(model, shown, live == shown.id, Modifier.fillMaxSize())
        }
    }
}

/** [onShow] is set when a server's details have their own place on the screen, and [shown] is the one there. */
@Composable
private fun ServerList(model: AppModel, s: Snapshot, status: Status, pick: Pick, live: String?, modifier: Modifier, shown: String?, onShow: ((String) -> Unit)?) {
    val since = remember(s.testing == null) { System.currentTimeMillis() - 300 }
    // Servers tested by a tap on their own ping. They show it in their rows, which stay where they are until it has been read.
    var tapped by remember { mutableStateOf(setOf<String>()) }
    val race = rememberRace(remember(s, since, tapped) { if (tapped.isEmpty()) raceOf(s, since) ?: speedRaceOf(s, since) else null })
    val waiting = remember(s, since) { underTest(s, since, Engine.asked[s.testing?.kind].orEmpty()) }
    LaunchedEffect(tapped, s.testing == null) {
        if (tapped.isEmpty() || s.testing != null) return@LaunchedEffect
        delay(REST)
        tapped = emptySet()
    }
    val beat = rememberBeat(waiting.isNotEmpty())
    var held by remember { mutableStateOf(false) }
    var query by rememberSaveable { mutableStateOf("") }
    var only by rememberSaveable { mutableStateOf<String?>(null) }
    var closed by rememberSaveable { mutableStateOf(listOf<String>()) }
    var order by rememberSaveable { mutableStateOf(Order.Delay) }
    var show by rememberSaveable { mutableStateOf(Show.All) }
    var picked by rememberSaveable { mutableStateOf(setOf<String>()) }
    var removingPicked by remember { mutableStateOf(false) }
    var removingFailed by remember { mutableStateOf(false) }
    var menuServer by remember { mutableStateOf<Server?>(null) }
    var menuGroup by remember { mutableStateOf<Group?>(null) }
    val context = LocalContext.current
    val groups = remember(s.servers, s.subs) { groupsOf(s) }
    // Servers and groups that went away can't stay picked.
    LaunchedEffect(groups) { if (only != null && groups.none { it.name == only }) only = null }
    LaunchedEffect(s.servers) { if (picked.isNotEmpty()) picked = picked.filter { id -> s.servers.any { it.id == id } }.toSet() }
    val places = places(s, order, waiting, if (status == Status.On) live else null, held || tapped.isNotEmpty())
    val found = remember(groups, places, query, show, only, tapped) {
        groups.filter { only == null || it.name == only }.map { g -> g to g.servers.filter { it.matches(query) && (it.shows(show) || it.id in tapped) }.sortedBy { places[it.id] ?: Int.MAX_VALUE } }
            .filter { (g, list) -> list.isNotEmpty() || query.isBlank() && show == Show.All && g.sub != null }
    }
    val failed = remember(s.servers, live) { s.servers.count { it.real?.result == "failed" && it.id != live } }
    val room = LocalRoom.current.calculateBottomPadding()
    val listState = rememberSaveable(show, order, query, only, saver = LazyListState.Saver) { LazyListState() }
    // The list would follow its first row to a new place. While results come in it stays where it's being read.
    remember(places) { places.also { if (listState.firstVisibleItemIndex > 0 && !listState.isScrollInProgress) listState.requestScrollToItem(listState.firstVisibleItemIndex, listState.firstVisibleItemScrollOffset) } }

    var asking by remember { mutableStateOf<List<String>?>(null) }
    fun test(ids: List<String>?, kind: String = "real") {
        tapped = emptySet()
        model.test(ids, kind)
    }
    fun ping(server: Server) {
        if (s.testing?.background != false || tapped.isNotEmpty()) tapped = tapped + server.id
        model.test(listOf(server.id))
    }
    fun startSpeed(ids: List<String>) {
        test(ids, "speed")
        order = Order.Speed
    }
    fun speedTest(of: List<Server>) {
        // Speed costs data, so it runs on the servers that answered; with none tested yet, on all of them.
        val can = of.filter { !it.vpnOnly }
        val ids = can.filter { it.real?.ok == true }.byDelay().ifEmpty { can }.map { it.id }
        if (ids.size > 1) asking = ids else if (ids.isNotEmpty()) startSpeed(ids)
    }
    // The delay of one server shows in its own row.
    val running = s.testing?.takeIf { !it.background && tapped.isEmpty() && (it.total != 1 || it.kind == "speed") }
    val low = LocalWindowInfo.current.containerDpSize.height < 480.dp
    // A tap connects, as it does on Home, and Home shows how it goes.
    val use = { to: Pick ->
        if (onShow == null) model.open(Tab.Home)
        model.use(to)
    }
    val within = groups.firstOrNull { it.name == only }
    val listed = within?.servers ?: s.servers
    val bar = @Composable { m: Modifier -> InUse(model, s, status, pick, m) }
    val search = @Composable { m: Modifier ->
        Row(m, Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            SearchField(query, if (largeText()) t("Search") else t("Search {n} servers", "n" to s.servers.size), t("Search servers"), Modifier.weight(1f), { Sort(order) { order = it } }) { query = it }
            AddButton { model.adding = true }
        }
    }
    val side = Modifier.fillMaxWidth().padding(horizontal = 16.dp)

    Column(modifier) {
        if (picked.isNotEmpty()) {
            Picking(
                picked.size, onClose = { picked = emptySet() },
                onDelay = { test(picked.toList()); picked = emptySet() },
                onSpeed = { speedTest(s.servers.filter { it.id in picked }); picked = emptySet() },
                onCopy = {
                    val ids = picked.toList()
                    model.run {
                        val links = Engine.request("export_links") { put("ids", JsonArray(ids.map(::JsonPrimitive))) }.jsonObject["links"]?.jsonArray.orEmpty().mapNotNull { it.jsonPrimitive.contentOrNull }
                        if (links.isEmpty()) model.say(t("This server has no share link"))
                        else {
                            copy(context, links.joinToString("\n"), secret = true)
                            if (android.os.Build.VERSION.SDK_INT < 33) model.say(t("Copied {n} links", "n" to links.size), Tone.Good)
                            picked = emptySet()
                        }
                    }
                },
                onRemove = { removingPicked = true },
            )
        } else if (s.servers.isNotEmpty() && !low) bar(Modifier.fillMaxWidth().padding(12.dp, 4.dp))
        if (groups.isEmpty()) {
            TopBar(t("Servers"), max = 1200.dp)
            Empty(R.drawable.ic_server_stack, t("No servers yet"), t("Paste a subscription or links from your provider, or scan a QR code."), Modifier.padding(bottom = room)) {
                MainButton(t("Add servers"), icon = R.drawable.ic_plus) { model.adding = true }
            }
            return@Column
        }
        if (low && s.servers.isNotEmpty()) Row(Modifier.fillMaxWidth().padding(12.dp, 4.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            if (picked.isEmpty()) bar(Modifier.weight(if (largeText()) 1.35f else 1f))
            search(Modifier.weight(1.2f))
        } else search(side.padding(top = 8.dp, bottom = 8.dp))
        val head: @Composable () -> Unit = {
            if (s.servers.isNotEmpty()) Chips(s.servers, groups, show, only, Modifier.fillMaxWidth()) { to, group -> show = to; only = group }
            if (running != null || race != null) TestProgress(running, race, side.padding(vertical = 4.dp)) { model.run { Engine.request("cancel_test") } }
            else if (s.servers.isNotEmpty()) Tests(
                side.padding(vertical = 4.dp), within, pick.server == null && pick.group == only.orEmpty(),
                onBest = { use(Pick(only.orEmpty())) }, onDelay = { test(within?.servers?.map { it.id }) }, onSpeed = { speedTest(listed) },
            )
        }
        if (found.isEmpty()) {
            head()
            if (query.isBlank()) Empty(R.drawable.ic_funnel, t("Nothing matches"), t("No server fits this filter."), Modifier.padding(bottom = room)) { QuietButton(t("Show all")) { show = Show.All; only = null } }
            else Empty(R.drawable.ic_magnifying_glass, t("Nothing matches"), t("No server has “{query}” in its name, group or protocol.", "query" to iso(query)), Modifier.padding(bottom = room))
            return@Column
        }
        Box(Modifier.weight(1f).fillMaxWidth()) {
            // Read through derivedStateOf, so scrolling only recomposes when the answer flips.
            val atTop by remember { derivedStateOf { listState.firstVisibleItemIndex == 0 } }
            LazyColumn(Modifier.fillMaxSize().holding { held = it }.fadeStart { if (listState.firstVisibleItemIndex > 0) Float.MAX_VALUE else listState.firstVisibleItemScrollOffset.toFloat() }, listState, PaddingValues(bottom = room + 24.dp)) {
                item("tools", "tools") { Column(Modifier.animateContentSize(tween(180, easing = Ease))) { head() } }
                if (show == Show.Failed && failed > 0) item("clear", "clear") {
                    QuietButton(t("Remove {n} not answering", "n" to failed), side.padding(top = 8.dp), R.drawable.ic_trash, danger = true) { removingFailed = true }
                }
                for ((g, list) in found) {
                    val open = query.isNotBlank() || g.name !in closed
                    item("head ${g.name}", "head") {
                        GroupHead(g, open, g.servers.any { it.id in waiting }, side, { test(g.servers.map { it.id }) }, { closed = if (open) closed + g.name else closed - g.name }, { g.sub?.let { model.updateSubs(it.id) } }) { tapped = emptySet(); menuGroup = g }
                    }
                    if (!open) continue
                    itemsIndexed(list, { _, it -> it.id }, { _, _ -> "server" }) { i, server ->
                        val selecting = picked.isNotEmpty()
                        ServerRow(
                            server, if (live == server.id) status else null, pick.server == server.id, i == 0, i == list.lastIndex,
                            Modifier.zIndex((((server.testedAt ?: 0) - since).coerceAtLeast(0) / 1000f)).animateItem(null, spring(.9f, 380f, IntOffset.VisibilityThreshold), null).then(side).padding(bottom = if (i == list.lastIndex) 0.dp else JOIN),
                            order == Order.Speed, beat.takeIf { server.id in waiting }, s.testing?.kind == "speed", if (selecting) server.id in picked else null, shown == server.id, onShow != null,
                            onSelect = { picked = picked.toggle(server.id) },
                            onTest = { ping(server) },
                            onMenu = { if (onShow != null) onShow(server.id) else menuServer = server },
                        ) {
                            if (selecting) picked = picked.toggle(server.id)
                            // Beside the list a tap only shows the details, and connecting is the button there.
                            else if (onShow != null) onShow(server.id)
                            else use(Pick(server.group, server.id))
                        }
                    }
                }
            }
            // Only a test that runs on while the list is read stays in sight.
            running?.takeIf { !atTop }?.let { TestProgress(it, race, Modifier.align(Alignment.BottomEnd).padding(16.dp, 0.dp, 16.dp, room + 12.dp)) { model.run { Engine.request("cancel_test") } } }
        }
    }
    asking?.let { ids -> SpeedSheet(ids, s.servers.any { it.real?.ok == true }, { asking = null }, ::startSpeed) }
    if (removingPicked) {
        // The connection in use isn't cut by a clean-up of the list.
        val ids = picked.filter { it != live }
        Confirm(t("Remove {n} servers?", "n" to ids.size), if (ids.size < picked.size) t("The one you're connected to stays.") else null, t("Remove"), { removingPicked = false }) {
            picked = emptySet()
            if (ids.isNotEmpty()) model.run { Engine.request("remove") { put("ids", JsonArray(ids.map(::JsonPrimitive))) } }
        }
    }
    if (removingFailed) {
        Confirm(t("Remove {n} servers that didn't answer?", "n" to failed), names(s.servers.filter { it.real?.result == "failed" && it.id != live }) + "\n\n" + t("The one you're connected to stays."), t("Remove"), { removingFailed = false }) {
            show = Show.All
            model.run { Engine.request("remove_failed") }
        }
    }
    menuServer?.let { ServerSheet(model, it, live == it.id) { menuServer = null } }
    menuGroup?.let { g -> GroupSheet(model, groups.firstOrNull { it.name == g.name } ?: g, { picked = g.servers.map { it.id }.toSet() }) { menuGroup = null } }
}

/** The first few names, so it's clear what goes. */
private fun names(servers: List<Server>) = servers.take(5).joinToString("\n") { iso(flagged(it.name).second) } + if (servers.size > 5) "\n" + t("and {n} more", "n" to servers.size - 5) else ""

/** Where each server stands. It follows a test the user started as results come in, but never moves a row under a finger. */
@Composable
private fun places(s: Snapshot, order: Order, waiting: Set<String>, live: String?, held: Boolean): Map<String, Int> {
    val shown = remember(order) { arrayOf(emptyMap<String, Int>()) }
    val now = remember(s.servers, order, waiting, live) { s.servers.ranked(order, waiting, live).withIndex().associate { (i, it) -> it.id to i } }
    if (shown[0].size != now.size || !held && s.testing?.background != true) shown[0] = now
    return shown[0]
}

/** Tells while a finger is on this, without taking the touch. */
private fun Modifier.holding(onChange: (Boolean) -> Unit) = pointerInput(Unit) {
    awaitEachGesture {
        awaitFirstDown(false, PointerEventPass.Initial)
        onChange(true)
        try {
            do { val event = awaitPointerEvent(PointerEventPass.Final) } while (event.changes.any { it.pressed })
        } finally {
            onChange(false)
        }
    }
}

@Composable
private fun InUse(model: AppModel, s: Snapshot, status: Status, pick: Pick, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    val idle = status == Status.Off || status == Status.Blocked
    val server = s.servers.firstOrNull { it.id == if (idle) pick.server else s.conn.liveId ?: s.conn.targetId ?: pick.server }
    val on = status == Status.On
    val fill by animateColorAsState(if (on) scheme.primaryContainer else scheme.surfaceContainer, tween(180, easing = Ease), label = "bar")
    val ink = if (on) scheme.onPrimaryContainer else scheme.onSurface
    val press = remember { MutableInteractionSource() }
    val inner = remember { MutableInteractionSource() }
    val name = server?.let { unbroken(flagged(it.name).second) } ?: t("Fastest server")
    Row(
        modifier.squish(press).clip(RoundedCornerShape(32.dp)).background(fill).clickable(press, null, onClickLabel = t("Home"), role = Role.Button) { model.open(Tab.Home) }
            .heightIn(min = 64.dp).padding(start = 18.dp, end = 8.dp),
        Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
    ) {
        CompositionLocalProvider(LocalContentColor provides ink) {
            if (server != null) ServerFlag(server, grown(32.dp, 1.25f)) else Glyph(R.drawable.ic_bars)
            Column(Modifier.weight(1f)) {
                Text(name, textAlign = readingSide(), style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis, autoSize = WholeWords(MaterialTheme.typography.titleMedium.fontSize.value, 12f))
                Row(Modifier, Arrangement.spacedBy(8.dp)) {
                    Text(statusName(status), color = if (on) ink else if (status == Status.Blocked) scheme.error else scheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium, maxLines = 1)
                    val since = s.conn.since
                    if (on && since != null) Clock(since, ink)
                }
            }
            val lead = !(idle || on)
            Box(
                Modifier.squish(inner).size(48.dp).clip(CircleShape).background(if (lead) scheme.surfaceContainerHighest else scheme.primary)
                    .clickable(inner, null, role = Role.Button) { if (idle) model.connect() else model.onDisconnect() }.clearAndSetSemantics { contentDescription = actionName(status) },
                Alignment.Center,
            ) { Glyph(if (lead) R.drawable.ic_x_mark else R.drawable.ic_power, size = 22.dp, tint = if (lead) scheme.onSurface else scheme.onPrimary) }
        }
    }
}

@Composable
internal fun AddButton(onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Box(
        Modifier.squish(press).size(56.dp).clip(CircleShape).background(MaterialTheme.colorScheme.surfaceContainerHigh).clickable(press, null, role = Role.Button, onClick = onClick).clearAndSetSemantics { contentDescription = t("Add servers") },
        Alignment.Center,
    ) { Glyph(R.drawable.ic_plus) }
}

@Composable
private fun Sort(order: Order, onOrder: (Order) -> Unit) = Box {
    var open by remember { mutableStateOf(false) }
    val orders = listOf(Order.Delay to t("Delay"), Order.Speed to t("Speed"), Order.Newest to t("Highest number in the name first"), Order.Name to t("Name"), Order.Given to t("As the provider lists them"))
    IconAction(R.drawable.ic_arrows_up_down, t("Sort: {by}", "by" to orders.first { it.first == order }.second)) { open = true }
    if (open) PickSheet(t("Sort by"), null, orders, order, { open = false }, onOrder)
}

@Composable
private fun Chips(servers: List<Server>, groups: List<Group>, show: Show, only: String?, modifier: Modifier, onPick: (Show, String?) -> Unit) {
    val scroll = rememberScrollState()
    val counts = remember(servers) { Show.entries.associateWith { o -> servers.count { it.shows(o) } } }
    Row(modifier.fadeSide(scroll).horizontalScroll(scroll).padding(horizontal = 16.dp).selectableGroup(), Arrangement.spacedBy(8.dp)) {
        for ((o, name) in listOf(Show.All to t("All"), Show.Working to t("Working"), Show.Failed to t("No answer"), Show.Untested to t("Untested"))) {
            // An empty choice only takes room, unless it's the one in use.
            val n = counts.getValue(o)
            if (o == Show.All || o == show || n > 0) Chip("$name  ${iso(n.toString())}", o == show && only == null) { onPick(o, null) }
        }
        if (groups.size > 1) for (g in groups) Chip("${groupName(g.name)}  ${iso(g.servers.size.toString())}", only == g.name) { onPick(Show.All, g.name) }
    }
}

@Composable
internal fun Chip(name: String, on: Boolean, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val press = remember { MutableInteractionSource() }
    val fill by animateColorAsState(if (on) scheme.onSurface else scheme.surfaceContainer, tween(180, easing = Ease), label = "chip")
    val corner by animateDpAsState(if (on) 18.dp else 10.dp, spring(.8f, Spring.StiffnessMedium), label = "corner")
    Box(Modifier.squish(press).selectable(on, press, null, role = Role.RadioButton, onClick = onClick).heightIn(min = 48.dp).widthIn(min = 48.dp), Alignment.Center) {
        Box(Modifier.background(fill, RoundedCornerShape(corner)).heightIn(min = 36.dp).widthIn(min = 48.dp).padding(horizontal = 15.dp), Alignment.Center) {
            Text(name, Modifier.widthIn(max = if (largeText()) 280.dp else 180.dp), if (on) scheme.surface else scheme.onSurface, style = MaterialTheme.typography.labelMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** What can be done with the whole list, or with one group while only that is shown. */
@Composable
private fun Tests(modifier: Modifier, within: Group?, best: Boolean, onBest: () -> Unit, onDelay: () -> Unit, onSpeed: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val named = within?.let { iso(groupName(it.name)) }
    val density = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(1.3f))) {
        Row(modifier.height(IntrinsicSize.Min), Arrangement.spacedBy(JOIN)) {
            val part = Modifier.weight(1f).fillMaxHeight().heightIn(min = 48.dp)
            val narrow = largeText() || LocalWindowInfo.current.containerDpSize.width < 350.dp
            val face = @Composable { icon: Int, text: String, tint: Color ->
                if (narrow) ActionFace(icon, text, tint) else Row(Modifier.fillMaxHeight().padding(horizontal = 10.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                    Glyph(icon, size = 20.dp, tint = tint)
                    Fit(text, MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold), Modifier.weight(1f, fill = false))
                }
            }
            JoinedButton(true, false, 24.dp, if (best) scheme.primaryContainer else scheme.surfaceContainerHigh, if (best) scheme.onPrimaryContainer else scheme.onSurface, part.semantics { selected = best }, if (named != null) t("Fastest in {name}", "name" to named) else t("Fastest server"), onClick = onBest) {
                face(R.drawable.ic_bars, t("Fastest"), if (best) scheme.onPrimaryContainer else scheme.primary)
            }
            JoinedButton(false, false, 24.dp, scheme.surfaceContainerHigh, scheme.onSurface, part, if (named != null) t("Test this group") else t("Test servers"), onClick = onDelay) {
                face(R.drawable.ic_signal, if (named != null) t("Test") else t("Test all"), scheme.primary)
            }
            JoinedButton(false, true, 24.dp, scheme.surfaceContainerHigh, scheme.onSurface, part, t("Test speed"), onClick = onSpeed) {
                face(R.drawable.ic_speedometer, t("Speed"), scheme.primary)
            }
        }
    }
}

/** Says what a speed test of several servers costs before it starts. The first of [ids] are the quickest. */
@Composable
internal fun SpeedSheet(ids: List<String>, tested: Boolean, onClose: () -> Unit, onStart: (List<String>) -> Unit) {
    val settings by Engine.settings.collectAsState()
    val mb = settings.number("speed_mb", 10)
    val few = tested && ids.size > FEW
    Sheet(onClose, t("Test speed"), t("Each test downloads through the server, and it counts against your data plan.")) {
        Column(Modifier.padding(16.dp, 8.dp), Arrangement.spacedBy(8.dp)) {
            if (few) MainButton(t("Fastest {n}, up to {mb} MB", "n" to FEW, "mb" to FEW * mb), Modifier.fillMaxWidth()) { onClose(); onStart(ids.take(FEW)) }
            val all = t("All {n}, up to {mb} MB", "n" to ids.size, "mb" to ids.size * mb)
            if (few) QuietButton(all, Modifier.fillMaxWidth()) { onClose(); onStart(ids) }
            else MainButton(all, Modifier.fillMaxWidth()) { onClose(); onStart(ids) }
        }
    }
}

private const val FEW = 5

/** A test while it runs, in place of its buttons. Only the button at its end stops it, so a stray tap doesn't. */
@Composable
private fun TestProgress(test: Testing?, race: Race?, modifier: Modifier, onStop: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val now = race ?: Race(test?.done ?: 0, test?.total ?: 0)
    Row(
        modifier.clip(RoundedCornerShape(24.dp)).background(scheme.surfaceContainerHigh).heightIn(min = 68.dp).padding(start = 18.dp, end = if (test == null) 18.dp else 4.dp)
            .semantics { if (now.total > 0) progressBarRangeInfo = ProgressBarRangeInfo(now.done.toFloat() / now.total, 0f..1f) },
        Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
    ) {
        Testing(now, 36.dp)
        if (test != null) IconAction(R.drawable.ic_x_mark, t("Stop"), onClick = onStop)
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun GroupHead(g: Group, open: Boolean, testing: Boolean, modifier: Modifier, onTest: () -> Unit, onToggle: () -> Unit, onUpdate: () -> Unit, onMenu: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    val name = iso(groupName(g.name))
    Row(modifier.padding(top = 4.dp).heightIn(min = 52.dp), verticalAlignment = Alignment.CenterVertically) {
        val title = @Composable { m: Modifier ->
            Row(m, Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
                Text(groupName(g.name), Modifier.weight(1f, fill = false).semantics { heading() }, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                val turn by animateFloatAsState(if (open) 0f else if (LocalLayoutDirection.current == LayoutDirection.Rtl) 90f else -90f, tween(200, easing = Ease), label = "turn")
                Glyph(R.drawable.ic_chevron_down_mini, Modifier.graphicsLayer { rotationZ = turn }, 18.dp, MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        val note = @Composable { GroupNote(g) }
        val whole = Modifier.weight(1f).squish(press).combinedClickable(press, null, onClickLabel = if (open) t("Collapse") else t("Expand"), role = Role.Button, onLongClickLabel = t("More for {name}", "name" to name), onLongClick = onMenu, onClick = onToggle).heightIn(min = 48.dp).padding(horizontal = 4.dp)
        if (largeText() || LocalWindowInfo.current.containerDpSize.width < 400.dp) Column(whole.padding(vertical = 4.dp), Arrangement.spacedBy(2.dp, Alignment.CenterVertically)) {
            title(Modifier)
            note()
        } else Row(whole, Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            title(Modifier.weight(1f))
            note()
        }
        val quiet = MaterialTheme.colorScheme.onSurfaceVariant
        if (g.servers.isNotEmpty()) {
            if (testing) Box(Modifier.size(48.dp), Alignment.Center) { Reaching() }
            else IconAction(R.drawable.ic_signal, t("Test {name}", "name" to name), tint = quiet, onClick = onTest)
        }
        // With little room for the name, updating is left to the menu.
        if (g.sub != null && (g.servers.isEmpty() || !largeText() && LocalWindowInfo.current.containerDpSize.width >= 350.dp)) {
            if (g.sub.updating) Box(Modifier.size(48.dp), Alignment.Center) { Reaching() }
            else IconAction(R.drawable.ic_arrow_path, t("Update {name}", "name" to name), tint = quiet, onClick = onUpdate)
        }
        IconAction(R.drawable.ic_ellipsis_vertical, t("More for {name}", "name" to name), tint = quiet, onClick = onMenu)
    }
}

@Composable
private fun GroupNote(g: Group) = FlowRow(Modifier, Arrangement.spacedBy(6.dp), itemVerticalAlignment = Alignment.CenterVertically) {
    val sub = g.sub
    val plan = remember(sub) { planOf(sub, System.currentTimeMillis()) }
    val style = MaterialTheme.typography.labelMedium
    when {
        sub?.updating == true -> Text(t("Updating…"), color = MaterialTheme.colorScheme.onSurfaceVariant, style = style, maxLines = 1)
        sub?.error != null -> Text(t("The last update failed"), color = MaterialTheme.colorScheme.error, style = style, maxLines = 1, overflow = TextOverflow.Ellipsis)
        plan != null -> PlanWords(plan, false)
        else -> {
            val tested = g.servers.count { it.real != null }
            val working = g.servers.count { it.real?.ok == true }
            Text(if (tested > 0) t("{ok} of {n} work", "ok" to working, "n" to g.servers.size) else t("{n} servers", "n" to g.servers.size), color = MaterialTheme.colorScheme.onSurfaceVariant, style = style, maxLines = 1)
        }
    }
}

/** Bytes used and bytes allowed. */
internal fun quota(sub: Sub?): Pair<Long, Long>? {
    val total = sub?.info?.total?.takeIf { it > 0 } ?: return null
    return (sub.info.upload ?: 0) + (sub.info.download ?: 0) to total
}

/** One server in a list. [state] is set for the one in use, and [selected] while several are being picked. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun ServerRow(
    server: Server, state: Status?, picked: Boolean, first: Boolean, last: Boolean, modifier: Modifier = Modifier,
    bySpeed: Boolean = false, beat: State<Float>? = null, measuring: Boolean = false, selected: Boolean? = null, shown: Boolean = false, pane: Boolean = false, onSelect: (() -> Unit)? = null, onTest: (() -> Unit)? = null, onMenu: (() -> Unit)? = null, onPick: () -> Unit,
) {
    val says = if (state != null) statusName(state) else if (server.vpnOnly) t("Windows only") else null
    val press = remember { MutableInteractionSource() }
    val scheme = MaterialTheme.colorScheme
    val (_, name) = remember(server.name) { flagged(server.name) }
    val narrow = LocalWindowInfo.current.containerDpSize.width < 350.dp
    val large = largeText() || narrow
    val live = state != null
    val fill by animateColorAsState(if (live) scheme.primaryContainer else if (selected == true || selected == null && shown) scheme.surfaceContainerHighest else scheme.surfaceContainer, tween(200, easing = Ease), label = "row")
    val shape = if (live) RoundedCornerShape(16.dp) else stackedShape(first, last, 16.dp, 4.dp)
    val quiet = if (live) scheme.onPrimaryContainer else scheme.onSurfaceVariant
    val test = onTest?.takeIf { selected == null && server.real?.result != "unsupported" }
    val tap = remember { MutableInteractionSource() }
    val value = @Composable { column: Boolean ->
        if (test == null) Value(server, bySpeed, beat, measuring, quiet, column)
        else Box(
            Modifier.squish(tap)
                .semantics {
                    contentDescription = t("Test {name}", "name" to iso(name))
                    stateDescription = if (beat != null) t("Testing…") else listOfNotNull(delayText(server.real), server.speed?.bytesPerSec?.let { iso("${mbps(it)} ${unit("Mbps")}") }).joinToString(" · ")
                }
                .combinedClickable(tap, null, enabled = beat == null, role = Role.Button, onLongClickLabel = if (onSelect != null) t("Select") else null, onLongClick = onSelect, onClick = test)
                .defaultMinSize(72.dp, 48.dp),
            Alignment.CenterStart,
        ) {
            // Under a name the button looks lower than the place a finger has, so the row stays short.
            Box(
                Modifier.clip(RoundedCornerShape(14.dp)).background(LocalContentColor.current.copy(alpha = .06f)).defaultMinSize(72.dp, if (column) 48.dp else 36.dp).padding(8.dp, 4.dp).clearAndSetSemantics {},
                if (column) Alignment.CenterEnd else Alignment.CenterStart,
            ) {
                if (server.real == null && server.speed == null && beat == null) Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    Glyph(R.drawable.ic_signal, size = 18.dp, tint = if (live) quiet else scheme.primary)
                    Text(t("Test"), color = if (live) quiet else scheme.primary, style = MaterialTheme.typography.labelLarge, maxLines = 1)
                } else Value(server, bySpeed, beat, measuring, quiet, column)
            }
        }
    }
    Row(
        modifier.fillMaxWidth().squish(press).background(fill, shape)
            .semantics {
                this.selected = selected ?: picked
                if (says != null) stateDescription = says
            }
            .combinedClickable(press, null, onClickLabel = if (selected != null) t("Select") else if (server.vpnOnly || pane) t("Details") else t("Connect"), role = if (selected != null) Role.Checkbox else Role.Button, onLongClickLabel = if (onSelect != null) t("Select") else null, onLongClick = onSelect) { if (server.vpnOnly && selected == null) onMenu?.invoke() else onPick() }
            .heightIn(min = 64.dp).padding(start = 16.dp, top = 8.dp, bottom = if (large && test != null) 2.dp else 8.dp),
        Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
    ) {
        CompositionLocalProvider(LocalContentColor provides if (live) scheme.onPrimaryContainer else scheme.onSurface) {
            val face = grown(32.dp, 1.25f)
            if (selected != null) Box(Modifier.size(face), Alignment.Center) { Checkbox(selected, null, Modifier.size(24.dp)) } else ServerFlag(server, face)
            Column(Modifier.weight(1f)) {
                Text(unbroken(name), textAlign = readingSide(), style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(
                    says ?: if (picked && !live) t("Your choice") else listOfNotNull(server.kind(2), server.way()).joinToString(" · "),
                    style = MaterialTheme.typography.labelMedium, maxLines = if (large) 2 else 1, overflow = TextOverflow.Ellipsis, color = if (picked && !live) scheme.primary else quiet,
                )
                if (!server.vpnOnly && large) value(false)
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (!server.vpnOnly && !large) value(true)
                if (selected == null && onMenu != null) IconAction(R.drawable.ic_ellipsis_vertical, t("More for {name}", "name" to iso(name)), Modifier.width(44.dp), tint = quiet, onClick = onMenu)
                else Spacer(Modifier.size(16.dp))
            }
        }
    }
}

/** Delay and speed, the one the list is sorted by first and larger. [column] puts them over each other. */
@Composable
private fun Value(server: Server, bySpeed: Boolean, beat: State<Float>?, measuring: Boolean, quiet: Color, column: Boolean) {
    val now by remember(server.id) { Engine.speedNow.map { live -> live?.takeIf { it.id == server.id }?.bytesPerSec } }.collectAsState(null)
    val speed = (now?.takeIf { it > 0 } ?: server.speed?.bytesPerSec?.takeIf { beat == null || !measuring })?.let { iso("${mbps(it)}\u00a0${unit("Mbps")}") }
    val second = MaterialTheme.typography.labelMedium.tabular
    val both = @Composable {
        if (beat != null && measuring) {
            if (speed == null) Delay(null, beat = beat) else Text(speed, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.titleSmall.tabular, maxLines = 1)
            if (server.real != null) Delay(server.real, bars = false, style = second)
        } else if (bySpeed && speed != null) {
            Text(speed, color = if (now != null) MaterialTheme.colorScheme.primary else Color.Unspecified, style = MaterialTheme.typography.titleSmall.tabular, maxLines = 1)
            Delay(server.real, bars = false, style = second)
        } else {
            Delay(server.real, beat = beat)
            if (speed != null) Text(speed, style = second, color = quiet, maxLines = 1)
        }
    }
    if (column) Column(horizontalAlignment = Alignment.End) { both() }
    else FlowRow(Modifier, Arrangement.spacedBy(12.dp), itemVerticalAlignment = Alignment.CenterVertically) { both() }
}

private fun Set<String>.toggle(id: String) = if (id in this) this - id else this + id

/** The top bar while servers are picked: what can be done to all of them at once. */
@Composable
private fun Picking(n: Int, onClose: () -> Unit, onDelay: () -> Unit, onSpeed: () -> Unit, onCopy: () -> Unit, onRemove: () -> Unit) {
    androidx.activity.compose.BackHandler(onBack = onClose)
    Row(
        Modifier.fillMaxWidth().wrapContentWidth().widthIn(max = 720.dp).fillMaxWidth().heightIn(min = 64.dp).padding(start = 4.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconAction(R.drawable.ic_x_mark, t("Cancel"), onClick = onClose)
        Text(t("{n} selected", "n" to n), Modifier.weight(1f).padding(start = 4.dp).semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.titleLarge.tabular, maxLines = 1)
        IconAction(R.drawable.ic_signal, t("Test delay"), onClick = onDelay)
        IconAction(R.drawable.ic_speedometer, t("Test speed"), onClick = onSpeed)
        IconAction(R.drawable.ic_document_duplicate, t("Copy links"), onClick = onCopy)
        IconAction(R.drawable.ic_trash, t("Remove"), tint = MaterialTheme.colorScheme.error, onClick = onRemove)
    }
}
