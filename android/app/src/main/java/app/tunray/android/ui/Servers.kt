// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import app.tunray.android.byDelay
import app.tunray.android.unit
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.text.TextAutoSize
import app.tunray.android.digits
import androidx.compose.foundation.lazy.LazyListState
import androidx.activity.compose.BackHandler
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.tunray.android.Group
import app.tunray.android.Order
import app.tunray.android.Pick
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Show
import app.tunray.android.Status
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
import app.tunray.android.ordered
import app.tunray.android.shows
import app.tunray.android.speed
import app.tunray.android.t
import app.tunray.android.unbroken
import app.tunray.android.vpn.Tunnel
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/** The parts of the state this screen shows, so byte counts and health checks don't redraw a long list. */
private fun trimmed(s: Snapshot) = Snapshot(s.servers, Conn(s.conn.phase, s.conn.liveId, s.conn.targetId), s.testing, subs = s.subs)

@Composable
fun ServersScreen(model: AppModel, wide: Boolean) {
    val states = remember { Engine.state.map(::trimmed).distinctUntilChanged() }
    val s by states.collectAsState(remember { trimmed(Engine.state.value) })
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
    Row(Modifier.fillMaxSize().padding(end = 16.dp), Arrangement.spacedBy(16.dp)) {
        val shown = remember(s.servers, shownId, live, pick) { listOf(shownId, live, pick.server).firstNotNullOfOrNull { id -> s.servers.firstOrNull { it.id == id } } ?: s.servers.first() }
        ServerList(model, s, status, pick, live, Modifier.weight(1f).fillMaxHeight(), shown.id) { shownId = it }
        Box(Modifier.width(380.dp).fillMaxHeight().padding(top = 8.dp, bottom = LocalRoom.current.calculateBottomPadding() + 8.dp).glass(RoundedCornerShape(32.dp))) {
            ServerPane(model, shown, live == shown.id, Modifier.fillMaxSize())
        }
    }
}

