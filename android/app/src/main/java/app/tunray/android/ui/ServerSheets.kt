// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import app.tunray.android.Group
import app.tunray.android.Pick
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.SANE_TIME
import app.tunray.android.Status
import app.tunray.android.ago
import app.tunray.android.bytes
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Server
import app.tunray.android.engine.Sub
import app.tunray.android.flagged
import app.tunray.android.iso
import app.tunray.android.kind
import app.tunray.android.matches
import app.tunray.android.speed
import app.tunray.android.t
import app.tunray.android.unbroken
import app.tunray.android.vpn.Tunnel
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

private sealed interface Step {
    data object Rename : Step
    data object Remove : Step
    data object Trust : Step
    data object Warp : Step
    data object Country : Step
    data object Services : Step
    data object CleanIp : Step
    data object Entry : Step
    data class Edit(val link: String) : Step
    data class Code(val link: String) : Step
}

@Composable
internal fun ServerSheet(model: AppModel, picked: Server, live: Boolean, onClose: () -> Unit) {
    val server = now(picked)
    var step by remember { mutableStateOf<Step?>(null) }
    step?.let { StepDialog(model, server, it, onClose) } ?: Sheet(onClose, flagged(server.name).second, details(server), mark = { ServerFlag(server, 44.dp) }) {
        ServerBody(model, server, live, onClose) { step = it }
    }
}

