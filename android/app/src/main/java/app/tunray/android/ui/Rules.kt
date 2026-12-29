// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.graphics.drawable.Drawable
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.graphics.drawable.toBitmap
import app.tunray.android.AppMode
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Status
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Preset
import app.tunray.android.engine.Routing
import app.tunray.android.engine.Rule
import app.tunray.android.engine.json
import app.tunray.android.iranianApps
import app.tunray.android.iso
import app.tunray.android.joined
import app.tunray.android.looksLikeSite
import app.tunray.android.t
import app.tunray.android.vpn.Tunnel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement

fun routingOf(settings: JsonObject): Routing = settings["routing"]?.let { runCatching { json.decodeFromJsonElement<Routing>(it) }.getOrNull() } ?: Routing()

fun presetsOf(settings: JsonObject): List<Preset> = settings["presets"]?.let { runCatching { json.decodeFromJsonElement<List<Preset>>(it) }.getOrNull() }.orEmpty()

fun withPreset(rules: List<Rule>, p: Preset, on: Boolean): List<Rule> {
    val others = rules.filter { it.preset != p.id }
    return if (on) others + p.matchers.map { Rule(match = it, action = p.action, preset = p.id) } else others
}

@Composable
fun RulesScreen(model: AppModel) {
    val settings by Engine.settings.collectAsState()
    val mode by Prefs.appMode.collectAsState()
    val apps by Prefs.apps.collectAsState()
    RulesContent(model, routingOf(settings), presetsOf(settings), mode, apps.size)
}

@Composable
fun RulesContent(model: AppModel, routing: Routing, presets: List<Preset>, mode: AppMode, apps: Int) {
    val own = routing.rules.filter { it.preset == null }
    var adding by rememberSaveable { mutableStateOf(false) }
    var editing by remember { mutableStateOf<Rule?>(null) }

    Column(Modifier.fillMaxSize()) {
        val max = if (roomy()) 1200.dp else 720.dp
        TopBar(t("Rules"), max = max)
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).align(Alignment.CenterHorizontally).widthIn(max = max).padding(horizontal = 16.dp)) {
            TwoColumns({
            SectionTitle(t("Apps@list"), first = true)
            Panel {
                SettingRow(
                    when (if (apps == 0) AppMode.All else mode) {
                        AppMode.All -> t("Every app uses TunRay")
                        AppMode.Only -> t("Apps using TunRay: {n}", "n" to apps)
                        AppMode.Except -> t("Apps outside TunRay: {n}", "n" to apps)
                    },
                    note = t("Choose apps that use the VPN, or apps that go around it"), icon = if (apps == 0 || mode == AppMode.All) R.drawable.ic_device_phone_mobile else R.drawable.ic_squares_2x2,
                ) { model.pages += Page.Apps }
            }
            SectionTitle(t("Sites"))
            Choices(listOf("rules" to t("Use the rules below"), "global" to t("Everything through the server")), routing.mode) { mode -> model.routing { it.copy(mode = mode) } }
            Spacer(Modifier.height(12.dp))
            if (routing.mode != "rules") {
                Prose(
                    t("Every site goes through the server. Your rules are kept for when you turn them back on."), Modifier.padding(4.dp, 0.dp, 4.dp, 24.dp),
                    MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium,
                )
                return@TwoColumns
            }
            Panel {
                presets.forEachIndexed { i, p ->
                    SwitchRow(t(p.name), routing.rules.any { it.preset == p.id && it.enabled }, if (p.id == "iran") t("Banks, shops and government sites open directly") else t(p.description).trimEnd('.', '。')) { on ->
                        model.routing { it.copy(rules = withPreset(it.rules, p, on)) }
                    }
                }
            }
            }) { alone ->
            if (routing.mode != "rules") return@TwoColumns
            SectionTitle(t("Your own rules"), first = alone)
            Panel {
                if (own.isEmpty()) {
                    Prose(
                        t("Send one site straight to the internet, through the server, or nowhere. The first rule that matches wins."),
                        Modifier.fillMaxWidth().cell().padding(16.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium,
                    )
                }
                own.forEachIndexed { i, r ->
                    val name = iso(r.match.substringAfter("domain:").substringAfter("full:"))
                    SettingRow(name, note = actionName(r.action) + if (r.enabled) "" else " · " + t("off"), trailing = { Switch(r.enabled, { on -> model.routing { now -> now.copy(rules = now.rules.map { if (it == r) it.copy(enabled = on) else it }) } }, Modifier.semantics { contentDescription = name }) }) { editing = r }
                }
                SettingRow(t("Add a rule"), trailing = { Glyph(R.drawable.ic_plus, tint = MaterialTheme.colorScheme.onSurfaceVariant) }) { adding = true }
            }
            if (routing.rules.isNotEmpty()) WhereTo(routing.rules)
            Prose(
                t("Addresses on your own network, such as your router, always go direct.").let { if (own.size > 1) joined(t("The first rule that matches wins."), it) else it }, Modifier.padding(4.dp, 12.dp, 4.dp, 24.dp),
                MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall,
            )
            }
            Spacer(Modifier.height(roomBelow()))
        }
    }
    if (adding) RuleSheet(null, { adding = false }, null) { r -> model.routing { it.copy(rules = listOf(r) + it.rules) } }
    editing?.let { old ->
        val row = own.indexOf(old)
        fun move(by: Int) = own.getOrNull(row + by)?.let { other ->
            { model.routing { now -> now.copy(rules = now.rules.map { if (it == old) other else if (it == other) old else it }) } }
        }
        RuleSheet(old, { editing = null }, {
            val at = routing.rules.indexOf(old)
            model.routing { it.copy(rules = it.rules - old) }
            model.undoable(t("Rule removed")) {
                // Other rules may have changed since, so only this one goes back.
                model.routing { now -> if (old in now.rules) now else now.copy(rules = now.rules.toMutableList().apply { add(at.coerceIn(0, size), old) }) }
            }
        }, move(-1), move(1)) { r ->
            model.routing { now ->
                val where = now.rules.indexOf(old)
                now.copy(rules = if (where < 0) listOf(r) + now.rules else now.rules.toMutableList().apply { set(where, r) })
            }
        }
    }
}

