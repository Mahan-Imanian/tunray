// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.foundation.border
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.platform.LocalWindowInfo
import android.content.Intent
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.core.net.toUri
import androidx.compose.runtime.derivedStateOf
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.ui.text.style.TextDirection
import app.tunray.android.shows
import app.tunray.android.Show
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.Checkbox
import app.tunray.android.ordered
import app.tunray.android.Order
import app.tunray.android.mbps
import app.tunray.android.SANE_TIME
import androidx.compose.foundation.horizontalScroll
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.AssistChip
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tunray.android.Group
import app.tunray.android.Pick
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Status
import app.tunray.android.ago
import app.tunray.android.byDelay
import app.tunray.android.bytes
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Sub
import app.tunray.android.groupsOf
import app.tunray.android.iso
import app.tunray.android.kind
import app.tunray.android.matches
import app.tunray.android.speed
import app.tunray.android.t
import app.tunray.android.unbroken
import app.tunray.android.vpn.Tunnel
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put

@Composable
fun ServersScreen(model: AppModel) {
    val s by Engine.state.collectAsState()
    val status by Tunnel.status.collectAsState()
    val pick by Prefs.pick.collectAsState()
    ServersContent(model, s, status, pick)
}

@Composable
fun ServersContent(model: AppModel, s: Snapshot, status: Status, pick: Pick) {
    var query by rememberSaveable { mutableStateOf("") }
    var searching by rememberSaveable { mutableStateOf(false) }
    var closed by rememberSaveable { mutableStateOf(listOf<String>()) }
    var order by rememberSaveable { mutableStateOf(Order.Delay) }
    var show by rememberSaveable { mutableStateOf(Show.All) }
    var picked by rememberSaveable { mutableStateOf(setOf<String>()) }
    var removingPicked by remember { mutableStateOf(false) }
    val context = LocalContext.current
    // Servers that went away can't stay picked.
    LaunchedEffect(s.servers) { picked = picked.filter { id -> s.servers.any { it.id == id } }.toSet() }
    var removingFailed by remember { mutableStateOf(false) }
    var menuServer by remember { mutableStateOf<Server?>(null) }
    var menuGroup by remember { mutableStateOf<Group?>(null) }
    val groups = remember(s.servers, s.subs) { groupsOf(s) }
    val live = if (status == Status.Off) null else s.conn.liveId ?: s.conn.targetId

    Column(Modifier.fillMaxSize()) {
        if (picked.isNotEmpty()) {
            Picking(
                picked.size, onClose = { picked = emptySet() },
                onDelay = { model.test(picked.toList()); picked = emptySet() },
                onSpeed = { model.test(picked.toList(), "speed"); order = Order.Speed; picked = emptySet() },
                onCopy = {
                    val ids = picked.toList()
                    model.run {
                        val links = Engine.request("export_links") { put("ids", JsonArray(ids.map(::JsonPrimitive))) }.jsonObject["links"]?.jsonArray.orEmpty().mapNotNull { it.jsonPrimitive.contentOrNull }
                        if (links.isEmpty()) model.say(t("This server has no share link"))
                        else {
                            context.getSystemService(android.content.ClipboardManager::class.java).setPrimaryClip(android.content.ClipData.newPlainText("TunRay", links.joinToString("\n")))
                            if (android.os.Build.VERSION.SDK_INT < 33) model.say(t("Copied {n} links", "n" to links.size))
                            picked = emptySet()
                        }
                    }
                },
                onRemove = { removingPicked = true },
            )
        } else TopBar(t("Servers")) {
            // While searching the close button stays, even once the last server is gone.
            if (s.servers.isNotEmpty() || searching) {
                IconAction(if (searching) R.drawable.ic_x_mark else R.drawable.ic_magnifying_glass, if (searching) t("Close search") else t("Search servers")) {
                    searching = !searching
                    query = ""
                }
            }
            IconAction(R.drawable.ic_plus, t("Add servers")) { model.adding = true }
        }
        s.testing?.takeIf { !it.background }?.let { test ->
            Row(Modifier.align(Alignment.CenterHorizontally).widthIn(max = 720.dp).padding(start = 20.dp, end = 20.dp, bottom = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) {
                    Text(
                        if (test.total > 0) t("Testing {done} of {total}", "done" to test.done, "total" to test.total) else t("Testing…"),
                        style = MaterialTheme.typography.bodySmall.tabular, color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    LinearProgressIndicator({ if (test.total > 0) test.done.toFloat() / test.total else 0f }, Modifier.fillMaxWidth(), drawStopIndicator = {})
                }
            }
        }
        if (s.servers.isNotEmpty()) {
            val live0 = live
            Tools(s.testing?.background == false, order, show, s.servers, { show = it }, s.servers.count { it.real?.result == "failed" && it.id != live0 }, { order = it }, onDelay = { model.test(null) }, onSpeed = {
                // Speed costs data, so it runs on the servers that answered; with none tested yet, on all of them.
                val working = s.servers.filter { it.real?.ok == true && !it.vpnOnly }.map { it.id }
                model.test(working.ifEmpty { s.servers.filter { !it.vpnOnly }.map { it.id } }, "speed")
                order = Order.Speed
            }) { removingFailed = true }
        }
        if (searching) {
            OutlinedTextField(
                query, { query = it }, Modifier.fillMaxWidth().padding(horizontal = 16.dp).padding(bottom = 8.dp),
                placeholder = { Text(t("Name, group or protocol")) }, leadingIcon = { Glyph(R.drawable.ic_magnifying_glass) },
                singleLine = true, shape = RoundedCornerShape(16.dp),
            )
        }
        if (groups.isEmpty()) {
            Empty(R.drawable.ic_server_stack, t("No servers yet"), t("Paste a subscription or links from your provider, or scan a QR code.")) {
                MainButton(t("Add servers"), icon = R.drawable.ic_plus) { model.adding = true }
            }
            return@Column
        }
        val found = groups.map { g -> g to g.servers.filter { it.matches(query) && it.shows(show) }.ordered(order) }.filter { (g, list) -> query.isBlank() && show == Show.All && (g.sub != null || list.isNotEmpty()) || list.isNotEmpty() }
        if (found.isEmpty()) {
            if (query.isBlank()) Empty(R.drawable.ic_funnel, t("Nothing matches"), t("No server fits this filter.")) { QuietButton(t("Show all")) { show = Show.All } }
            else Empty(R.drawable.ic_magnifying_glass, t("Nothing matches"), t("No server has “{query}” in its name, group or protocol.", "query" to iso(query)))
            return@Column
        }
        Box(Modifier.weight(1f).fillMaxWidth()) {
        val listState = rememberLazyListState()
        // Read through derivedStateOf, so scrolling only recomposes when the answer flips.
        val atTop by remember { derivedStateOf { !listState.isScrollInProgress && listState.firstVisibleItemIndex == 0 } }
        LazyColumn(Modifier.fillMaxSize().align(Alignment.TopCenter).widthIn(max = 720.dp), state = listState, contentPadding = PaddingValues(16.dp, 4.dp, 16.dp, 96.dp)) {
            if (query.isBlank() && groups.size > 1) {
                item("any") {
                    Panel(Modifier.padding(bottom = 12.dp)) {
                        BestRow(t("Fastest of all groups"), t("TunRay tests and picks for you"), pick.server == null && pick.group.isEmpty()) { model.pick(Pick()) }
                    }
                }
            }
            for ((g, list) in found) {
                val open = query.isNotBlank() || g.name !in closed
                item("head ${g.name}") {
                    GroupHead(g, open, { closed = if (open) closed + g.name else closed - g.name }) { menuGroup = g }
                }
                if (open) {
                    val rows = if (query.isBlank() && list.size > 1) 1 else 0
                    if (rows == 1) {
                        item("best ${g.name}") {
                            Slab(first = true, last = false) {
                                BestRow(t("Fastest in this group"), t("Moves to another server when one stops answering"), pick.server == null && pick.group == g.name) { model.pick(Pick(g.name)) }
                            }
                        }
                    }
                    items(list, { it.id }) { server ->
                        val i = list.indexOf(server)
                        Slab(first = rows == 0 && i == 0, last = i == list.lastIndex) {
                            val selecting = picked.isNotEmpty()
                            ServerRow(
                                server, live == server.id, status, pick.server == server.id,
                                bySpeed = order == Order.Speed,
                                onPick = { if (selecting) picked = picked.toggle(server.id) else model.pick(Pick(server.group, server.id)) },
                                selected = if (selecting) server.id in picked else null,
                                onSelect = { picked = picked.toggle(server.id) },
                            ) { menuServer = server }
                        }
                    }
                }
            }
        }
        // The list's most used action sits where the thumb is, and turns into Stop while it runs.
        val running = s.testing?.takeIf { !it.background }
        // Once the list moves it shrinks to its icon, so it never sits on the results it brings in.
        if (picked.isEmpty()) ExtendedFloatingActionButton(
            text = { Text(if (running != null) t("Stop") else t("Test all"), style = MaterialTheme.typography.labelLarge) },
            icon = { Glyph(if (running != null) R.drawable.ic_x_mark else R.drawable.ic_signal, size = 20.dp) },
            onClick = { if (running != null) model.run { Engine.request("cancel_test") } else model.test(null) },
            modifier = Modifier.align(Alignment.BottomEnd).padding(16.dp).semantics { contentDescription = if (running != null) t("Stop") else t("Test all") },
            expanded = atTop && running == null,
            containerColor = if (running != null) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.primary,
            contentColor = if (running != null) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onPrimary,
        )
        }
    }
    if (removingPicked) {
        Confirm(t("Remove {n} servers?", "n" to picked.size), null, t("Remove"), { removingPicked = false }) {
            val ids = picked.toList()
            picked = emptySet()
            model.run { Engine.request("remove") { put("ids", JsonArray(ids.map(::JsonPrimitive))) } }
        }
    }
    if (removingFailed) {
        val n = s.servers.count { it.real?.result == "failed" && it.id != live }
        Confirm(t("Remove {n} servers that didn't answer?", "n" to n), t("The one you're connected to stays."), t("Remove"), { removingFailed = false }) {
            model.run { Engine.request("remove_failed") }
        }
    }
    menuServer?.let { ServerSheet(model, it, live == it.id) { menuServer = null } }
    menuGroup?.let { g -> GroupSheet(model, groups.firstOrNull { it.name == g.name } ?: g) { menuGroup = null } }
}

/** The actions people use most on this list, one tap away: test, sort and clear out. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Tools(busy: Boolean, order: Order, show: Show, servers: List<Server>, onShow: (Show) -> Unit, failed: Int, onOrder: (Order) -> Unit, onDelay: () -> Unit, onSpeed: () -> Unit, onRemoveFailed: () -> Unit) {
    var sorting by remember { mutableStateOf(false) }
    val names = mapOf(Order.Delay to t("Delay"), Order.Speed to t("Speed"), Order.Name to t("Name"))
    Row(
        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 4.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        // While a test runs the progress above has its Stop, so new tests wait.
        val chip: @Composable (String, Int, () -> Unit) -> Unit = { text, icon, go ->
            AssistChip(go, { Text(text, maxLines = 1) }, enabled = !busy || icon == R.drawable.ic_trash, leadingIcon = { Glyph(icon, size = 18.dp, tint = MaterialTheme.colorScheme.primary) }, shape = RoundedCornerShape(12.dp))
        }
        chip(t("Test speed"), R.drawable.ic_bolt, onSpeed)
        Box {
            AssistChip(
                { sorting = true }, { Text(t("Sort: {by}", "by" to names.getValue(order)), maxLines = 1) },
                leadingIcon = { Glyph(R.drawable.ic_arrows_up_down, size = 18.dp, tint = MaterialTheme.colorScheme.primary) },
                trailingIcon = { Glyph(R.drawable.ic_chevron_down_mini, size = 18.dp) }, shape = RoundedCornerShape(12.dp),
            )
            DropdownMenu(sorting, { sorting = false }) {
                for ((o, name) in names) DropdownMenuItem({ Text(name) }, { onOrder(o); sorting = false }, trailingIcon = { if (o == order) Glyph(R.drawable.ic_check_micro, size = 18.dp, tint = MaterialTheme.colorScheme.primary) })
            }
        }
        var showing by remember { mutableStateOf(false) }
        val shows = mapOf(Show.All to t("All"), Show.Working to t("Working"), Show.Untested to t("Untested"), Show.Failed to t("Failed"))
        Box {
            AssistChip(
                { showing = true }, { Text(if (show == Show.All) t("Show: {what}", "what" to t("All")) else t("Show: {what}", "what" to shows.getValue(show)), maxLines = 1) },
                trailingIcon = { Glyph(R.drawable.ic_chevron_down_mini, size = 18.dp) }, shape = RoundedCornerShape(12.dp),
                colors = if (show != Show.All) AssistChipDefaults.assistChipColors(containerColor = MaterialTheme.colorScheme.secondaryContainer) else AssistChipDefaults.assistChipColors(),
            )
            DropdownMenu(showing, { showing = false }) {
                for ((o, name) in shows) {
                    val count = servers.count { it.shows(o) }
                    DropdownMenuItem({ Text(name) }, { onShow(o); showing = false }, trailingIcon = { Text(iso(count.toString()), style = MaterialTheme.typography.labelMedium.tabular, color = if (o == show) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant) })
                }
            }
        }
        if (failed > 0) chip(t("Remove {n} not answering", "n" to failed), R.drawable.ic_trash, onRemoveFailed)
    }
}

/** One row of a panel that is cut into list items, so long groups scroll well. */
@Composable
private fun Slab(first: Boolean, last: Boolean, content: @Composable ColumnScope.() -> Unit) {
    val top = if (first) 16.dp else 0.dp
    val bottom = if (last) 16.dp else 0.dp
    Column(
        Modifier.fillMaxWidth().padding(bottom = if (last) 8.dp else 0.dp).clip(RoundedCornerShape(top, top, bottom, bottom)).background(MaterialTheme.colorScheme.surfaceContainerLow),
    ) {
        if (!first) Line()
        content()
    }
}

@Composable
private fun GroupHead(g: Group, open: Boolean, onToggle: () -> Unit, onMenu: () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).clickable(onClickLabel = if (open) t("Collapse") else t("Expand"), role = Role.Button, onClick = onToggle)
                .heightIn(min = 48.dp).padding(horizontal = 4.dp, vertical = 6.dp),
            Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
        ) {
            Glyph(if (open) R.drawable.ic_chevron_down_mini else R.drawable.ic_chevron_right_mini, size = 20.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
            Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
                Text(
                    groupName(g.name), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium,
                    maxLines = 1, overflow = TextOverflow.Ellipsis,
                )
                Text(groupNote(g, if (largeText()) "\n" else " · "), style = MaterialTheme.typography.bodySmall, color = if (g.sub?.error != null) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant)
                quota(g.sub)?.let { (used, total) ->
                    val words = t("{used} of {total} used", "used" to iso(bytes(used)), "total" to iso(bytes(total)))
                    val bar: @Composable (Modifier) -> Unit = { LinearProgressIndicator({ (used.toFloat() / total).coerceIn(0f, 1f) }, it, drawStopIndicator = {}) }
                    if (largeText()) bar(Modifier.fillMaxWidth().padding(top = 6.dp, end = 8.dp))
                    Row(Modifier.padding(end = 8.dp).clearAndSetSemantics { contentDescription = words }, Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
                        if (!largeText()) bar(Modifier.weight(1f))
                        Text(iso("${bytes(used)} / ${bytes(total)}"), style = MaterialTheme.typography.labelSmall.tabular, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }
        }
        IconAction(R.drawable.ic_ellipsis_vertical, t("More for {name}", "name" to iso(groupName(g.name))), onClick = onMenu)
    }
}

/** Bytes used and bytes allowed. */
private fun quota(sub: Sub?): Pair<Long, Long>? {
    val total = sub?.info?.total?.takeIf { it > 0 } ?: return null
    return (sub.info.upload ?: 0) + (sub.info.download ?: 0) to total
}

private fun groupNote(g: Group, join: String): String {
    val parts = mutableListOf(t("{n} servers", "n" to g.servers.size))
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

/** The id in a reply, whether it came bare or as {"id": …}. */
private fun kotlinx.serialization.json.JsonElement.jsonPrimitiveOrNull() = (this as? JsonPrimitive)?.contentOrNull ?: (this as? kotlinx.serialization.json.JsonObject)?.get("id")?.jsonPrimitive?.contentOrNull

/** A tick is the user's choice. A green dot is the server in use when TunRay chose it. */
@Composable
private fun Mark(on: Boolean, live: Boolean) {
    val scheme = MaterialTheme.colorScheme
    Box(Modifier.size(grown(24.dp)).clip(CircleShape).then(if (on) Modifier.background(scheme.primary) else Modifier.border(2.dp, scheme.outline, CircleShape)), Alignment.Center) {
        if (on) Glyph(R.drawable.ic_check_micro, size = 16.dp, tint = scheme.onPrimary)
        else if (live) Box(Modifier.size(grown(10.dp)).background(scheme.primary, CircleShape))
    }
}

@Composable
private fun BestRow(title: String, note: String, on: Boolean, onClick: () -> Unit) = Row(
    Modifier.fillMaxWidth().semantics { selected = on }.clickable(role = Role.RadioButton, onClick = onClick).heightIn(min = 64.dp).padding(16.dp, 10.dp),
    Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
) {
    Mark(on, false)
    Column(Modifier.weight(1f), Arrangement.spacedBy(1.dp)) {
        Text(title, style = MaterialTheme.typography.titleMedium)
        Text(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
    if (!largeText()) Glyph(R.drawable.ic_bolt, tint = MaterialTheme.colorScheme.primary)
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ServerRow(server: Server, live: Boolean, status: Status, picked: Boolean, onPick: () -> Unit, bySpeed: Boolean = false, selected: Boolean? = null, onSelect: () -> Unit = {}, onMenu: () -> Unit) {
    val width = LocalWindowInfo.current.containerDpSize.width
    val says = if (live) statusName(status) else if (server.vpnOnly) t("Windows only") else null
    Row(
        Modifier.fillMaxWidth()
            .semantics {
                this.selected = selected ?: picked
                if (says != null) stateDescription = says
            }
            .combinedClickable(enabled = true, role = if (selected != null) Role.Checkbox else Role.RadioButton, onLongClickLabel = t("Select"), onLongClick = onSelect) { if (server.vpnOnly && selected == null) onMenu() else onPick() }
            .heightIn(min = 64.dp).padding(start = 16.dp, top = 10.dp, bottom = 10.dp),
        Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
    ) {
        if (selected != null) Checkbox(selected, null, Modifier.size(24.dp)) else Mark(picked, live && status == Status.On)
        // At large text the result goes under the name, which needs the whole width.
        val large = largeText()
        Column(Modifier.weight(1f), Arrangement.spacedBy(1.dp)) {
            Text(unbroken(server.name), textAlign = readingSide(), style = MaterialTheme.typography.bodyLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(
                listOfNotNull(says, server.kind(if (width >= 400.dp) 3 else if (width >= 350.dp) 2 else 1).takeIf { says == null || width >= 400.dp }).joinToString(" · "),
                style = MaterialTheme.typography.bodySmall, maxLines = if (!large) 1 else 2, overflow = TextOverflow.Ellipsis,
                color = if (live) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (!server.vpnOnly && large) Value(server, bySpeed, Alignment.Start, width)
        }
        if (!server.vpnOnly && !large) Value(server, bySpeed, Alignment.End, width)
        if (selected == null) IconAction(R.drawable.ic_ellipsis_vertical, t("More for {name}", "name" to iso(server.name)), tint = MaterialTheme.colorScheme.onSurfaceVariant, onClick = onMenu)
        else Spacer(Modifier.size(16.dp))
    }
}

/** Delay and speed side by side in the value column, the one the list is sorted by on top and larger. */
@Composable
private fun Value(server: Server, bySpeed: Boolean, align: Alignment.Horizontal, width: androidx.compose.ui.unit.Dp) {
    val bps = server.speed?.bytesPerSec
    val speedText = bps?.let { iso("${mbps(it)}\u00a0Mbps") }
    Column(horizontalAlignment = align, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        if (bySpeed && speedText != null) {
            Text(speedText, style = MaterialTheme.typography.labelLarge.tabular, color = MaterialTheme.colorScheme.primary, maxLines = 1)
            Delay(server.real, signal = false, small = true)
        } else {
            Delay(server.real, signal = width >= 350.dp)
            if (speedText != null) Text(speedText, style = MaterialTheme.typography.labelSmall.tabular, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
        }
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

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Sheet(onClose: () -> Unit, title: String, note: String? = null, content: @Composable ColumnScope.() -> Unit) = ModalBottomSheet(
    onDismissRequest = onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = MaterialTheme.colorScheme.surfaceContainerLow, contentColor = MaterialTheme.colorScheme.onSurface,
) {
    Column(Modifier.fillMaxWidth().navigationBarsPadding()) {
        Column(Modifier.padding(horizontal = 16.dp).padding(bottom = 8.dp), Arrangement.spacedBy(2.dp)) {
            Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (note != null) Text(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        val scroll = rememberScrollState()
        Column(Modifier.fillMaxWidth().weight(1f, fill = false).fadeEnd(scroll, MaterialTheme.colorScheme.surfaceContainerLow).verticalScroll(scroll)) {
            content()
            Spacer(Modifier.height(12.dp))
        }
    }
}

@Composable
internal fun ServerSheet(model: AppModel, picked: Server, live: Boolean, onClose: () -> Unit) {
    // The sheet follows the server's results as its tests finish.
    val state by Engine.state.collectAsState()
    val server = state.servers.firstOrNull { it.id == picked.id } ?: picked
    var renaming by remember { mutableStateOf(false) }
    var editing by remember { mutableStateOf<String?>(null) }
    var removing by remember { mutableStateOf(false) }
    var qr by remember { mutableStateOf<String?>(null) }
    var trusting by remember { mutableStateOf(false) }
    val context = LocalContext.current
    val status by Tunnel.status.collectAsState()
    if (renaming) {
        AskText(t("Rename"), server.name, onClose) { name -> model.run { Engine.request("rename_server") { put("id", server.id); put("name", name) } } }
        return
    }
    editing?.let { link ->
        AskText(t("Edit link"), link, onClose) { new ->
            model.run {
                val id = Engine.request("replace_server") { put("id", server.id); put("link", new.trim()) }.jsonPrimitiveOrNull()
                // The server gets a new id, and the pick follows it.
                val pick = Prefs.pick.value
                if (id != null && pick.server == server.id) Prefs.set(pick.copy(server = id))
            }
        }
        return
    }
    if (removing) {
        Confirm(t("Remove {name}?", "name" to iso(server.name)), null, t("Remove"), onClose) { model.run { Engine.request("remove") { put("ids", JsonArray(listOf(JsonPrimitive(server.id)))) } } }
        return
    }
    qr?.let { link ->
        QrDialog(server.name, link, onClose)
        return
    }
    if (trusting) {
        TrustDialog(model, server, onClose)
        return
    }
    // Every way to pass the server on needs its link first.
    fun withLink(then: (String) -> Unit) = model.run {
        val links = Engine.request("export_links") { put("ids", JsonArray(listOf(JsonPrimitive(server.id)))) }.jsonObject["links"]?.jsonArray.orEmpty()
        val link = links.firstOrNull()?.jsonPrimitive?.content
        if (link == null) model.say(t("This server has no share link")) else then(link)
    }
    val details = listOfNotNull(server.kind(3).takeIf { it.isNotEmpty() }, server.port.takeIf { it > 0 }?.let { iso(t("Port {port}", "port" to it)) }, if (server.vpnOnly) t("OpenVPN servers work in TunRay for Windows only") else null).joinToString(" · ")
    Sheet(onClose, server.name, details) {
        fun act(work: () -> Unit) = { onClose(); work() }
        if (!server.vpnOnly) {
            Results(server, state.testing?.takeIf { !it.background }?.kind, { model.test(listOf(server.id)) }, { model.test(listOf(server.id), "speed") }, Modifier.padding(16.dp, 4.dp, 16.dp, 12.dp))
            Column(Modifier.padding(16.dp, 0.dp, 16.dp, 8.dp)) {
                if (live) QuietButton(t("Disconnect"), Modifier.fillMaxWidth(), R.drawable.ic_power, onClick = act { Tunnel.disconnect(context.applicationContext) })
                else MainButton(t("Connect"), Modifier.fillMaxWidth(), R.drawable.ic_power, onClick = act { model.pick(Pick(server.group, server.id)); model.open(Tab.Home); if (Tunnel.status.value == Status.Off) model.connect() })
            }
            if (server.warp != null) {
                if (live && status == Status.On) SettingRow(t("New IP address"), note = t("Reconnects to WARP for another address"), icon = R.drawable.ic_arrow_path, trailing = {}, onClick = act { model.newWarpIp() })
                SettingRow(t("Find what works here"), note = t("Tries the ways into WARP on this network"), icon = R.drawable.ic_cloud, trailing = {}, onClick = act { model.run { Engine.request("scan_warp") { put("id", server.id) } } })
            }
            if (server.canPin) SettingRow(t("Trust certificate"), note = t("This server's link turns certificate checks off"), icon = R.drawable.ic_shield_check, trailing = {}) { trusting = true }
            Line(16.dp)
            Row(Modifier.fillMaxWidth().padding(16.dp, 12.dp), Arrangement.spacedBy(8.dp)) {
                ShareTile(t("Copy link"), R.drawable.ic_document_duplicate, Modifier.weight(1f)) {
                    withLink { link ->
                        val clip = context.getSystemService(android.content.ClipboardManager::class.java)
                        clip.setPrimaryClip(android.content.ClipData.newPlainText("TunRay", link))
                        onClose()
                        // Android 13 and later show their own notice for a copy.
                        if (android.os.Build.VERSION.SDK_INT < 33) model.say(t("Link copied"))
                    }
                }
                ShareTile(t("QR code"), R.drawable.ic_qr_code, Modifier.weight(1f)) { withLink { qr = it } }
                ShareTile(t("Share"), R.drawable.ic_share, Modifier.weight(1f)) {
                    withLink { link -> onClose(); context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, link), null)) }
                }
            }
            Line(16.dp)
        }
        SettingRow(t("Rename"), icon = R.drawable.ic_pencil, trailing = {}) { renaming = true }
        if (!server.vpnOnly) SettingRow(t("Edit link"), note = t("Change the address, port or password"), icon = R.drawable.ic_document_text, trailing = {}) { withLink { editing = it } }
        SettingRow(t("Remove"), icon = R.drawable.ic_trash, danger = true) { removing = true }
    }
}

@Composable
internal fun GroupSheet(model: AppModel, g: Group, onClose: () -> Unit) {
    var renaming by remember { mutableStateOf(false) }
    var moving by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf(false) }
    var options by remember { mutableStateOf(false) }
    val sub = g.sub
    val context = LocalContext.current
    if (options && sub != null) {
        SubOptions(model, sub, onClose)
        return
    }
    if (renaming && sub != null) {
        AskText(t("Rename"), sub.name, onClose) { name ->
            model.run {
                Engine.request("edit_sub") { put("id", sub.id); put("name", name) }
                // The pick names the group, so it follows the new name.
                val pick = Prefs.pick.value
                if (pick.group == g.name) Prefs.set(pick.copy(group = name))
            }
        }
        return
    }
    if (moving && sub != null) {
        AskText(t("Change address"), sub.url, onClose) { url -> model.run { Engine.request("edit_sub") { put("id", sub.id); put("url", url.trim()) }; model.updateSubs(sub.id) } }
        return
    }
    if (removing && sub != null && g.servers.isNotEmpty()) {
        // A subscription can go on its own, leaving its servers as a plain group.
        Sheet(onClose, t("Remove {name}?", "name" to iso(groupName(g.name)))) {
            SettingRow(t("Remove the subscription and its servers"), note = t("Its {n} servers go too.", "n" to g.servers.size), icon = R.drawable.ic_trash, danger = true, trailing = {}) {
                onClose(); model.run { Engine.request("remove_sub") { put("id", sub.id); put("servers", true) } }
            }
            SettingRow(t("Keep the servers"), note = t("Only the subscription goes, so they stop updating"), icon = R.drawable.ic_server_stack, trailing = {}) {
                onClose(); model.run { Engine.request("remove_sub") { put("id", sub.id); put("servers", false) } }
            }
        }
        return
    }
    if (removing) {
        Confirm(t("Remove {name}?", "name" to iso(groupName(g.name))), t("Its {n} servers go too.", "n" to g.servers.size), t("Remove"), onClose) {
            model.run {
                if (sub != null) Engine.request("remove_sub") { put("id", sub.id); put("servers", true) }
                else Engine.request("remove") { put("ids", JsonArray(g.servers.map { JsonPrimitive(it.id) })) }
            }
        }
        return
    }
    // No time means it was never updated, not that it was updated in 1970.
    val updated = sub?.updatedAt?.takeIf { it > SANE_TIME }?.let { t("Updated {when}", "when" to ago(it, System.currentTimeMillis())) }
    Sheet(onClose, groupName(g.name), listOfNotNull(t("{n} servers", "n" to g.servers.size), updated, sub?.error?.let { t(it) }).joinToString(" · ")) {
        fun act(work: () -> Unit) = { onClose(); work() }
        if (g.servers.isNotEmpty()) SettingRow(t("Test this group"), icon = R.drawable.ic_signal, trailing = {}, onClick = act { model.test(g.servers.map { it.id }) })
        if (sub != null) {
            SettingRow(t("Update now"), icon = R.drawable.ic_arrow_path, trailing = {}, onClick = act { model.updateSubs(sub.id) })
            SwitchRow(t("Update automatically"), sub.auto, icon = R.drawable.ic_clock) { on -> model.run { Engine.request("edit_sub") { put("id", sub.id); put("auto", on) } } }
            SettingRow(t("Rename"), icon = R.drawable.ic_pencil, trailing = {}) { renaming = true }
            SettingRow(t("Change address"), note = t("Your provider gave you a new subscription address"), icon = R.drawable.ic_document_text, trailing = {}) { moving = true }
            SettingRow(t("Options"), note = t("User-Agent and which servers to keep"), icon = R.drawable.ic_cog_6_tooth, trailing = {}) { options = true }
            SettingRow(t("Copy the address"), icon = R.drawable.ic_document_duplicate, trailing = {}, onClick = act {
                context.getSystemService(android.content.ClipboardManager::class.java).setPrimaryClip(android.content.ClipData.newPlainText("TunRay", sub.url))
            })
            // Links the provider put in the subscription itself.
            sub.info?.supportUrl?.takeIf { it.startsWith("http") || it.startsWith("tg:") }?.let { url ->
                SettingRow(t("Provider support"), icon = R.drawable.ic_information_circle, trailing = {}, onClick = act { runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri())) } })
            }
            sub.info?.webPageUrl?.takeIf { it.startsWith("http") }?.let { url ->
                SettingRow(t("Provider website"), icon = R.drawable.ic_share, trailing = {}, onClick = act { runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri())) } })
            }
        }
        SettingRow(t("Remove"), icon = R.drawable.ic_trash, danger = true) { removing = true }
    }
}

/** How a subscription is downloaded and which of its servers stay. */
@Composable
private fun SubOptions(model: AppModel, sub: Sub, onClose: () -> Unit) {
    var agent by remember { mutableStateOf(sub.userAgent.orEmpty()) }
    var filter by remember { mutableStateOf(sub.filter.orEmpty()) }
    val badAgent = agent.length > 200 || agent.any { it.code !in 32..126 }
    val badFilter = filter.isNotBlank() && runCatching { Regex(filter.removePrefix("!")) }.isFailure
    Sheet(onClose, t("Options for {name}", "name" to iso(sub.name)), t("How TunRay downloads this subscription and which of its servers it keeps. Saving updates it once.")) {
        Column(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(12.dp)) {
            OutlinedTextField(
                agent, { agent = it }, Modifier.fillMaxWidth(), label = { Text(t("User-Agent")) }, placeholder = { Text(t("Default")) }, singleLine = true, isError = badAgent,
                supportingText = { if (badAgent) Text(t("A User-Agent can have up to 200 plain characters: English letters, digits, spaces and punctuation")) },
                textStyle = MaterialTheme.typography.bodyLarge.copy(textDirection = TextDirection.Ltr), shape = RoundedCornerShape(12.dp),
            )
            OutlinedTextField(
                filter, { filter = it }, Modifier.fillMaxWidth(), label = { Text(t("Only keep servers whose name matches")) }, placeholder = { Text("Germany|NL") }, singleLine = true, isError = badFilter,
                supportingText = { Text(if (badFilter) t("That name filter isn't a pattern TunRay can read") else t("A regular expression, case ignored. Start it with ! to drop the servers that match instead. Leave it empty to keep them all.")) },
                textStyle = MaterialTheme.typography.bodyLarge.copy(textDirection = TextDirection.Ltr), shape = RoundedCornerShape(12.dp),
            )
            MainButton(t("Save and update"), Modifier.fillMaxWidth(), enabled = !badAgent && !badFilter) {
                onClose()
                model.run {
                    Engine.request("edit_sub") { put("id", sub.id); put("user_agent", agent.trim()); put("filter", filter.trim()) }
                    model.updateSubs(sub.id)
                }
            }
        }
    }
}

@Composable
fun AskText(title: String, start: String, onClose: () -> Unit, onSave: (String) -> Unit) {
    var text by remember { mutableStateOf(start) }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(title, style = MaterialTheme.typography.titleLarge) },
        text = { OutlinedTextField(text, { text = it }, Modifier.fillMaxWidth(), singleLine = true, shape = RoundedCornerShape(12.dp)) },
        confirmButton = { TextButton({ onClose(); onSave(text.trim()) }, enabled = text.isNotBlank()) { Text(t("Save")) } },
        dismissButton = { TextButton(onClose) { Text(t("Cancel")) } },
        containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
    )
}

@Composable
fun Confirm(title: String, note: String?, yes: String, onClose: () -> Unit, onYes: () -> Unit) = AlertDialog(
    onDismissRequest = onClose,
    title = { Text(title, style = MaterialTheme.typography.titleLarge) },
    text = note?.let { { Text(it) } },
    confirmButton = { TextButton({ onClose(); onYes() }) { Text(yes, color = MaterialTheme.colorScheme.error) } },
    dismissButton = { TextButton(onClose) { Text(t("Cancel")) } },
    containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
)
