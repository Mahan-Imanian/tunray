// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.ui.platform.LocalWindowInfo
import android.content.Intent
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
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
import app.tunray.android.vpn.Tunnel
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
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
    var menuServer by remember { mutableStateOf<Server?>(null) }
    var menuGroup by remember { mutableStateOf<Group?>(null) }
    val groups = remember(s.servers, s.subs) { groupsOf(s) }
    val live = if (status == Status.Off) null else s.conn.liveId ?: s.conn.targetId

    Column(Modifier.fillMaxSize()) {
        TopBar(t("Servers")) {
            if (s.servers.isNotEmpty()) {
                IconAction(if (searching) R.drawable.ic_x else R.drawable.ic_search, if (searching) t("Close search") else t("Search servers")) {
                    searching = !searching
                    query = ""
                }
                val testing = s.testing?.takeIf { !it.background }
                if (testing == null) IconAction(R.drawable.ic_gauge, t("Test all")) { model.test(null) }
                else IconAction(R.drawable.ic_x, t("Stop the test")) { model.run { Engine.request("cancel_test") } }
            }
            IconAction(R.drawable.ic_plus, t("Add servers")) { model.adding = true }
        }
        s.testing?.takeIf { !it.background && it.total > 0 }?.let { test ->
            Column(Modifier.align(Alignment.CenterHorizontally).widthIn(max = 720.dp).padding(horizontal = 20.dp).padding(bottom = 8.dp), Arrangement.spacedBy(6.dp)) {
                Text(
                    t("Testing {done} of {total}", "done" to test.done, "total" to test.total),
                    style = MaterialTheme.typography.bodySmall.tabular, color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                LinearProgressIndicator({ test.done.toFloat() / test.total }, Modifier.fillMaxWidth(), drawStopIndicator = {})
            }
        }
        if (searching) {
            OutlinedTextField(
                query, { query = it }, Modifier.fillMaxWidth().padding(horizontal = 16.dp).padding(bottom = 8.dp),
                placeholder = { Text(t("Name, group or protocol")) }, leadingIcon = { Glyph(R.drawable.ic_search, size = 20.dp) },
                singleLine = true, shape = RoundedCornerShape(16.dp),
            )
        }
        if (groups.isEmpty()) {
            Empty(R.drawable.ic_server, t("No servers yet"), t("Paste a subscription or links from your provider, or scan a QR code.")) {
                MainButton(t("Add servers"), icon = R.drawable.ic_plus) { model.adding = true }
            }
            return@Column
        }
        val found = groups.map { g -> g to g.servers.filter { it.matches(query) }.byDelay() }.filter { (g, list) -> query.isBlank() && (g.sub != null || list.isNotEmpty()) || list.isNotEmpty() }
        if (found.isEmpty()) {
            Empty(R.drawable.ic_search, t("Nothing matches"), t("No server has “{query}” in its name, group or protocol.", "query" to query))
            return@Column
        }
        LazyColumn(Modifier.weight(1f).align(Alignment.CenterHorizontally).widthIn(max = 720.dp), contentPadding = PaddingValues(16.dp, 4.dp, 16.dp, 24.dp)) {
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
                            ServerRow(server, live == server.id, status, pick.server == server.id, { model.pick(Pick(server.group, server.id)) }) { menuServer = server }
                        }
                    }
                }
            }
        }
    }
    menuServer?.let { ServerSheet(model, it, live == it.id) { menuServer = null } }
    menuGroup?.let { GroupSheet(model, it) { menuGroup = null } }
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
            Glyph(if (open) R.drawable.ic_chevron_down else R.drawable.ic_chevron_right, size = 18.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
            Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
                Text(
                    groupName(g.name), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium,
                    maxLines = 1, overflow = TextOverflow.Ellipsis,
                )
                Text(groupNote(g), style = MaterialTheme.typography.bodySmall, color = if (g.sub?.error != null) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant)
                quota(g.sub)?.let { LinearProgressIndicator({ it }, Modifier.fillMaxWidth().padding(top = 4.dp, end = 8.dp), drawStopIndicator = {}) }
            }
        }
        IconAction(R.drawable.ic_ellipsis_vertical, t("More for {name}", "name" to iso(groupName(g.name))), onClick = onMenu)
    }
}