@Composable
internal fun ServerPane(model: AppModel, picked: Server, live: Boolean, modifier: Modifier = Modifier) {
    val server = now(picked)
    var step by remember(picked.id) { mutableStateOf<Step?>(null) }
    val scroll = rememberScrollState()
    val (_, name) = flagged(server.name)
    Column(modifier.verticalScroll(scroll).padding(vertical = 12.dp)) {
        Column(Modifier.fillMaxWidth().padding(20.dp, 8.dp, 20.dp, 16.dp), Arrangement.spacedBy(4.dp)) {
            ServerFlag(server, 44.dp)
            Text(unbroken(name), Modifier.padding(top = 10.dp).semantics { heading() }, textAlign = readingSide(), style = MaterialTheme.typography.headlineSmall)
            Prose(details(server), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        }
        ServerBody(model, server, live, {}) { step = it }
    }
    step?.let { StepDialog(model, server, it) { step = null } }
}

/** The server as it is now, so its results show as its tests finish. */
@Composable
private fun now(picked: Server): Server {
    val state by Engine.state.collectAsState()
    return state.servers.firstOrNull { it.id == picked.id } ?: picked
}

private fun details(server: Server) =
    listOfNotNull(server.kind(3).takeIf { it.isNotEmpty() }?.let(::iso), server.port.takeIf { it > 0 }?.let { t("Port {port}", "port" to iso(it.toString())) }, if (server.vpnOnly) t("OpenVPN servers work in TunRay for Windows only") else null).joinToString(" · ") + (if (server.throughEntry) "\n" + t("Runs through its entry server on this network") else "") + when (server.split) {
        null -> ""
        "decoy" -> "\n" + t("It failed on this network as it was, so the network is shown an allowed site first here")
        else -> "\n" + t("It failed on this network as it was, so it connects with its TLS hello split here")
    }

@Composable
private fun StepDialog(model: AppModel, server: Server, step: Step, onClose: () -> Unit) = when (step) {
    Step.Rename -> AskText(t("Rename"), server.name, onClose) { name -> model.run { Engine.request("rename_server") { put("id", server.id); put("name", name) } } }
    is Step.Edit -> AskText(t("Edit link"), step.link, onClose, link = true) { new ->
        model.run {
            follow(server, Engine.request("replace_server") { put("id", server.id); put("link", new.trim()) }.idOrNull())
        }
    }
    Step.Remove -> Confirm(t("Remove {name}?", "name" to iso(server.name)), afterRemoving(server), t("Remove"), onClose) { model.run { Engine.request("remove") { put("ids", JsonArray(listOf(JsonPrimitive(server.id)))) } } }
    is Step.Code -> QrDialog(server.name, step.link, onClose)
    Step.Trust -> TrustDialog(model, server, onClose)
    Step.Warp -> WarpByHand(model, server, onClose)
    Step.Country -> {
        val state by Engine.state.collectAsState()
        WarpCountrySheet(model, state, state.warpCountry.orEmpty(), onClose)
    }
    Step.Services -> ServicesSheet(server, onClose)
    Step.Entry -> ServerEntrySheet(model, server, onClose)
    Step.CleanIp -> CleanIpSheet(server, { id -> follow(server, id); onClose(); model.say(t("Moved to a clean address"), Tone.Good) }, onClose)
}

private fun afterRemoving(server: Server) = if (!inUse(server)) null else if ((Engine.settings.value["auto_switch"] as? JsonPrimitive)?.content == "false") t("You're connected to it, so this also disconnects you.") else t("You're connected to it, so TunRay will move to another server.")

private fun follow(server: Server, id: String?) {
    val pick = Prefs.pick.value
    if (id != null && pick.server == server.id) Prefs.set(pick.copy(server = id))
}

@Composable
private fun ServerBody(model: AppModel, server: Server, live: Boolean, onClose: () -> Unit, onStep: (Step) -> Unit) {
    val state by Engine.state.collectAsState()
    val context = LocalContext.current
    val status by Tunnel.status.collectAsState()
    fun withLink(then: (String) -> Unit) = model.run {
        val links = Engine.request("export_links") { put("ids", JsonArray(listOf(JsonPrimitive(server.id)))) }.jsonObject["links"]?.jsonArray.orEmpty()
        val link = links.firstOrNull()?.jsonPrimitive?.content
        if (link == null) model.say(t("This server has no share link")) else then(link)
    }
    fun act(work: () -> Unit) = { onClose(); work() }
    if (!server.vpnOnly) {
        Results(server, state.testing?.takeIf { !it.background }?.kind, { model.test(listOf(server.id)) }, { model.test(listOf(server.id), "speed") }, Modifier.padding(16.dp, 4.dp, 16.dp, 12.dp))
        val why = server.real?.takeIf { it.failed }?.reason ?: server.speed?.takeIf { it.failed }?.reason
        if (why != null) Prose(t(why), Modifier.padding(20.dp, 0.dp, 20.dp, 12.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
        Column(Modifier.padding(16.dp, 0.dp, 16.dp, 8.dp)) {
            if (live) QuietButton(t("Disconnect"), Modifier.fillMaxWidth(), R.drawable.ic_power, onClick = act { Tunnel.disconnect(context.applicationContext) })
            else MainButton(t("Connect"), Modifier.fillMaxWidth(), R.drawable.ic_power, onClick = act { model.open(Tab.Home); model.use(Pick(server.group, server.id)) })
        }
        Panel(Modifier.padding(16.dp, 4.dp), fill = MaterialTheme.colorScheme.surfaceContainerHigh) {
        if (server.warp != null) {
            if (live && status == Status.On) SettingRow(t("New IP address"), note = t("Reconnects to WARP for another address"), icon = R.drawable.ic_arrow_path_rounded_square, trailing = {}, onClick = act { model.newWarpIp() })
            WarpCountryRow(state.warpCountry.orEmpty(), state.homeCountry) { onStep(Step.Country) }
            SettingRow(t("WARP options"), note = t("Transport, address, port and site name"), icon = R.drawable.ic_adjustments_vertical, trailing = {}) { onStep(Step.Warp) }
            SettingRow(t("Find what works here"), note = t("Tries the ways into WARP on this network"), icon = R.drawable.ic_cloud, trailing = {}, onClick = act { model.run { Engine.request("scan_warp") { put("id", server.id) } } })
        }
        if (remember(server, state.servers, state.subs) { entryChoices(server, state.subs, state.servers) } != null) {
            val carrier = state.servers.firstOrNull { it.id == server.entry?.id }
            SettingRow(t("Entry server"), note = entryNote(server, state.servers), icon = if (carrier != null && carrier.warp == null) R.drawable.ic_arrow_right_end_on_rectangle else R.drawable.ic_cloud) { onStep(Step.Entry) }
        }
        SettingRow(t("Check services"), note = t("Opens Telegram, YouTube, Instagram and ChatGPT through this server."), icon = R.drawable.ic_play_circle, trailing = {}) { onStep(Step.Services) }
        if (server.cdn && !live) SettingRow(t("Find a clean Cloudflare address…"), icon = R.drawable.ic_sparkles, trailing = {}) { onStep(Step.CleanIp) }
        if (server.pinned && !server.canPin && !live) SettingRow(t("Trust a new certificate…"), icon = R.drawable.ic_check_badge, trailing = {}) { onStep(Step.Trust) }
        if (server.canPin) SettingRow(t("Trust certificate"), note = t("This server's link turns certificate checks off"), icon = R.drawable.ic_check_badge, trailing = {}) { onStep(Step.Trust) }
        }
        Tiles(Modifier.padding(16.dp, 8.dp)) { part ->
            ShareTile(t("Copy link"), R.drawable.ic_document_duplicate, part) {
                withLink { link ->
                    copy(context, link, secret = true)
                    onClose()
                    // Android 13 and later show their own notice for a copy.
                    if (android.os.Build.VERSION.SDK_INT < 33) model.say(t("Link copied"), Tone.Good)
                }
            }
            ShareTile(t("QR code"), R.drawable.ic_qr_code, part) { withLink { onStep(Step.Code(it)) } }
            ShareTile(t("Share"), R.drawable.ic_share, part) {
                withLink { link -> onClose(); context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, link), null)) }
            }
        }
    }
    Panel(Modifier.padding(16.dp, 4.dp), fill = MaterialTheme.colorScheme.surfaceContainerHigh) {
    SettingRow(t("Copy the name"), icon = R.drawable.ic_clipboard_document, trailing = {}, onClick = act { copy(context, server.name) })
    SettingRow(t("Rename"), icon = R.drawable.ic_tag, trailing = {}) { onStep(Step.Rename) }
    if (!server.vpnOnly) SettingRow(t("Edit link"), note = t("Change the address, port or password"), icon = R.drawable.ic_pencil_square, trailing = {}) { withLink { onStep(Step.Edit(it)) } }
    SettingRow(t("Remove"), icon = R.drawable.ic_trash, danger = true) { onStep(Step.Remove) }
    }
}