/** [onShow] is set when a server's details have their own place on the screen, and [shown] is the one there. */
@Composable
private fun ServerList(model: AppModel, s: Snapshot, status: Status, pick: Pick, live: String?, modifier: Modifier, shown: String?, onShow: ((String) -> Unit)?) {
    var query by rememberSaveable { mutableStateOf("") }
    var searching by rememberSaveable { mutableStateOf(false) }
    var closed by rememberSaveable { mutableStateOf(listOf<String>()) }
    var order by rememberSaveable { mutableStateOf(Order.Delay) }
    var show by rememberSaveable { mutableStateOf(Show.All) }
    var picked by rememberSaveable { mutableStateOf(setOf<String>()) }
    var removingPicked by remember { mutableStateOf(false) }
    var removingFailed by remember { mutableStateOf(false) }
    var menuServer by remember { mutableStateOf<Server?>(null) }
    var menuGroup by remember { mutableStateOf<Group?>(null) }
    val context = LocalContext.current
    // Servers that went away can't stay picked.
    LaunchedEffect(s.servers) { if (picked.isNotEmpty()) picked = picked.filter { id -> s.servers.any { it.id == id } }.toSet() }
    val groups = remember(s.servers, s.subs) { groupsOf(s) }
    val places = places(s, order)
    val matching = remember(s.servers, query) { if (query.isBlank()) s.servers else s.servers.filter { it.matches(query) } }
    val found = remember(groups, places, query, show) {
        groups.map { g -> g to g.servers.filter { it.matches(query) && it.shows(show) }.sortedBy { places[it.id] ?: Int.MAX_VALUE } }
            .filter { (g, list) -> list.isNotEmpty() || query.isBlank() && show == Show.All && g.sub != null }
    }
    val failed = remember(s.servers, live) { s.servers.count { it.real?.result == "failed" && it.id != live } }
    val room = LocalRoom.current.calculateBottomPadding()
    // Another choice of servers starts at its top.
    val listState = rememberSaveable(show, order, query, saver = LazyListState.Saver) { LazyListState() }

    var asking by remember { mutableStateOf<List<String>?>(null) }
    fun startSpeed(ids: List<String>) {
        model.test(ids, "speed")
        order = Order.Speed
    }
    fun speedTest(of: List<Server>) {
        // Speed costs data, so it runs on the servers that answered; with none tested yet, on all of them.
        val can = of.filter { !it.vpnOnly }
        val ids = can.filter { it.real?.ok == true }.byDelay().ifEmpty { can }.map { it.id }
        if (ids.size > 1) asking = ids else if (ids.isNotEmpty()) startSpeed(ids)
    }
    val low = LocalWindowInfo.current.containerDpSize.height < 480.dp
    // Where few rows fit, the fastest server is a button beside the filters and not a row of its own.
    val scarce = LocalWindowInfo.current.containerDpSize.height < 600.dp || largeText()
    // A tap connects, as it does on Home, and Home shows how it goes.
    val use = { to: Pick ->
        // Beside its details a server shows its state where it is.
        if (onShow == null) model.open(Tab.Home)
        model.use(to)
    }
    val anyBest = query.isBlank() && show == Show.All && s.servers.size > 1
    val anyPicked = pick.server == null && (pick.group.isEmpty() || groups.size == 1)
    val anyName = if (groups.size > 1) t("Fastest of all groups") else t("Fastest server")
    val quick: (@Composable () -> Unit)? = if (scarce && anyBest) ({ FastPill(anyName, anyPicked, true) { use(Pick()) } }) else null
    val actions = @Composable {
        if (s.servers.isNotEmpty()) {
            RoundAction(R.drawable.ic_magnifying_glass, t("Search servers")) { searching = true }
            TestMenu({ model.test(null) }) { speedTest(s.servers) }
        }
        RoundAction(R.drawable.ic_plus, t("Add servers")) { model.adding = true }
    }

    Column(modifier) {
        if (picked.isNotEmpty()) {
            Picking(
                picked.size, onClose = { picked = emptySet() },
                onDelay = { model.test(picked.toList()); picked = emptySet() },
                onSpeed = { speedTest(s.servers.filter { it.id in picked }); picked = emptySet() },
                onCopy = {
                    val ids = picked.toList()
                    model.run {
                        val links = Engine.request("export_links") { put("ids", JsonArray(ids.map(::JsonPrimitive))) }.jsonObject["links"]?.jsonArray.orEmpty().mapNotNull { it.jsonPrimitive.contentOrNull }
                        if (links.isEmpty()) model.say(t("This server has no share link"))
                        else {
                            copy(context, links.joinToString("\n"), secret = true)
                            if (android.os.Build.VERSION.SDK_INT < 33) model.say(t("Copied {n} links", "n" to links.size))
                            picked = emptySet()
                        }
                    }
                },
                onRemove = { removingPicked = true },
            )
        } else if (searching) {
            SearchBar(query, { query = it }) {
                searching = false
                query = ""
            }
        } else if (low && s.servers.isNotEmpty()) Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(start = 20.dp, end = 16.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            // On its side a phone has one row for all of this, and the rest is for servers.
            Text(t("Servers"), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge, maxLines = 1)
            Filters(matching, show, { show = it }, order, Modifier.weight(1f), quick) { order = it }
            actions()
        } else TopBar(t("Servers"), max = if (groups.isEmpty()) 1200.dp else 720.dp) { actions() }
        if (groups.isEmpty()) {
            Empty(R.drawable.ic_server_stack, t("No servers yet"), t("Paste a subscription or links from your provider, or scan a QR code."), Modifier.padding(bottom = room)) {
                MainButton(t("Add servers"), icon = R.drawable.ic_plus) { model.adding = true }
            }
            return@Column
        }
        if (s.servers.isNotEmpty() && (!low || searching || picked.isNotEmpty())) Filters(matching, show, { show = it }, order, Modifier.fillMaxWidth().padding(bottom = 4.dp), quick) { order = it }
        if (found.isEmpty()) {
            if (query.isBlank()) Empty(R.drawable.ic_funnel, t("Nothing matches"), t("No server fits this filter."), Modifier.padding(bottom = room)) { QuietButton(t("Show all")) { show = Show.All } }
            else Empty(R.drawable.ic_magnifying_glass, t("Nothing matches"), t("No server has “{query}” in its name, group or protocol.", "query" to iso(query)), Modifier.padding(bottom = room))
            return@Column
        }
        Box(Modifier.weight(1f).fillMaxWidth()) {
            // Read through derivedStateOf, so scrolling only recomposes when the answer flips.
            val atTop by remember { derivedStateOf { listState.firstVisibleItemIndex == 0 } }
            LazyColumn(Modifier.fillMaxSize(), listState, PaddingValues(8.dp, 0.dp, 8.dp, room + 24.dp)) {
                // A running test takes the place of the row for the fastest server, so the rows below stay where they are.
                val running = s.testing?.takeIf { !it.background && query.isBlank() }
                running?.let { test ->
                    item("tests", "tests") { TestProgress(test, Modifier.fillMaxWidth().padding(8.dp, 4.dp)) { model.run { Engine.request("cancel_test") } } }
                }
                if (show == Show.Failed && failed > 0) item("clear", "clear") {
                    QuietButton(t("Remove {n} not answering", "n" to failed), Modifier.fillMaxWidth().padding(8.dp, 8.dp, 8.dp, 0.dp), R.drawable.ic_trash, danger = true) { removingFailed = true }
                }
                if (anyBest && !scarce && running == null) item("any", "best") { BestRow(anyName, anyPicked) { use(Pick()) } }
                for ((g, list) in found) {
                    val open = query.isNotBlank() || g.name !in closed
                    item("head ${g.name}", "head") {
                        val best = if (groups.size > 1 && list.size > 1 && query.isBlank()) pick.server == null && pick.group == g.name else null
                        GroupHead(g, open, best, { use(Pick(g.name)) }, { closed = if (open) closed + g.name else closed - g.name }) { menuGroup = g }
                    }
                    if (!open) continue
                    items(list, { it.id }, { "server" }) { server ->
                        val selecting = picked.isNotEmpty()
                        ServerRow(
                            server, if (live == server.id) status else null, pick.server == server.id, order == Order.Speed, Modifier.animateItem(fadeInSpec = null, fadeOutSpec = null),
                            selected = if (selecting) server.id in picked else null, shown = shown == server.id, pane = onShow != null,
                            onPick = {
                                if (selecting) picked = picked.toggle(server.id)
                                // Beside the list a tap only shows the details, and connecting is the button there.
                                else if (onShow != null) onShow(server.id)
                                else use(Pick(server.group, server.id))
                            },
                            onSelect = { picked = picked.toggle(server.id) },
                        ) { if (onShow != null) onShow(server.id) else menuServer = server }
                    }
                }
            }
            // Only a test that runs on while the list is read stays in sight.
            s.testing?.takeIf { !it.background && (!atTop || query.isNotBlank()) }?.let { TestProgress(it, Modifier.align(Alignment.BottomEnd).padding(16.dp, 0.dp, 16.dp, room + 12.dp)) { model.run { Engine.request("cancel_test") } } }
        }
    }
    asking?.let { ids -> SpeedSheet(ids, s.servers.any { it.real?.ok == true }, { asking = null }, ::startSpeed) }
    if (removingPicked) {
        Confirm(t("Remove {n} servers?", "n" to picked.size), null, t("Remove"), { removingPicked = false }) {
            val ids = picked.toList()
            picked = emptySet()
            model.run { Engine.request("remove") { put("ids", JsonArray(ids.map(::JsonPrimitive))) } }
        }
    }
    if (removingFailed) {
        Confirm(t("Remove {n} servers that didn't answer?", "n" to failed), t("The one you're connected to stays."), t("Remove"), { removingFailed = false }) {
            show = Show.All
            model.run { Engine.request("remove_failed") }
        }
    }
    menuServer?.let { ServerSheet(model, it, live == it.id) { menuServer = null } }
    menuGroup?.let { g -> GroupSheet(model, groups.firstOrNull { it.name == g.name } ?: g, { picked = g.servers.map { it.id }.toSet() }) { menuGroup = null } }
}