private fun quota(sub: Sub?): Float? {
    val total = sub?.info?.total?.takeIf { it > 0 } ?: return null
    return (((sub.info.upload ?: 0) + (sub.info.download ?: 0)).toFloat() / total).coerceIn(0f, 1f)
}

private fun groupNote(g: Group): String {
    val parts = mutableListOf(t("{n} servers", "n" to g.servers.size))
    val sub = g.sub ?: return parts[0]
    if (sub.updating) return t("Updating…")
    if (sub.error != null) return t("The last update failed")
    val info = sub.info
    if (info?.total != null && info.total > 0) {
        parts += t("{used} of {total} used", "used" to iso(bytes((info.upload ?: 0) + (info.download ?: 0))), "total" to iso(bytes(info.total)))
    }
    if (info?.expire != null) {
        val days = (info.expire * 1000 - System.currentTimeMillis()) / 86_400_000
        parts += if (days < 0) t("expired") else t("{n} days left", "n" to days)
    }
    return parts.joinToString(" · ")
}

@Composable
private fun Mark(on: Boolean, live: Boolean) {
    val scheme = MaterialTheme.colorScheme
    val color = if (live) LocalSignal.current.go else scheme.primary
    Box(Modifier.size(22.dp).clip(CircleShape).background(if (on || live) color else scheme.surfaceContainerHighest), Alignment.Center) {
        if (on || live) Glyph(R.drawable.ic_check, size = 14.dp, tint = if (live) scheme.surfaceContainerLow else scheme.onPrimary)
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
    Glyph(R.drawable.ic_zap, size = 20.dp, tint = MaterialTheme.colorScheme.primary)
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ServerRow(server: Server, live: Boolean, status: Status, picked: Boolean, onPick: () -> Unit, onMenu: () -> Unit) {
    val width = LocalWindowInfo.current.containerDpSize.width
    val says = if (live) statusName(status) else if (server.vpnOnly) t("Windows only") else null
    Row(
        Modifier.fillMaxWidth()
            .semantics {
                selected = picked
                if (says != null) stateDescription = says
            }
            .combinedClickable(enabled = true, role = Role.RadioButton, onLongClickLabel = t("More"), onLongClick = onMenu) { if (server.vpnOnly) onMenu() else onPick() }
            .heightIn(min = 64.dp).padding(start = 16.dp, top = 10.dp, bottom = 10.dp),
        Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
    ) {
        Mark(picked, live && status == Status.On)
        Column(Modifier.weight(1f), Arrangement.spacedBy(1.dp)) {
            Text(server.name, style = MaterialTheme.typography.bodyLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(
                listOfNotNull(says, server.kind().takeIf { says == null || width >= 400.dp }, server.speed?.bytesPerSec?.let { iso(speed(it).replace(' ', '\u00a0').replace("/", "\u2060/\u2060")) }).joinToString(" · "),
                style = MaterialTheme.typography.bodySmall, maxLines = if (server.speed == null) 1 else 2, overflow = TextOverflow.Ellipsis,
                color = if (live) LocalSignal.current.goText else MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        if (!server.vpnOnly) Delay(server.real, signal = width >= 350.dp)
        IconAction(R.drawable.ic_ellipsis_vertical, t("More for {name}", "name" to iso(server.name)), tint = MaterialTheme.colorScheme.onSurfaceVariant, onClick = onMenu)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Sheet(onClose: () -> Unit, title: String, note: String? = null, content: @Composable ColumnScope.() -> Unit) = ModalBottomSheet(
    onDismissRequest = onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = MaterialTheme.colorScheme.surfaceContainerLow, contentColor = MaterialTheme.colorScheme.onSurface,
) {
    Column(Modifier.fillMaxWidth().navigationBarsPadding().padding(bottom = 12.dp)) {
        Column(Modifier.padding(horizontal = 20.dp).padding(bottom = 8.dp), Arrangement.spacedBy(2.dp)) {
            Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (note != null) Text(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        content()
    }
}

@Composable
private fun ServerSheet(model: AppModel, server: Server, live: Boolean, onClose: () -> Unit) {
    var renaming by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf(false) }
    val context = LocalContext.current
    if (renaming) {
        AskText(t("Rename"), server.name, onClose) { name -> model.run { Engine.request("rename_server") { put("id", server.id); put("name", name) } } }
        return
    }
    if (removing) {
        Confirm(t("Remove {name}?", "name" to iso(server.name)), null, t("Remove"), onClose) { model.run { Engine.request("remove") { put("ids", JsonArray(listOf(JsonPrimitive(server.id)))) } } }
        return
    }
    val tested = server.testedAt?.let { t("Tested {when}", "when" to ago(it, System.currentTimeMillis())) }
    val why = server.real?.reason?.takeIf { server.real.failed }?.let { t(it) }
    Sheet(onClose, server.name, listOfNotNull(server.kind(), tested, why, if (server.vpnOnly) t("OpenVPN servers work in TunRay for Windows only") else null).joinToString(" · ")) {
        fun act(work: () -> Unit) = { onClose(); work() }
        if (!server.vpnOnly) {
            if (live) SettingRow(t("Disconnect"), icon = R.drawable.ic_power, trailing = {}, onClick = act { Tunnel.disconnect(context.applicationContext) })
            else SettingRow(t("Connect"), icon = R.drawable.ic_power, trailing = {}, onClick = act { model.pick(Pick(server.group, server.id)); model.open(Tab.Home); if (Tunnel.status.value == Status.Off) model.connect() })
            SettingRow(t("Test delay"), icon = R.drawable.ic_gauge, trailing = {}, onClick = act { model.test(listOf(server.id)) })
            SettingRow(t("Test download speed"), note = t("Downloads up to 10 MB"), icon = R.drawable.ic_arrow_down, trailing = {}, onClick = act { model.test(listOf(server.id), "speed") })
            SettingRow(t("Share link"), icon = R.drawable.ic_share_2, trailing = {}, onClick = act {
                model.run {
                    val links = Engine.request("export_links") { put("ids", JsonArray(listOf(JsonPrimitive(server.id)))) }.jsonObject["links"]?.jsonArray.orEmpty()
                    val link = links.firstOrNull()?.jsonPrimitive?.content
                    if (link == null) model.say(t("This server has no share link"))
                    else context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, link), null))
                }
            })
        }
        SettingRow(t("Rename"), icon = R.drawable.ic_pencil, trailing = {}) { renaming = true }
        SettingRow(t("Remove"), icon = R.drawable.ic_trash_2, danger = true) { removing = true }
    }
}

@Composable
private fun GroupSheet(model: AppModel, g: Group, onClose: () -> Unit) {
    var renaming by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf(false) }
    val sub = g.sub
    if (renaming && sub != null) {
        AskText(t("Rename"), sub.name, onClose) { name -> model.run { Engine.request("edit_sub") { put("id", sub.id); put("name", name) } } }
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
    val updated = sub?.updatedAt?.let { t("Updated {when}", "when" to ago(it, System.currentTimeMillis())) }
    Sheet(onClose, groupName(g.name), listOfNotNull(t("{n} servers", "n" to g.servers.size), updated, sub?.error?.let { t(it) }).joinToString(" · ")) {
        fun act(work: () -> Unit) = { onClose(); work() }
        if (g.servers.isNotEmpty()) SettingRow(t("Test this group"), icon = R.drawable.ic_gauge, trailing = {}, onClick = act { model.test(g.servers.map { it.id }) })
        if (sub != null) {
            SettingRow(t("Update now"), icon = R.drawable.ic_refresh_cw, trailing = {}, onClick = act { model.updateSubs(sub.id) })
            SwitchRow(t("Update automatically"), sub.auto) { on -> onClose(); model.run { Engine.request("edit_sub") { put("id", sub.id); put("auto", on) } } }
            SettingRow(t("Rename"), icon = R.drawable.ic_pencil, trailing = {}) { renaming = true }
        }
        SettingRow(t("Remove"), icon = R.drawable.ic_trash_2, danger = true) { removing = true }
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