/** Whether a rule covers a host, as the engine decides it (vpn-core routing.rs). IPv6 ranges are left to the engine. */
internal fun covers(matcher: String, host: String): Boolean {
    val h = host.trim().lowercase().removeSuffix(".")
    val v4 = Regex("""\d{1,3}(\.\d{1,3}){3}""")
    if (v4.matches(h) || ':' in h) {
        val base = matcher.substringBefore('/')
        val bits = matcher.substringAfter('/', "").toIntOrNull() ?: return false
        if (!v4.matches(h) || !v4.matches(base) || bits !in 0..32) return false
        fun number(ip: String) = ip.split('.').fold(0L) { a, part -> a * 256 + part.toLong() }
        return number(h) shr (32 - bits) == number(base) shr (32 - bits)
    }
    val value = matcher.substringAfter(':')
    return when (matcher.substringBefore(':')) {
        "domain" -> h == value || h.endsWith(".$value")
        "full" -> h == value
        "keyword" -> value in h
        else -> false
    }
}

/** Says which rule a site would meet, without having to open it. */
@Composable
private fun WhereTo(rules: List<Rule>) {
    var site by rememberSaveable { mutableStateOf("") }
    val sight = remember { BringIntoViewRequester() }
    Column(Modifier.bringIntoViewRequester(sight).padding(vertical = 12.dp), Arrangement.spacedBy(8.dp)) {
        val host = site.trim().substringAfter("://").substringBefore('/').lowercase()
        // The answer comes in under the field, so it has to be above the keyboard too.
        val keyboard = WindowInsets.ime
        val density = LocalDensity.current
        LaunchedEffect('.' in host) {
            if ('.' in host) snapshotFlow { keyboard.getBottom(density) }.collectLatest { if (it > 0) { withFrameNanos {}; sight.bringIntoView() } }
        }
        val hit = rules.firstOrNull { it.enabled && covers(it.match, host) }
        Field(site, t("Where would a site go?"), "example.com", null, plain = true) { site = it }
        if ('.' in host) Prose(
            if (hit == null) t("No rule matches, so it goes through the server.") else actionName(hit.action) + " · " + iso(hit.match.substringAfter(':')),
            Modifier.padding(horizontal = 4.dp), color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.bodyMedium,
        )
    }
}