/** Where each server stands. While a test runs this stays as it was, so rows don't move under a finger. */
@Composable
private fun places(s: Snapshot, order: Order): Map<String, Int> {
    val before = remember { arrayOf(s.servers) }
    if (s.testing == null || before[0].size != s.servers.size) before[0] = s.servers
    val servers = before[0]
    return remember(servers, order) { servers.ordered(order).withIndex().associate { (i, it) -> it.id to i } }
}

@Composable
private fun SearchBar(query: String, onChange: (String) -> Unit, onClose: () -> Unit) {
    val focus = remember { FocusRequester() }
    // Coming back to a search that already has words in it doesn't need the keyboard.
    LaunchedEffect(Unit) { if (query.isEmpty()) focus.requestFocus() }
    BackHandler(onBack = onClose)
    Row(Modifier.fillMaxWidth().heightIn(min = 64.dp).padding(horizontal = 16.dp, vertical = 6.dp).glass(RoundedCornerShape(28.dp)), verticalAlignment = Alignment.CenterVertically) {
        val style = MaterialTheme.typography.bodyLarge.copy(color = MaterialTheme.colorScheme.onSurface)
        Glyph(R.drawable.ic_magnifying_glass, Modifier.padding(start = 16.dp), 20.dp, MaterialTheme.colorScheme.onSurfaceVariant)
        BasicTextField(
            query, onChange, Modifier.weight(1f).focusRequester(focus).padding(horizontal = 12.dp, vertical = 14.dp).semantics { contentDescription = t("Search servers") },
            textStyle = style, singleLine = true, cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
            decorationBox = { field ->
                Box {
                    if (query.isEmpty()) Text(t("Name, group or protocol"), color = MaterialTheme.colorScheme.onSurfaceVariant, style = style, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    field()
                }
            },
        )
        IconAction(R.drawable.ic_x_mark, t("Close search"), onClick = onClose)
    }
}

/** What the list shows, with how many servers each choice holds, and what it's sorted by. */
@Composable
private fun Filters(servers: List<Server>, show: Show, onShow: (Show) -> Unit, order: Order, modifier: Modifier, first: (@Composable () -> Unit)?, onOrder: (Order) -> Unit) {
    var sorting by remember { mutableStateOf(false) }
    val orders = listOf(Order.Delay to t("Delay"), Order.Speed to t("Speed"), Order.Name to t("Name"))
    val counts = remember(servers) { Show.entries.associateWith { o -> servers.count { it.shows(o) } } }
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        val scroll = rememberScrollState()
        Row(Modifier.weight(1f).fadeSide(scroll).horizontalScroll(scroll).padding(start = 16.dp, end = 8.dp).selectableGroup(), Arrangement.spacedBy(8.dp)) {
            first?.invoke()
            for ((o, name) in listOf(Show.All to t("All"), Show.Working to t("Working"), Show.Untested to t("Untested"), Show.Failed to t("No answer"))) {
                // An empty choice only takes room, unless it's the one in use.
                if (o == Show.All || o == show || counts.getValue(o) > 0) FilterPill(name, counts.getValue(o), o == show) { onShow(o) }
            }
        }
        Box(Modifier.padding(end = 8.dp)) {
            val label = t("Sort: {by}", "by" to orders.first { it.first == order }.second)
            val press = remember { MutableInteractionSource() }
            val named = LocalWindowInfo.current.containerDpSize.width >= 380.dp && !largeText()
            Row(
                Modifier.squish(press).clip(RoundedCornerShape(50)).clickable(press, null, role = Role.Button) { sorting = true }.heightIn(min = 48.dp).widthIn(min = 48.dp).padding(horizontal = 12.dp)
                    .clearAndSetSemantics { contentDescription = label },
                Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally), Alignment.CenterVertically,
            ) {
                Glyph(R.drawable.ic_arrows_up_down, size = 20.dp)
                if (named) Text(orders.first { it.first == order }.second, style = MaterialTheme.typography.labelLarge, maxLines = 1)
            }
            DropdownMenu(sorting, { sorting = false }, shape = RoundedCornerShape(20.dp), containerColor = MaterialTheme.colorScheme.surfaceContainerHigh) {
                for ((o, name) in orders) DropdownMenuItem({ Text(name) }, { onOrder(o); sorting = false }, trailingIcon = { if (o == order) Glyph(R.drawable.ic_check_micro, size = 18.dp, tint = MaterialTheme.colorScheme.primary) })
            }
        }
    }
}