@Composable
internal fun GroupSheet(model: AppModel, g: Group, onSelect: () -> Unit = {}, onClose: () -> Unit) {
    var renaming by remember { mutableStateOf(false) }
    var moving by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf(false) }
    var options by remember { mutableStateOf(false) }
    var entering by remember { mutableStateOf(false) }
    val sub = g.sub
    val context = LocalContext.current
    if (entering && sub != null) {
        EntrySheet(model, sub, sub.entry.orEmpty(), onClose) { id ->
            if (id != sub.entry.orEmpty()) model.run {
                Engine.request("edit_sub") { put("id", sub.id); put("entry", id) }
                model.updateSubs(sub.id)
            }
        }
        return
    }
    if (options && sub != null) {
        SubOptions(model, sub, onClose)
        return
    }
    if (renaming && sub != null) {
        AskText(t("Rename"), sub.name, onClose) { name -> model.run { Engine.request("edit_sub") { put("id", sub.id); put("name", name) } } }
        return
    }
    if (moving && sub != null) {
        AskText(t("Change address"), sub.url, onClose, link = true) { url -> model.run { Engine.request("edit_sub") { put("id", sub.id); put("url", url.trim()) }; model.updateSubs(sub.id) } }
        return
    }
    if (removing && sub != null && g.servers.isNotEmpty()) {
        Sheet(onClose, t("Remove {name}?", "name" to iso(groupName(g.name)))) {
            Panel(Modifier.padding(horizontal = 16.dp)) {
            SettingRow(t("Remove the subscription and its servers"), note = t("Its {n} servers go too.", "n" to g.servers.size), icon = R.drawable.ic_trash, danger = true, trailing = {}) {
                onClose(); model.run { Engine.request("remove_sub") { put("id", sub.id); put("servers", true) } }
            }
            SettingRow(t("Keep the servers"), note = t("Only the subscription goes, so they stop updating"), icon = R.drawable.ic_server_stack, trailing = {}) {
                onClose(); model.run { Engine.request("remove_sub") { put("id", sub.id); put("servers", false) } }
            }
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
    Sheet(onClose, groupName(g.name), listOfNotNull(t("{n} servers", "n" to g.servers.size), quota(sub)?.let { (used, total) -> t("{used} of {total} used", "used" to iso(bytes(used)), "total" to iso(bytes(total))) }, updated, sub?.error?.let { t(it) }).joinToString(" · ")) {
        fun act(work: () -> Unit) = { onClose(); work() }
        Panel(Modifier.padding(horizontal = 16.dp)) {
        if (g.servers.isNotEmpty()) SettingRow(t("Test this group"), icon = R.drawable.ic_signal, trailing = {}, onClick = act { model.test(g.servers.map { it.id }) })
        if (g.servers.isNotEmpty()) SettingRow(t("Select all"), note = t("To test, copy or remove several at once"), icon = R.drawable.ic_list_bullet, trailing = {}, onClick = act(onSelect))
        if (sub != null) {
            SettingRow(t("Update now"), icon = R.drawable.ic_arrow_path, trailing = {}, onClick = act { model.updateSubs(sub.id) })
            val now by Engine.state.collectAsState()
            val entry = now.servers.firstOrNull { it.id == sub.entry }
            SettingRow(t("Entry server"), note = if (sub.entry.isNullOrEmpty()) t("Reach its servers through WARP or another server") else entry?.let { flagged(it.name).second } ?: t("A server that is no longer in your list"), icon = if (entry != null && entry.warp == null) R.drawable.ic_arrow_right_end_on_rectangle else R.drawable.ic_cloud) { entering = true }
            SwitchRow(t("Update automatically"), sub.auto, icon = R.drawable.ic_clock) { on -> model.run { Engine.request("edit_sub") { put("id", sub.id); put("auto", on) } } }
            SettingRow(t("Rename"), icon = R.drawable.ic_tag, trailing = {}) { renaming = true }
            SettingRow(t("Change address"), note = t("Your provider gave you a new subscription address"), icon = R.drawable.ic_link, trailing = {}) { moving = true }
            SettingRow(t("Options"), note = t("User-Agent and which servers to keep"), icon = R.drawable.ic_wrench_screwdriver, trailing = {}) { options = true }
            SettingRow(t("Copy the address"), icon = R.drawable.ic_document_duplicate, trailing = {}, onClick = act {
                copy(context, sub.url, secret = true)
            })
            sub.info?.supportUrl?.takeIf { it.startsWith("http") || it.startsWith("tg:") }?.let { url ->
                SettingRow(t("Provider support"), icon = R.drawable.ic_lifebuoy, trailing = {}, onClick = act { runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri())) } })
            }
            sub.info?.webPageUrl?.takeIf { it.startsWith("http") }?.let { url ->
                SettingRow(t("Provider website"), icon = R.drawable.ic_arrow_top_right_on_square, trailing = {}, onClick = act { runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri())) } })
            }
        }
        SettingRow(t("Remove"), icon = R.drawable.ic_trash, danger = true) { removing = true }
        }
    }
}