private fun actionName(action: String) = when (action) {
    "direct" -> t("Goes direct")
    "block" -> t("Blocked")
    else -> t("Through the server")
}

@Composable
internal fun RuleSheet(rule: Rule?, onClose: () -> Unit, onRemove: (() -> Unit)?, onUp: (() -> Unit)? = null, onDown: (() -> Unit)? = null, onSave: (Rule) -> Unit) {
    var site by remember { mutableStateOf(rule?.match?.removePrefix("domain:").orEmpty()) }
    var action by remember { mutableStateOf(rule?.action ?: "direct") }
    var enabled by remember { mutableStateOf(rule?.enabled ?: true) }
    var wrong by remember { mutableStateOf(false) }
    val save = @Composable {
        MainButton(t("Save"), Modifier.fillMaxWidth(), enabled = site.isNotBlank()) {
            if (!looksLikeSite(site)) {
                wrong = true
                return@MainButton
            }
            onClose()
            onSave((rule ?: Rule(match = "", action = action)).copy(match = site.trim().removePrefix("https://").removePrefix("http://").substringBefore("?").trimEnd('/'), action = action, enabled = enabled))
        }
    }
    Sheet(onClose, if (rule == null) t("Add a rule") else t("Edit rule"), footer = save) {
        Column(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(14.dp)) {
            OutlinedTextField(
                site, { site = it; wrong = false }, Modifier.fillMaxWidth().typed(), keyboardOptions = exact, label = { Text(t("Site or address range")) }, placeholder = { Text("example.com") }, singleLine = true,
                isError = wrong,
                supportingText = { Prose(if (wrong) t("Enter a site such as example.com, or a range such as 10.0.0.0/8") else t("A site covers its subdomains too. 10.0.0.0/8 works as well."), style = LocalTextStyle.current) },
                textStyle = MaterialTheme.typography.bodyLarge.copy(textDirection = TextDirection.Ltr), shape = RoundedCornerShape(12.dp),
            )
            Choices(listOf("direct" to t("Direct"), "proxy" to t("Through the server"), "block" to t("Block")), action) { action = it }
            // A rule that's off, such as one from a Windows backup, can be turned on again here.
            if (rule != null) {
                Row(Modifier.fillMaxWidth().toggleable(enabled, role = Role.Switch) { enabled = it }.heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(t("Use this rule"), Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                    Switch(enabled, null)
                }
            }
            // Order counts, since the first rule that matches wins.
            if (onUp != null || onDown != null) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                QuietButton(t("Move up"), Modifier.weight(1f), R.drawable.ic_arrow_up_micro, enabled = onUp != null) { onClose(); onUp?.invoke() }
                QuietButton(t("Move down"), Modifier.weight(1f), R.drawable.ic_arrow_down_micro, enabled = onDown != null) { onClose(); onDown?.invoke() }
            }
            if (onRemove != null) QuietButton(t("Remove"), Modifier.fillMaxWidth(), R.drawable.ic_trash, danger = true) { onClose(); onRemove() }
        }
    }
}

data class AppInfo(val id: String, val name: String, val system: Boolean, val icon: Drawable?)

private fun installed(context: Context): List<AppInfo> {
    val pm = context.packageManager
    return pm.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0).map { it.activityInfo.applicationInfo }
        .distinctBy { it.packageName }.filter { it.packageName != context.packageName }
        .map { AppInfo(it.packageName, pm.getApplicationLabel(it).toString(), it.flags and (ApplicationInfo.FLAG_SYSTEM or ApplicationInfo.FLAG_UPDATED_SYSTEM_APP) == ApplicationInfo.FLAG_SYSTEM, pm.getApplicationIcon(it)) }
        .sortedBy { it.name.lowercase() }
}

@Composable
fun AppsScreen(model: AppModel) {
    val context = LocalContext.current
    val list by produceState<List<AppInfo>?>(null) {
        value = withContext(Dispatchers.IO) {
            val gone = Prefs.apps.value.filter { runCatching { context.packageManager.getApplicationInfo(it, 0) }.isFailure }.toSet()
            if (gone.isNotEmpty()) Prefs.setApps(Prefs.apps.value - gone)
            installed(context)
        }
    }
    AppsContent(model, list)
}