@Composable
private fun FilterPill(name: String, count: Int, on: Boolean, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val glass = LocalGlass.current
    val press = remember { MutableInteractionSource() }
    val fill by animateColorAsState(if (on) scheme.onSurface else glass.fill, tween(180, easing = Ease), label = "pill")
    val ink = if (on) scheme.surface else scheme.onSurface
    // The pill is 40dp high and answers to 48.
    Box(Modifier.squish(press).selectable(on, press, null, role = Role.RadioButton, onClick = onClick).heightIn(min = 48.dp), Alignment.Center) {
        Row(
            Modifier.clip(RoundedCornerShape(50)).background(fill).border(1.dp, if (on) Color.Transparent else glass.edge, RoundedCornerShape(50)).heightIn(min = 40.dp).padding(horizontal = 15.dp),
            Arrangement.spacedBy(6.dp), Alignment.CenterVertically,
        ) {
            Text(name, color = ink, style = MaterialTheme.typography.labelLarge, maxLines = 1)
            Text(digits(count), color = ink.copy(alpha = .7f), style = MaterialTheme.typography.labelMedium.tabular, maxLines = 1)
        }
    }
}

/** Tests for the whole list, named, since one of them uses the data plan. */
@Composable
private fun TestMenu(onDelay: () -> Unit, onSpeed: () -> Unit) = Box {
    var open by remember { mutableStateOf(false) }
    RoundAction(R.drawable.ic_signal, t("Test servers")) { open = true }
    DropdownMenu(open, { open = false }, shape = RoundedCornerShape(20.dp), containerColor = MaterialTheme.colorScheme.surfaceContainerHigh) {
        for ((name, icon, act) in listOf(Triple(t("Test all"), R.drawable.ic_signal, onDelay), Triple(t("Test speed"), R.drawable.ic_bolt, onSpeed))) {
            DropdownMenuItem({ Text(name) }, { open = false; act() }, leadingIcon = { Glyph(icon, size = 20.dp) })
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

/** How far a test is. It fills up as servers answer, and a tap stops it. */
@Composable
private fun TestProgress(test: Testing, modifier: Modifier, onStop: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val part by animateFloatAsState(if (test.total == 0) 0f else test.done.toFloat() / test.total, tween(300, easing = Ease), label = "part")
    Row(
        modifier.clip(RoundedCornerShape(50)).background(scheme.surfaceContainerHighest)
            .drawBehind {
                val w = size.width * part
                drawRect(scheme.primary.copy(alpha = .28f), Offset(if (layoutDirection == LayoutDirection.Rtl) size.width - w else 0f, 0f), Size(w, size.height))
            }
            .heightIn(min = 48.dp).padding(start = 18.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(if (test.total > 0) t("Testing {done} of {total}", "done" to test.done, "total" to test.total) else t("Testing…"), Modifier.weight(1f).semantics { if (test.total > 0) progressBarRangeInfo = ProgressBarRangeInfo(test.done.toFloat() / test.total, 0f..1f) }, style = MaterialTheme.typography.labelLarge.tabular, maxLines = 1, overflow = TextOverflow.Ellipsis)
        // Only this stops a long test, so a stray tap on the bar doesn't.
        IconAction(R.drawable.ic_x_mark, t("Stop"), onClick = onStop)
    }
}

/** [best] is whether the fastest of this group is picked, or null where there is nothing to choose from. */
@Composable
private fun GroupHead(g: Group, open: Boolean, best: Boolean?, onBest: () -> Unit, onToggle: () -> Unit, onMenu: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Row(Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 2.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(
            Modifier.weight(1f).squish(press).clip(RoundedCornerShape(16.dp)).clickable(press, null, onClickLabel = if (open) t("Collapse") else t("Expand"), role = Role.Button, onClick = onToggle)
                .heightIn(min = 48.dp).padding(horizontal = 12.dp, vertical = 6.dp),
            Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
        ) {
            Row(Modifier, Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
                Text(groupName(g.name), Modifier.weight(1f, fill = false).semantics { heading() }, style = MaterialTheme.typography.titleLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                val turn by animateFloatAsState(if (open) 0f else if (LocalLayoutDirection.current == LayoutDirection.Rtl) 90f else -90f, tween(200, easing = Ease), label = "turn")
                Glyph(R.drawable.ic_chevron_down_mini, Modifier.graphicsLayer { rotationZ = turn }, 20.dp, MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Text(groupNote(g, if (largeText()) "\n" else " · "), style = MaterialTheme.typography.bodySmall, color = if (g.sub?.error != null) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant)
            quota(g.sub)?.let { (used, total) ->
                val words = t("{used} of {total} used", "used" to iso(bytes(used)), "total" to iso(bytes(total)))
                val figures = @Composable { Text(iso("${bytes(used)} / ${bytes(total)}"), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelSmall.tabular, maxLines = 1) }
                Column(Modifier.clearAndSetSemantics { contentDescription = words }) {
                if (largeText()) figures()
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                LinearProgressIndicator({ (used.toFloat() / total).coerceIn(0f, 1f) }, Modifier.weight(1f).height(3.dp), color = if (used >= total * .8) LocalSignal.current.warnText else MaterialTheme.colorScheme.primary, trackColor = MaterialTheme.colorScheme.onSurface.copy(alpha = .14f), gapSize = 0.dp, drawStopIndicator = {})
                if (!largeText()) figures()
                }
                }
            }
        }
        if (best != null) {
            FastPill(t("Fastest in {name}", "name" to iso(groupName(g.name))), best, LocalWindowInfo.current.containerDpSize.width >= 350.dp && !largeText(), onBest)
        }
        IconAction(R.drawable.ic_ellipsis_vertical, t("More for {name}", "name" to iso(groupName(g.name))), tint = MaterialTheme.colorScheme.onSurfaceVariant, onClick = onMenu)
    }
}

/** Uses the fastest server of a group, or of them all. [label] is what a screen reader says. */
@Composable
private fun FastPill(label: String, on: Boolean, named: Boolean, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val glass = LocalGlass.current
    val press = remember { MutableInteractionSource() }
    val ink = if (on) onTint(scheme.primary) else scheme.onSurface
    Box(Modifier.squish(press).clickable(press, null, role = Role.Button, onClick = onClick).clearAndSetSemantics { contentDescription = label; selected = on }.heightIn(min = 48.dp).widthIn(min = 48.dp), Alignment.Center) {
        Row(
            Modifier.clip(RoundedCornerShape(50)).background(if (on) scheme.primary.copy(alpha = .14f) else glass.fill).border(1.dp, if (on) Color.Transparent else glass.edge, RoundedCornerShape(50)).heightIn(min = 36.dp).padding(horizontal = if (named) 12.dp else 9.dp),
            Arrangement.spacedBy(6.dp), Alignment.CenterVertically,
        ) {
            // Without its name the button keeps its own icon, so the tick doesn't stand alone.
            if (!on || !named) Glyph(R.drawable.ic_rocket_launch, size = 18.dp, tint = if (on) ink else scheme.primary)
            if (on) Glyph(R.drawable.ic_check_micro, size = 16.dp, tint = ink)
            if (named) Text(t("Fastest"), color = ink, style = MaterialTheme.typography.labelLarge, maxLines = 1)
        }
    }
}

/** Bytes used and bytes allowed. */
internal fun quota(sub: Sub?): Pair<Long, Long>? {
    val total = sub?.info?.total?.takeIf { it > 0 } ?: return null
    return (sub.info.upload ?: 0) + (sub.info.download ?: 0) to total
}

private fun groupNote(g: Group, join: String): String {
    val tested = g.servers.count { it.real != null }
    val working = g.servers.count { it.real?.ok == true }
    val parts = mutableListOf(if (tested > 0) t("{ok} of {n} work", "ok" to working, "n" to g.servers.size) else t("{n} servers", "n" to g.servers.size))
    val sub = g.sub ?: return parts[0]
    if (sub.updating) return t("Updating…")
    if (sub.error != null) return t("The last update failed")
    val info = sub.info
    if (info?.expire != null) {
        val days = (info.expire * 1000 - System.currentTimeMillis()) / 86_400_000
        parts += if (days < 0) t("expired") else t("{n} days left", "n" to days)
    }
    return parts.joinToString(join)
}

/** The round picture in front of a row: the server's flag, or an icon when it has none. */
@Composable
internal fun Face(flag: String?, size: Dp, icon: Int = R.drawable.ic_server_stack, tint: Color = LocalContentColor.current, picked: Boolean = false) = Box(Modifier.size(size)) {
    if (flag != null) Flag(flag, size)
    else Box(Modifier.size(size).background(MaterialTheme.colorScheme.onSurface.copy(alpha = .09f), CircleShape), Alignment.Center) { Glyph(icon, size = size * .56f / grown(1.dp).value, tint = tint) }
    // The user's choice, kept apart from the server in use, which says so in words.
    if (picked) Box(
        Modifier.align(Alignment.BottomEnd).offset(4.dp, 4.dp).size(20.dp).background(MaterialTheme.colorScheme.background, CircleShape).padding(2.dp).background(MaterialTheme.colorScheme.primary, CircleShape),
        Alignment.Center,
    ) { Glyph(R.drawable.ic_check_micro, size = 12.dp / grown(1.dp).value, tint = MaterialTheme.colorScheme.onPrimary) }
}

@Composable
private fun BestRow(title: String, on: Boolean, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Row(
        Modifier.fillMaxWidth().squish(press).semantics { selected = on }.clickable(press, null, role = Role.RadioButton, onClick = onClick).heightIn(min = 56.dp).padding(12.dp, 8.dp),
        Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
    ) {
        Face(null, grown(36.dp, 1.25f), R.drawable.ic_rocket_launch, MaterialTheme.colorScheme.primary, on)
        Text(title, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
    }
}

/** [state] is set for the server in use. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ServerRow(server: Server, state: Status?, picked: Boolean, bySpeed: Boolean, modifier: Modifier = Modifier, selected: Boolean?, shown: Boolean, pane: Boolean, onPick: () -> Unit, onSelect: () -> Unit, onMenu: () -> Unit) {
    val says = if (state != null) statusName(state) else if (server.vpnOnly) t("Windows only") else null
    val press = remember { MutableInteractionSource() }
    val scheme = MaterialTheme.colorScheme
    val (flag, name) = remember(server.name) { flagged(server.name) }
    // At large text the result goes under the name, which needs the whole width.
    val large = largeText()
    Row(
        modifier.fillMaxWidth().squish(press).clip(RoundedCornerShape(22.dp)).background(if (state != null) scheme.primary.copy(alpha = .14f) else if (selected == true || selected == null && shown) scheme.onSurface.copy(alpha = .08f) else Color.Transparent)
            .semantics {
                this.selected = selected ?: picked
                if (says != null) stateDescription = says
            }
            .combinedClickable(press, null, onClickLabel = if (selected != null) t("Select") else if (server.vpnOnly || pane) t("Details") else t("Connect"), role = if (selected != null) Role.Checkbox else Role.Button, onLongClickLabel = t("Select"), onLongClick = onSelect) { if (server.vpnOnly && selected == null) onMenu() else onPick() }
            .heightIn(min = 66.dp).padding(start = 12.dp, top = 9.dp, bottom = 9.dp),
        Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
    ) {
        val face = grown(36.dp, 1.25f)
        if (selected != null) Box(Modifier.size(face), Alignment.Center) { Checkbox(selected, null, Modifier.size(24.dp)) } else Face(flag, face, picked = picked)
        Column(Modifier.weight(1f), Arrangement.spacedBy(1.dp)) {
            Text(unbroken(name), textAlign = readingSide(), style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(
                says ?: server.kind(if (LocalWindowInfo.current.containerDpSize.width >= 350.dp) 2 else 1),
                style = MaterialTheme.typography.bodySmall, maxLines = if (large) 2 else 1, overflow = TextOverflow.Ellipsis,
                color = if (state != null) onTint(scheme.primary) else scheme.onSurfaceVariant,
            )
            if (!server.vpnOnly && large) Value(server, bySpeed, state != null, Alignment.Start)
        }
        if (!server.vpnOnly && !large) Value(server, bySpeed, state != null, Alignment.End)
        if (selected == null) IconAction(R.drawable.ic_ellipsis_vertical, t("More for {name}", "name" to iso(name)), tint = scheme.onSurfaceVariant, onClick = onMenu)
        else Spacer(Modifier.size(16.dp))
    }
}

/** Delay and speed, the one the list is sorted by on top and larger. */
@Composable
private fun Value(server: Server, bySpeed: Boolean, live: Boolean, align: Alignment.Horizontal) {
    val speed = server.speed?.bytesPerSec?.let { iso("${mbps(it)}\u00a0${unit("Mbps")}") }
    val first = MaterialTheme.typography.labelLarge.tabular
    val second = MaterialTheme.typography.labelMedium.tabular
    Column(horizontalAlignment = align, verticalArrangement = Arrangement.spacedBy(1.dp)) {
        if (bySpeed && speed != null) Text(speed, style = first, color = MaterialTheme.colorScheme.primary.let { if (live) onTint(it) else it }, maxLines = 1)
        Delay(server.real, signal = false, style = if (bySpeed && speed != null) second else first, tinted = live)
        if (!bySpeed && speed != null) Text(speed, style = second, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
    }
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
        IconAction(R.drawable.ic_bolt, t("Test speed"), onClick = onSpeed)
        IconAction(R.drawable.ic_document_duplicate, t("Copy links"), onClick = onCopy)
        IconAction(R.drawable.ic_trash, t("Remove"), tint = MaterialTheme.colorScheme.error, onClick = onRemove)
    }
}