/** Servers that can carry others: not OpenVPN, and without an entry of their own. WARP first. */
private fun carriers(subs: List<Sub>, servers: List<Server>): List<Server> {
    val chained = subs.filter { !it.entry.isNullOrEmpty() }.map { it.name }.toSet()
    return servers.filter { !it.vpnOnly && it.group !in chained && it.entry == null }.sortedBy { it.group != "WARP" }
}

/** What can carry a subscription's servers, which is nothing of its own. */
internal fun entryChoices(sub: Sub, subs: List<Sub>, servers: List<Server>) = carriers(subs, servers).filter { it.group != sub.name }

/** What can carry a server the user added, or null for one that can't have an entry: a subscription's follows the subscription, and one that carries others goes direct. */
internal fun entryChoices(server: Server, subs: List<Sub>, servers: List<Server>): List<Server>? = when {
    server.vpnOnly || server.warp != null || subs.any { it.name == server.group || it.entry == server.id } || servers.any { it.entry?.id == server.id } -> null
    else -> carriers(subs, servers).filter { it.id != server.id }
}

@Composable
private fun entryNote(server: Server, servers: List<Server>): String {
    val entry = server.entry ?: return t("Reach it through WARP or another server")
    if (entry.gone) return t("It was removed. Pick another one, or None.")
    val name = servers.firstOrNull { it.id == entry.id }?.let { iso(flagged(it.name).second) } ?: return t("A server that is no longer in your list")
    return name + " · " + if (entry.always) t("Always@entry") else t("When it doesn't connect directly")
}

