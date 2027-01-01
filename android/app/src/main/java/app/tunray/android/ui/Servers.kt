// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.VisibilityThreshold
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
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
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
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
import kotlinx.coroutines.delay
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
    var opened by rememberSaveable { mutableStateOf<String?>(null) }
    var seeking by rememberSaveable { mutableStateOf(false) }
    var sorting by remember { mutableStateOf(false) }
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
    val found = remember(s.servers, places, query, show, only, tapped) {
        s.servers.filter { (only == null || it.group == only) && it.matches(query) && (it.shows(show) || it.id in tapped) }.sortedBy { places[it.id] ?: Int.MAX_VALUE }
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
    // It connects, as it does on Home, and Home shows how it goes.
    val use = { to: Pick ->
        if (onShow == null) model.open(Tab.Home)
        model.use(to)
    }
    val within = groups.firstOrNull { it.name == only }
    val listed = within?.servers ?: s.servers
    val side = Modifier.fillMaxWidth().padding(horizontal = 16.dp)
    val idle = status.idle
    // On top stands the server in use, or the fastest of what is shown.
    val lead = if (live != null) s.servers.firstOrNull { it.id == live } else listed.usable().byDelay().let { all -> all.firstOrNull { it.real?.ok == true } ?: all.firstOrNull() }
    val feel = rememberFeel()

    Column(modifier) {
        if (groups.isEmpty()) {
            TopBar(t("Servers"), max = 1200.dp)
            Empty(R.drawable.ic_server_stack, t("No servers yet"), t("Paste a subscription or links from your provider, or scan a QR code."), Modifier.padding(bottom = room)) {
                MainButton(t("Add servers"), icon = R.drawable.ic_plus) { model.adding = true }
            }
            return@Column
        }
        Box(Modifier.weight(1f).fillMaxWidth()) {
            val page = rememberBackdrop()
            LazyColumn(Modifier.fillMaxSize().under(page).background(MaterialTheme.colorScheme.background).holding { held = it }, listState, PaddingValues(top = HEAD, bottom = room + 24.dp)) {
                if (picked.isEmpty() && query.isBlank() && s.servers.isNotEmpty()) item("lead", "lead") {
                    Lead(
                        lead, if (live != null) status else null, s.conn.since, lead != null && opened == LEAD, beat.takeIf { lead != null && lead.id in waiting }, side.padding(start = 8.dp, end = 8.dp),
                        onPick = { if (live == null && lead?.vpnOnly == false) use(Pick(lead.group, lead.id)) else { feel.step(); opened = if (opened == LEAD) null else LEAD } },
                        onOpen = { feel.step(); opened = if (opened == LEAD) null else LEAD }, onTest = { lead?.let(::ping) }, onMore = { menuServer = lead },
                    )
                }
                if (picked.isEmpty() && s.servers.isNotEmpty()) item("duo", "duo") {
                    val count = running?.let { iso("${it.done} / ${it.total}") }
                    Duo(
                        Half(if (status == Status.Connecting) R.drawable.ic_x_mark else R.drawable.ic_power, actionName(status)) { if (idle) use(Pick(only.orEmpty())) else model.onDisconnect() },
                        if (running != null) Half(R.drawable.ic_x_mark, count.orEmpty(), t("Stop") + ", " + count, busy = true) { model.run { Engine.request("cancel_test") } }
                        else Half(R.drawable.ic_signal, t("Test all {n}", "n" to listed.size), if (within != null) t("Test this group") else t("Test servers")) { test(within?.servers?.map { it.id }) },
                        side.padding(top = 12.dp), floating = true, ended = !idle,
                    )
                }
                if (groups.size > 1) item("tabs", "tabs") { GroupTabs(groups, only, side.padding(top = 14.dp)) { feel.step(); only = it } }
                item("order", "order") {
                    Row(side.padding(top = 4.dp).heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                        val press = remember { MutableInteractionSource() }
                        val by = orderName(order) + if (show == Show.All) "" else " · " + showName(show)
                        Row(Modifier.squish(press).clickable(press, null, role = Role.Button) { sorting = true }.semantics { contentDescription = t("Sort: {by}", "by" to by) }.heightIn(min = 48.dp).padding(horizontal = 8.dp), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
                            Text(by, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.titleSmall)
                            Glyph(R.drawable.ic_chevron_down_mini, size = 18.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        Box(Modifier.weight(1f), Alignment.CenterEnd) { within?.let { GroupNote(it) } }
                        IconAction(R.drawable.ic_speedometer, t("Test speed"), tint = MaterialTheme.colorScheme.onSurfaceVariant) { speedTest(listed) }
                        if (within != null) IconAction(R.drawable.ic_ellipsis_vertical, t("More for {name}", "name" to iso(groupName(within.name))), tint = MaterialTheme.colorScheme.onSurfaceVariant) { tapped = emptySet(); menuGroup = within }
                    }
                }
                if (show == Show.Failed && failed > 0) item("clear", "clear") {
                    QuietButton(t("Remove {n} not answering", "n" to failed), side.padding(bottom = 8.dp), R.drawable.ic_trash, danger = true) { removingFailed = true }
                }
                if (found.isEmpty()) item("none", "none") {
                    if (query.isBlank()) Empty(R.drawable.ic_funnel, t("Nothing matches"), t("No server fits this filter.")) { QuietButton(t("Show all")) { show = Show.All; only = null } }
                    else Empty(R.drawable.ic_magnifying_glass, t("Nothing matches"), t("No server has “{query}” in its name, group or protocol.", "query" to iso(query)))
                }
                itemsIndexed(found, { _, it -> it.id }, { _, _ -> "server" }) { i, server ->
                    val selecting = picked.isNotEmpty()
                    val opens = !selecting && onShow == null && !server.vpnOnly
                    ServerRow(
                        server, if (live == server.id) status else null, pick.server == server.id, i == 0, i == found.lastIndex,
                        Modifier.zIndex((((server.testedAt ?: 0) - since).coerceAtLeast(0) / 1000f)).animateItem(null, spring(.9f, 380f, IntOffset.VisibilityThreshold), null).then(side),
                        order == Order.Speed, beat.takeIf { server.id in waiting }, s.testing?.kind == "speed", if (selecting) server.id in picked else null, shown == server.id, onShow != null,
                        open = if (opens) opened == server.id else null,
                        onOpen = { feel.step(); opened = if (opened == server.id) null else server.id },
                        onSelect = { feel.edge(); opened = null; picked = picked.toggle(server.id) },
                        onTest = { ping(server) },
                        onMenu = { if (onShow != null) onShow(server.id) else menuServer = server },
                        onConnect = { if (live == server.id) model.onDisconnect() else use(Pick(server.group, server.id)) },
                    ) {
                        if (selecting) picked = picked.toggle(server.id)
                        // Beside the list a tap only shows the details, and connecting is the button there.
                        else if (onShow != null) onShow(server.id)
                        else if (server.vpnOnly) menuServer = server
                        // The one in use has nothing to connect to, and a tap never disconnects.
                        else if (live == server.id) { feel.step(); opened = if (opened == server.id) null else server.id }
                        else use(Pick(server.group, server.id))
                    }
                }
            }
            val ground = MaterialTheme.colorScheme.background
            Box(Modifier.fillMaxWidth().height(HEAD + 12.dp).background(Brush.verticalGradient(.6f to ground, 1f to ground.copy(alpha = 0f))))
            if (picked.isNotEmpty()) Picking(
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
            ) else Head(query, seeking, page, { seeking = it; if (!it) query = "" }, { model.adding = true }) { query = it }
        }
    }
    if (sorting) Sheet({ sorting = false }, t("Sort by")) {
        Picks(Order.entries.map { it to orderName(it) }, order, { sorting = false }) { order = it }
        if (Show.entries.any { it != Show.All && s.servers.any { x -> x.shows(it) } }) {
            Box(Modifier.padding(horizontal = 16.dp)) { SectionTitle(t("Which servers")) }
            Picks(Show.entries.map { it to showName(it) + "  " + iso(s.servers.count { x -> x.shows(it) }.toString()) }, show, { sorting = false }) { show = it }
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

/** Room for the page's name and its buttons, which float over the list. */
private val HEAD = 64.dp
private const val LEAD = "lead"

private fun orderName(order: Order) = when (order) {
    Order.Delay -> t("By ping")
    Order.Speed -> t("By speed")
    Order.Newest -> t("Highest number in the name first")
    Order.Name -> t("By name")
    Order.Given -> t("As the provider lists them")
}

private fun showName(show: Show) = when (show) {
    Show.All -> t("All")
    Show.Working -> t("Working")
    Show.Failed -> t("No answer")
    Show.Untested -> t("Untested")
}

@Composable
private fun Head(query: String, seeking: Boolean, page: Backdrop, onSeek: (Boolean) -> Unit, onAdd: () -> Unit, onQuery: (String) -> Unit) {
    Row(Modifier.fillMaxWidth().height(HEAD).padding(start = 24.dp, end = 16.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        if (seeking) {
            val focus = remember { FocusRequester() }
            LaunchedEffect(Unit) { if (query.isEmpty()) focus.requestFocus() }
            BackHandler { onSeek(false) }
            SearchField(query, t("Search servers"), t("Search servers"), Modifier.weight(1f).focusRequester(focus)) { onQuery(it) }
            if (query.isEmpty()) Box(Modifier.size(48.dp).glass(24.dp, page)) { IconAction(R.drawable.ic_x_mark, t("Close search")) { onSeek(false) } }
        } else {
            val style = MaterialTheme.typography.displaySmall
            Text(t("Servers"), Modifier.weight(1f).semantics { heading() }, style = style, maxLines = 1, autoSize = WholeWords(style.fontSize.value))
            Row(Modifier.glass(24.dp, page)) {
                IconAction(R.drawable.ic_magnifying_glass, t("Search servers")) { onSeek(true) }
                IconAction(R.drawable.ic_plus, t("Add servers"), onClick = onAdd)
            }
        }
    }
}

/** The delay of the server on top, as large as it matters, with its name under it. The arrow opens what else can be done. */
@Composable
private fun Lead(server: Server?, state: Status?, since: Long?, open: Boolean, beat: State<Float>?, modifier: Modifier, onPick: () -> Unit, onOpen: () -> Unit, onTest: () -> Unit, onMore: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val name = server?.let { flagged(it.name).second }
    Column(modifier.fillMaxWidth().padding(top = 4.dp)) {
        val delay = server?.real.answered
        Box(Modifier.heightIn(min = 72.dp), Alignment.BottomStart) {
            if (beat != null) Reaching(64.dp)
            else if (delay != null) Big(delay)
            else Text(if (server?.real?.failed == true) t("No answer") else t("Not tested"), color = scheme.onSurfaceVariant, style = MaterialTheme.typography.displaySmall)
        }
        if (server == null || name == null) return@Column
        val press = remember { MutableInteractionSource() }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Row(
                Modifier.weight(1f, fill = false).squish(press).clickable(press, null, onClickLabel = if (state == null) t("Connect") else if (open) t("Collapse") else t("Expand"), role = Role.Button, onClick = onPick).heightIn(min = 48.dp),
                Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
            ) {
                ServerFlag(server, grown(28.dp, 1.25f))
                FlowRow(Modifier.weight(1f, fill = false), Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
                    Text(unbroken(name), textAlign = readingSide(), style = MaterialTheme.typography.titleLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    Text(if (state != null) statusName(state) else t("Fastest"), color = scheme.primary, style = MaterialTheme.typography.titleLarge, maxLines = 1)
                    if (state == Status.On && since != null) Clock(since)
                }
            }
            Arrow(open, name, onOpen)
        }
        Unfold(open) {
            Row(Modifier.fillMaxWidth().padding(bottom = 4.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                Plain(R.drawable.ic_signal, t("Test ping"), t("Test {name}", "name" to iso(name)), beat == null, onTest)
                Plain(R.drawable.ic_ellipsis_vertical, t("More"), t("More for {name}", "name" to iso(name)), true, onMore)
            }
        }
    }
}

@Composable
private fun Big(delay: Int) {
    val density = LocalDensity.current
    // It's large already, so the system's text size only adds a little.
    CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(1.15f))) {
        Figure(ms(delay), MaterialTheme.typography.displayLarge.copy(fontSize = 72.sp, lineHeight = 76.sp, fontWeight = FontWeight(750)), if (delay >= SLOW) LocalInk.current.slow else LocalContentColor.current)
    }
}

/** Opens what else can be done with a server. It's a button of its own, since a tap on the server connects. */
@Composable
private fun Arrow(open: Boolean, name: String, onOpen: () -> Unit) {
    val turn by animateFloatAsState(if (open) 180f else 0f, tween(240, easing = Ease), label = "turn")
    val press = remember { MutableInteractionSource() }
    val says = (if (open) t("Collapse") else t("Expand")) + ", " + iso(name)
    Box(Modifier.squish(press).clickable(press, null, role = Role.Button, onClick = onOpen).semantics { contentDescription = says }.size(48.dp), Alignment.Center) {
        Glyph(R.drawable.ic_chevron_down_mini, Modifier.graphicsLayer { rotationZ = turn }, 22.dp, LocalContentColor.current.copy(alpha = .65f))
    }
}

@Composable
private fun Unfold(open: Boolean, content: @Composable () -> Unit) =
    AnimatedVisibility(open, enter = expandVertically(tween(260, easing = Ease)) + fadeIn(tween(180, 60)), exit = shrinkVertically(tween(200, easing = Ease)) + fadeOut(tween(100))) { content() }

@Composable
private fun Plain(icon: Int, text: String, label: String, enabled: Boolean, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    val feel = rememberFeel()
    Row(
        Modifier.squish(press).raised(CircleShape).clickable(press, null, enabled, role = Role.Button) { feel.press(); onClick() }.heightIn(min = 48.dp)
            .clearAndSetSemantics { contentDescription = label }.padding(start = 16.dp, end = 20.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        Glyph(icon, size = 20.dp, tint = MaterialTheme.colorScheme.primary)
        Text(text, style = MaterialTheme.typography.titleSmall)
    }
}

/** All servers, or those of one group, in one capsule. */
@Composable
private fun GroupTabs(groups: List<Group>, only: String?, modifier: Modifier, onPick: (String?) -> Unit) {
    val scroll = rememberScrollState()
    val scheme = MaterialTheme.colorScheme
    Box(modifier) {
        Row(Modifier.glass(28.dp).padding(4.dp).clip(CircleShape).fadeSide(scroll).horizontalScroll(scroll).selectableGroup()) {
            for ((name, words) in listOf<Pair<String?, String>>(null to t("All")) + groups.map { it.name to groupName(it.name) }) {
                val on = name == only
                val press = remember(name) { MutableInteractionSource() }
                Box(
                    Modifier.squish(press).then(if (on) Modifier.chosen(CircleShape) else Modifier).selectable(on, press, null, role = Role.Tab) { onPick(name) }.heightIn(min = 48.dp).widthIn(min = 48.dp).padding(horizontal = 18.dp),
                    Alignment.Center,
                ) { Text(words, Modifier.widthIn(max = 180.dp), if (on) chosenInk() else scheme.onSurfaceVariant, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis) }
            }
        }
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

/** One server in a list. [state] is set for the one in use, [selected] while several are being picked, and [open] where an arrow shows what else can be done. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun ServerRow(
    server: Server, state: Status?, picked: Boolean, first: Boolean, last: Boolean, modifier: Modifier = Modifier,
    bySpeed: Boolean = false, beat: State<Float>? = null, measuring: Boolean = false, selected: Boolean? = null, shown: Boolean = false, pane: Boolean = false, open: Boolean? = null,
    onSelect: (() -> Unit)? = null, onTest: () -> Unit = {}, onMenu: (() -> Unit)? = null, onConnect: () -> Unit = {}, onOpen: () -> Unit = {}, onPick: () -> Unit,
) {
    val says = if (state != null) statusName(state) else if (server.vpnOnly) t("Windows only") else if (picked) t("Your choice") else null
    val press = remember { MutableInteractionSource() }
    val scheme = MaterialTheme.colorScheme
    val (_, name) = remember(server.name) { flagged(server.name) }
    val large = largeText() || LocalWindowInfo.current.containerDpSize.width < 350.dp
    val live = state != null
    val fill by animateColorAsState(if (selected == true || selected == null && shown) scheme.surfaceContainerHighest else scheme.surfaceContainer, tween(200, easing = Ease), label = "row")
    val edge = scheme.onSurface.copy(alpha = .08f)
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val quiet = scheme.onSurfaceVariant
    Column(
        modifier.fillMaxWidth().clip(stackedShape(first, last, 26.dp, 0.dp)).background(fill).drawBehind {
            val inset = 74.dp.toPx()
            if (!last) drawRect(edge, Offset(if (rtl) 0f else inset, size.height - 1.dp.toPx()), Size(size.width - inset, 1.dp.toPx()))
        },
    ) {
        Row(
            Modifier.fillMaxWidth().squish(press)
                .semantics {
                    this.selected = selected ?: picked
                    if (says != null) stateDescription = says
                }
                .combinedClickable(
                    press, null, onClickLabel = if (selected != null) t("Select") else if (open != null && live) if (open) t("Collapse") else t("Expand") else if (server.vpnOnly || pane) t("Details") else t("Connect"),
                    role = if (selected != null) Role.Checkbox else Role.Button, onLongClickLabel = if (onSelect != null) t("Select") else null, onLongClick = onSelect,
                ) { onPick() }
                .heightIn(min = 72.dp).padding(start = 16.dp, top = 8.dp, end = if (open != null) 4.dp else 14.dp, bottom = 8.dp),
            Arrangement.spacedBy(if (open != null) 8.dp else 14.dp), Alignment.CenterVertically,
        ) {
            val face = grown(44.dp, 1.25f)
            if (selected != null) Box(Modifier.size(face), Alignment.Center) { Checkbox(selected, null, Modifier.size(24.dp)) } else ServerFlag(server, face)
            Column(Modifier.weight(1f)) {
                Text(unbroken(name), textAlign = readingSide(), style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
                if (says != null) Text(says, color = if (live || picked) scheme.primary else quiet, style = MaterialTheme.typography.labelMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (!server.vpnOnly && large) Value(server, bySpeed, beat, measuring, quiet, false)
            }
            if (!server.vpnOnly && !large) Value(server, bySpeed, beat, measuring, quiet, true)
            if (open != null) Arrow(open, name, onOpen)
        }
        if (open != null) Unfold(open) {
            Row(Modifier.fillMaxWidth().padding(start = 14.dp, end = 6.dp, bottom = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                Duo(
                    Half(R.drawable.ic_power, if (live) actionName(state) else t("Connect"), onClick = onConnect),
                    Half(R.drawable.ic_signal, if (beat != null) t("Testing…") else t("Test ping"), t("Test {name}", "name" to iso(name)), beat == null && server.real?.result != "unsupported", beat != null, onTest),
                    Modifier.weight(1f), 58.dp, ended = live,
                )
                if (onMenu != null) IconAction(R.drawable.ic_ellipsis_vertical, t("More for {name}", "name" to iso(name)), tint = quiet, onClick = onMenu)
            }
        }
    }
}

/** Delay and speed, the one the list is sorted by first and larger. [column] puts them over each other. */
@Composable
private fun Value(server: Server, bySpeed: Boolean, beat: State<Float>?, measuring: Boolean, quiet: Color, column: Boolean) {
    val now by remember(server.id) { Engine.speedNow.map { live -> live?.takeIf { it.id == server.id }?.bytesPerSec } }.collectAsState(null)
    val noUdp by remember { Engine.state.map { it.noUdp }.distinctUntilChanged() }.collectAsState(Engine.state.value.noUdp)
    val speed = (now?.takeIf { it > 0 } ?: server.speed?.bytesPerSec?.takeIf { beat == null || !measuring })?.let { iso("${mbps(it)}\u00a0${unit("Mbps")}") }
    val second = MaterialTheme.typography.labelMedium.tabular
    val both = @Composable {
        if (noUdp && server.needsUdp && beat == null) Text(t("Needs UDP"), color = quiet, style = MaterialTheme.typography.labelMedium, maxLines = 1)
        else if (beat != null && measuring) {
            if (speed == null) Delay(null, beat = beat) else Text(speed, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.titleSmall.tabular, maxLines = 1)
            if (server.real != null) Delay(server.real, bars = false, style = second)
        } else if (bySpeed && speed != null) {
            Text(speed, color = if (now != null) MaterialTheme.colorScheme.primary else Color.Unspecified, style = MaterialTheme.typography.titleSmall.tabular, maxLines = 1)
            Delay(server.real, bars = false, style = second)
        } else {
            val delay = server.real.answered
            if (beat != null || delay == null) Delay(server.real, beat = beat, bars = beat != null)
            else Figure(ms(delay), MaterialTheme.typography.titleLarge.copy(fontSize = 20.sp), if (delay >= SLOW) LocalInk.current.slow else MaterialTheme.colorScheme.onSurface)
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