@Composable
fun AppsContent(model: AppModel, list: List<AppInfo>?) {
    val mode by Prefs.appMode.collectAsState()
    val picked by Prefs.apps.collectAsState()
    val status by Tunnel.status.collectAsState()
    var query by rememberSaveable { mutableStateOf("") }
    var system by rememberSaveable { mutableStateOf(false) }
    // Picked apps start on top and stay put while the user ticks others.
    val first = remember(list) { picked }
    val shown = list.orEmpty().filter { (system || !it.system || it.id in first) && (query.isBlank() || it.name.contains(query.trim(), true) || it.id.contains(query.trim(), true)) }
        .sortedBy { it.id !in first }
    val iranian = remember(list) { list.orEmpty().map { it.id }.filter(::iranianApps) }

    Column(Modifier.fillMaxSize()) {
        TopBar(t("Apps@list"), model::back)
        LazyColumn(Modifier.weight(1f).align(Alignment.CenterHorizontally).widthIn(max = 720.dp), contentPadding = PaddingValues(16.dp, 0.dp, 16.dp, roomBelow() + 24.dp)) {
            item("mode") {
                Choices(listOf(AppMode.All to t("All apps"), AppMode.Only to t("Only these"), AppMode.Except to t("All but these")), mode) { Prefs.set(it) }
                Prose(
                    when (mode) {
                        AppMode.All -> t("Every app's traffic goes through TunRay.")
                        AppMode.Only -> if (picked.isEmpty()) t("Pick at least one app. Until then, every app uses TunRay.") else t("The ticked apps use TunRay. Everything else goes direct.")
                        AppMode.Except -> t("The ticked apps go around TunRay, as banking apps often need.")
                    } + if (mode != AppMode.All && status != Status.Off) " " + t("A change reconnects for a moment.") else "",
                    Modifier.padding(4.dp, 12.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium,
                )
            }
            if (mode == AppMode.All) return@LazyColumn
            if (list == null) {
                item("wait") { Box(Modifier.fillMaxWidth().padding(40.dp), Alignment.Center) { Reaching(40.dp) } }
                return@LazyColumn
            }
            item("search") {
                SearchField(query, t("Search apps"), t("Search apps"), Modifier.padding(bottom = 12.dp)) { query = it }
                if (iranian.isNotEmpty() && mode == AppMode.Except && !picked.containsAll(iranian)) {
                    QuietButton(t("Tick the {n} Iranian apps on this device", "n" to iranian.size), Modifier.fillMaxWidth().padding(bottom = 8.dp), R.drawable.ic_map_pin) { Prefs.setApps(picked + iranian) }
                }
                Panel(Modifier.padding(bottom = 12.dp)) { SwitchRow(t("Show system apps"), system) { system = it } }
            }
            itemsIndexed(shown, { _, it -> it.id }) { i, app ->
                Row(
                    Modifier.padding(bottom = JOIN).fillMaxWidth().clip(stackedShape(i == 0, i == shown.lastIndex, 20.dp, 4.dp)).background(MaterialTheme.colorScheme.surfaceContainer).toggleable(app.id in picked, role = Role.Checkbox) { on -> Prefs.setApps(if (on) picked + app.id else picked - app.id) }
                        .heightIn(min = 64.dp).padding(start = 16.dp, end = 4.dp),
                    Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
                ) {
                    AppIcon(app)
                    Column(Modifier.weight(1f)) {
                        Text(app.name, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Ltr(app.id, Modifier.fillMaxWidth(), MaterialTheme.typography.bodySmall, MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Checkbox(app.id in picked, null, Modifier.size(48.dp))
                }
            }
            if (shown.isEmpty()) item("none") { Empty(R.drawable.ic_magnifying_glass, t("Nothing matches"), t("Turn on system apps to see more.")) }
        }
    }
}

@Composable
private fun AppIcon(app: AppInfo) {
    val image by produceState<ImageBitmap?>(null, app.id) { value = withContext(Dispatchers.Default) { app.icon?.toBitmap(96, 96)?.asImageBitmap() } }
    Box(Modifier.size(40.dp)) { image?.let { Image(it, null, Modifier.fillMaxSize()) } }
}