/** The entry of one server, and when it's used. It stays open after a pick, so the second choice is seen. */
@Composable
internal fun ServerEntrySheet(model: AppModel, server: Server, onClose: () -> Unit) {
    val state by Engine.state.collectAsState()
    val entries = remember(state.servers, state.subs) { entryChoices(server, state.subs, state.servers).orEmpty() }
    val entry = server.entry?.takeIf { !it.gone }
    val always = server.entry?.always == true
    fun set(id: String, always: Boolean) = model.run {
        Engine.request("set_entry") { put("ids", JsonArray(listOf(JsonPrimitive(server.id)))); put("entry", id); put("always", always) }
    }
    Sheet(onClose, t("Entry server"), t("This server is reached through the one you pick, for when it's blocked where you are.")) {
        LazyColumn(Modifier.heightIn(max = 480.dp)) {
            if (entry != null) {
                item { EntryRow(null, t("When it doesn't connect directly"), t("Tried directly first on each network"), !always) { if (always) set(entry.id, false) } }
                item { EntryRow(null, t("Always@entry"), t("Never connects directly, also not in tests"), always) { if (!always) set(entry.id, true) } }
                item { HorizontalDivider(Modifier.padding(16.dp, 8.dp), color = MaterialTheme.colorScheme.outlineVariant) }
            }
            item { EntryRow(null, t("None"), "", server.entry == null) { onClose(); if (server.entry != null) set("", false) } }
            items(entries, { it.id }) { s -> EntryRow(s, flagged(s.name).second, groupName(s.group), entry?.id == s.id) { if (entry?.id != s.id) set(s.id, always) } }
            if (entries.none { it.warp != null }) item { SettingRow(t("Find a WARP connection"), icon = R.drawable.ic_cloud) { onClose(); model.findWarp() } }
        }
    }
}

@Composable
private fun EntryRow(server: Server?, name: String, group: String, on: Boolean, onClick: () -> Unit) = Row(
    Modifier.fillMaxWidth().selectable(on, role = Role.RadioButton, onClick = onClick).heightIn(min = 60.dp).padding(16.dp, 8.dp),
    Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
) {
    RadioButton(on, null)
    if (server != null) Coin(server, 36.dp)
    Column(Modifier.weight(1f)) {
        Text(unbroken(name), textAlign = readingSide(), style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (group.isNotEmpty()) Prose(group, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
    }
}

@Composable
private fun EntrySheet(model: AppModel, sub: Sub, entry: String, onClose: () -> Unit, onPick: (String) -> Unit) {
    val state by Engine.state.collectAsState()
    val entries = remember(state.servers, state.subs) { entryChoices(sub, state.subs, state.servers) }
    Sheet(onClose, t("Entry server"), t("Its servers are reached through this server, for servers that are blocked where you are. Pick a WARP server for providers that turn away addresses from your country. Some apps call it the previous proxy.")) {
        LazyColumn(Modifier.heightIn(max = 480.dp)) {
            item { EntryRow(null, t("None"), "", entry.isEmpty()) { onClose(); onPick("") } }
            items(entries, { it.id }) { s -> EntryRow(s, flagged(s.name).second, groupName(s.group), entry == s.id) { onClose(); onPick(s.id) } }
            if (entries.none { it.warp != null }) item { SettingRow(t("Find a WARP connection"), icon = R.drawable.ic_cloud) { onClose(); model.findWarp() } }
        }
    }
}

/** How many of [names] a filter keeps, or null when it isn't a pattern. A ! in front drops what matches. */
internal fun keptBy(filter: String, names: List<String>): Int? {
    val text = filter.trim()
    if (text.isEmpty()) return names.size
    val drop = text.startsWith('!')
    val pattern = runCatching { Regex(text.removePrefix("!"), RegexOption.IGNORE_CASE) }.getOrNull() ?: return null
    return names.count { pattern.containsMatchIn(it) != drop }
}

@Composable
internal fun SubOptions(model: AppModel, sub: Sub, onClose: () -> Unit) {
    var agent by remember { mutableStateOf(sub.userAgent.orEmpty()) }
    var filter by remember { mutableStateOf(sub.filter.orEmpty()) }
    var entry by remember { mutableStateOf(sub.entry.orEmpty()) }
    var device by remember { mutableStateOf(sub.deviceId) }
    var choosing by remember { mutableStateOf(false) }
    val state by Engine.state.collectAsState()
    val names = remember(state.servers) { state.servers.filter { it.group == sub.name }.map { it.name } }
    if (choosing) return EntrySheet(model, sub, entry, { choosing = false }) { entry = it }
    val badAgent = agent.length > 200 || agent.any { it.code !in 32..126 }
    val kept = remember(filter, names) { keptBy(filter, names) }
    val badFilter = kept == null
    val save = @Composable {
        MainButton(t("Save and update"), Modifier.fillMaxWidth(), enabled = !badAgent && !badFilter) {
            onClose()
            model.run {
                Engine.request("edit_sub") { put("id", sub.id); put("user_agent", agent.trim()); put("filter", filter.trim()); put("entry", entry); put("device_id", device) }
                model.updateSubs(sub.id)
            }
        }
    }
    Sheet(onClose, t("Options for {name}", "name" to iso(sub.name)), t("How TunRay downloads this subscription and which of its servers it keeps. Saving updates it once."), save) {
        Column(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(12.dp)) {
            OutlinedTextField(
                agent, { agent = it }, Modifier.fillMaxWidth().typed(), keyboardOptions = exact.copy(keyboardType = KeyboardType.Ascii), label = { Text(t("User-Agent")) }, placeholder = { Text(t("Default")) }, singleLine = true, isError = badAgent,
                supportingText = if (badAgent) ({ Text(t("A User-Agent can have up to 200 plain characters: English letters, digits, spaces and punctuation")) }) else null,
                textStyle = MaterialTheme.typography.bodyLarge.copy(textDirection = TextDirection.Ltr), shape = RoundedCornerShape(12.dp),
            )
            OutlinedTextField(
                filter, { filter = it }, Modifier.fillMaxWidth().typed(), keyboardOptions = exact.copy(keyboardType = KeyboardType.Text), label = { Text(t("Only keep servers whose name matches")) }, placeholder = { Text("Germany|NL") }, singleLine = true, isError = badFilter,
                supportingText = { Prose(if (badFilter) t("That name filter isn't a pattern TunRay can read") else if (filter.isNotBlank() && names.isNotEmpty()) t("Keeps {kept} of the {total} servers in your list now.", "kept" to kept, "total" to names.size) else t("A regular expression, case ignored. Start it with ! to drop the servers that match instead. Leave it empty to keep them all."), style = LocalTextStyle.current) },
                textStyle = MaterialTheme.typography.bodyLarge.copy(textDirection = TextDirection.Ltr), shape = RoundedCornerShape(12.dp),
            )
            val chosen = state.servers.firstOrNull { it.id == entry }
            Panel {
                SwitchRow(t("Send a device id"), device, t("For providers that limit the number of devices. The id is a random value made on this device for this provider only.")) { device = it }
                SettingRow(t("Entry server"), note = if (entry.isEmpty()) t("None") else chosen?.let { flagged(it.name).second } ?: t("A server that is no longer in your list")) { choosing = true }
            }
        }
    }
}

private fun inUse(server: Server) = Engine.state.value.conn.let { it.liveId == server.id || it.targetId == server.id }

/** The id in a reply, whether it came bare or as {"id": …}. */
internal fun kotlinx.serialization.json.JsonElement.idOrNull() = (this as? JsonPrimitive)?.contentOrNull ?: (this as? kotlinx.serialization.json.JsonObject)?.get("id")?.jsonPrimitive?.contentOrNull
