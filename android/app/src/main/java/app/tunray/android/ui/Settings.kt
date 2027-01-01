// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.app.StatusBarManager
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Icon
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import android.util.Base64
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.RequiresApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import androidx.core.net.toUri
import androidx.lifecycle.compose.LifecycleResumeEffect
import app.tunray.android.I18n
import app.tunray.android.Lang
import app.tunray.android.OnOpen
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.SANE_TIME
import app.tunray.android.Theme
import app.tunray.android.Update
import app.tunray.android.Updates
import app.tunray.android.ago
import app.tunray.android.engine.Activity
import app.tunray.android.engine.Engine
import app.tunray.android.engine.LogLine
import app.tunray.android.engine.Rule
import app.tunray.android.engine.json
import app.tunray.android.iso
import app.tunray.android.joined
import app.tunray.android.t
import app.tunray.android.vpn.Guard
import app.tunray.android.vpn.QuickTile
import app.tunray.android.vpn.Tunnel
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

@Composable
internal fun <T> Pick(title: String, note: String, value: T, options: List<Pair<T, String>>, onPick: (T) -> Unit) =
    Column(Modifier.fillMaxWidth().cell().padding(16.dp, 12.dp), Arrangement.spacedBy(10.dp)) {
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(title, style = MaterialTheme.typography.bodyLarge)
            Prose(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        // A value set elsewhere, such as on Windows, stays shown in its place.
        Choices(if (options.any { it.first == value }) options else options + (value to value.toString()), value, onPick = onPick)
    }

internal fun JsonObject.flag(key: String, or: Boolean = false) = (this[key] as? JsonPrimitive)?.booleanOrNull ?: or
fun JsonObject.number(key: String, or: Int = 0) = (this[key] as? JsonPrimitive)?.intOrNull ?: or
private fun JsonObject.text(key: String) = (this[key] as? JsonPrimitive)?.contentOrNull.orEmpty()

/** Choices the phone keeps itself, gathered so tests can render the screen. */
data class OwnSettings(val theme: Theme = Theme.System, val reduceMotion: Boolean = false, val onBoot: Boolean = false, val hold: Boolean = false, val unlimited: Boolean = false, val guard: Guard = Guard.Unknown, val onOpen: OnOpen = OnOpen.Nothing, val autoUpdate: Boolean = true)

@Composable
fun SettingsScreen(model: AppModel) {
    val settings by Engine.settings.collectAsState()
    val theme by Prefs.theme.collectAsState()
    val reduce by Prefs.reduceMotion.collectAsState()
    val boot by Prefs.onBoot.collectAsState()
    val hold by Prefs.holdTraffic.collectAsState()
    val (cores, first) = remember { Engine.state.map { it.core }.distinctUntilChanged() to Engine.state.value.core }
    val core by cores.collectAsState(first)
    val (homes, known) = remember { Engine.state.map { it.homeCountry }.distinctUntilChanged() to Engine.state.value.homeCountry }
    val home by homes.collectAsState(known)
    val open by Prefs.onOpen.collectAsState()
    val auto by Prefs.autoUpdate.collectAsState()
    val update by Updates.phase.collectAsState()
    val context = LocalContext.current
    val guard by Tunnel.guard.collectAsState()
    var unlimited by remember { mutableStateOf(false) }
    // Both can change on Android's own pages, so they're read again on the way back.
    LifecycleResumeEffect(Unit) {
        unlimited = context.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(context.packageName)
        Tunnel.readGuard?.invoke()
        onPauseOrDispose {}
    }
    SettingsContent(model, settings, OwnSettings(theme, reduce, boot, hold, unlimited, guard, open, auto), core.version, core.verified, core.error, update, home)
}

@Composable
fun SettingsContent(model: AppModel, s: JsonObject, own: OwnSettings, core: String, verified: Boolean = true, broken: String? = null, update: Update = Update.Idle, home: String? = null) {
    val context = LocalContext.current
    var hoursOwn by remember { mutableStateOf(false) }
    var languages by remember { mutableStateOf(false) }
    var exits by remember { mutableStateOf(false) }
    var restoring by remember { mutableStateOf<String?>(null) }
    val pickBackup = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) model.run {
            val data = withContext(Dispatchers.IO) { runCatching { context.contentResolver.openInputStream(uri)!!.use { it.readBytes() } }.getOrNull() }
            if (data == null) model.say(t("That file couldn't be read"), Tone.Bad) else restoring = Base64.encodeToString(data, Base64.NO_WRAP)
        }
    }
    val saveBackup = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri != null) model.run {
            val made = File(Engine.request("save_backup").jsonObject.getValue("path").jsonPrimitive.content)
            val saved = withContext(Dispatchers.IO) {
                // The engine's copy holds passwords too, so it doesn't stay behind.
                try { runCatching { context.contentResolver.openOutputStream(uri, "wt")!!.use { out -> made.inputStream().use { it.copyTo(out) } } }.isSuccess } finally { made.delete() }
            }
            if (saved) model.say(t("Backup saved"), Tone.Good) else model.say(t("The backup couldn't be saved there"), Tone.Bad)
        }
    }

    if (exits) {
        val state by Engine.state.collectAsState()
        WarpCountrySheet(model, state, s.text("warp_country")) { exits = false }
    }
    Column(Modifier.fillMaxSize()) {
        val max = if (roomy()) 1200.dp else 720.dp
        TopBar(t("Settings"), max = max)
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).align(Alignment.CenterHorizontally).widthIn(max = max).padding(horizontal = 16.dp)) {
            TwoColumns({
            SectionTitle(t("Connection"), first = true)
            Panel {
                Pick(t("When the app opens"), t("Connects by itself as soon as TunRay is opened"), own.onOpen, listOf(OnOpen.Nothing to t("Off"), OnOpen.Last to t("Last used"), OnOpen.Fastest to t("Fastest"))) { Prefs.set(it) }
                SwitchRow(t("Connect when the device starts"), own.onBoot, t("Uses the server or group you picked last")) { Prefs.setOnBoot(it) }
                SwitchRow(t("Block traffic if the connection ends"), own.hold, t("Apps get no internet while TunRay tries again, until you disconnect")) { Prefs.setHoldTraffic(it) }
                SwitchRow(t("Get past site filters"), s.flag("fragment"), t("TunRay does this by itself for servers that need it. When on, every server that supports the split uses it.")) { on -> model.setting { put("fragment", on) } }
            }
            Spacer(Modifier.height(12.dp))
            Panel {
                WarpCountryRow(s.text("warp_country"), home) { exits = true }
                SettingRow(t("Always-on VPN"), note = when (own.guard) {
                    Guard.Strict -> t("On. Apps get no internet whenever TunRay isn't connected.")
                    Guard.On -> t("On. Android starts TunRay by itself.")
                    else -> t("Android's own setting: it starts TunRay and can block everything outside it")
                }, icon = R.drawable.ic_shield_check) {
                    open(context, model, Settings.ACTION_VPN_SETTINGS)
                }
                SettingRow(t("Battery"), note = if (own.unlimited) t("TunRay may run in the background without limits") else t("If your device closes TunRay in the background, let it run without limits"), icon = R.drawable.ic_battery_100) {
                    open(context, model, Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
                }
                if (Build.VERSION.SDK_INT >= 33) {
                    SettingRow(t("Add the Quick Settings tile"), note = t("Connect and disconnect by swiping down from the top of the screen"), icon = R.drawable.ic_squares_plus, trailing = {}) { addTile(context, model) }
                }
            }
            SectionTitle(t("Appearance"))
            Panel {
                SettingRow(t("Language"), note = I18n.lang.label, icon = R.drawable.ic_language) { languages = true }
            }
            Spacer(Modifier.height(12.dp))
            Panel {
                Column(Modifier.fillMaxWidth().cell().padding(16.dp, 12.dp), Arrangement.spacedBy(10.dp)) {
                    Text(t("Theme"), style = MaterialTheme.typography.bodyLarge)
                    Choices(listOf(Theme.System to t("System"), Theme.Light to t("Light"), Theme.Dark to t("Dark")), own.theme) { Prefs.set(it) }
                }
                SwitchRow(t("Reduce motion"), own.reduceMotion, t("Turns off the animations in the app. Android's own setting is not used.")) { Prefs.setReduceMotion(it) }
            }
            SectionTitle(t("Subscriptions"))
            Panel {
                SettingRow(t("Your subscriptions"), note = t("Plan, updates and the server each one goes through"), icon = R.drawable.ic_rectangle_stack) { model.pages += Page.Subs }
                Column(Modifier.fillMaxWidth().cell().padding(16.dp, 12.dp), Arrangement.spacedBy(10.dp)) {
                    Text(t("Update automatically"), style = MaterialTheme.typography.bodyLarge)
                    val hours = s.number("sub_auto_hours", 12)
                    val options = listOf(0 to t("Off"), 6 to t("{n} h", "n" to 6), 12 to t("{n} h", "n" to 12), 24 to t("{n} h", "n" to 24))
                    val fixed = options.any { it.first == hours }
                    Choices(options + (-1 to if (fixed) t("Custom") else t("{n} h", "n" to hours)), if (fixed) hours else -1) { if (it < 0) hoursOwn = true else model.setting { put("sub_auto_hours", it) } }
                }
                SwitchRow(t("Also update through your server"), s.flag("sub_via_proxy", true), t("For providers that are blocked where you are")) { on -> model.setting { put("sub_via_proxy", on) } }
            }
            }) { alone ->
            SectionTitle(t("Automation"), first = alone)
            Panel {
                SwitchRow(t("Move to a working server"), s.flag("auto_switch", true), t("Tries the whole group when your server stops answering, then the other groups")) { on -> model.setting { put("auto_switch", on) } }
                SwitchRow(t("Keep WARP working on every network"), s.flag("warp_scout", true), t("Looks for a way to Cloudflare WARP on each network and remembers it")) { on -> model.setting { put("warp_scout", on) } }
                SwitchRow(t("Move to a much faster server"), s.flag("switch_to_faster"), t("After a background test"), s.number("retest_minutes") > 0) { on -> model.setting { put("switch_to_faster", on) } }
            }
            Spacer(Modifier.height(12.dp))
            Panel {
                SettingRow(t("Automatic switching"), note = t("Which countries and groups TunRay may move to by itself"), icon = R.drawable.ic_arrows_right_left) { model.pages += Page.Switching }
                SettingRow(t("Local ports"), note = t("Use the connection as a proxy, also from other devices"), icon = R.drawable.ic_computer_desktop) { model.pages += Page.Ports }
                SettingRow(t("Advanced"), note = t("Testing and TLS options"), icon = R.drawable.ic_adjustments_horizontal) { model.pages += Page.Advanced }
            }
            SectionTitle(t("Backup"))
            Panel {
                SettingRow(t("Save a backup"), note = t("Servers, subscriptions and rules in one file. Anyone with the file can use your servers."), icon = R.drawable.ic_archive_box_arrow_down) {
                    saveBackup.launch("tunray-backup-${SimpleDateFormat("yyyyMMdd-HHmm", Locale.ROOT).format(Date())}.json")
                }
                SettingRow(t("Restore a backup"), note = t("Also takes a file from TunRay for Windows"), icon = R.drawable.ic_arrow_uturn_left) { pickBackup.launch(arrayOf("*/*")) }
            }
            SectionTitle(t("Help"))
            Panel {
                SettingRow(t("Connection health"), note = t("Checks, data used and the sites used most"), icon = R.drawable.ic_health) { model.pages += Page.Connection }
                SettingRow(t("Activity"), note = t("Sites your apps reached this session. It stays on this device."), icon = R.drawable.ic_globe_alt) { model.pages += Page.Activity }
                SettingRow(t("Logs"), icon = R.drawable.ic_command_line) { model.pages += Page.Logs }
                SettingRow(t("Diagnostics report"), note = t("Addresses and server details are removed"), icon = R.drawable.ic_document_magnifying_glass) {
                    model.run { shareFile(context, Engine.request("save_diagnostics").jsonObject) }
                }
            }
            SectionTitle(t("About"))
            Panel {
                UpdateRows(model, update, own.autoUpdate)
                SettingRow(iso("Xray $core"), note = if (verified) t("Matches the pinned SHA-256 hash") else broken?.let { t("Failed the integrity check: {error}", "error" to it) } ?: t("Failed the integrity check"), icon = R.drawable.ic_cpu_chip)
                SettingRow(t("Privacy"), note = t("What the app does on its own, in plain words."), icon = R.drawable.ic_lock_closed) { model.pages += Page.Privacy }
                SettingRow(t("Licences"), note = t("Free to use and share. Not for products that compete with it."), icon = R.drawable.ic_scale) { model.pages += Page.Licences }
            }
            Spacer(Modifier.height(12.dp))
            SupportCard { runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, DONATE.toUri())) }.onFailure { model.say(t("This device can't open web pages"), Tone.Bad) } }
            }
            Spacer(Modifier.height(24.dp + roomBelow()))
        }
    }
    if (hoursOwn) AskNumber(t("Hours between updates"), s.number("sub_auto_hours", 12).coerceAtLeast(1), 1..168, { hoursOwn = false }) { model.setting { put("sub_auto_hours", it) } }
    if (languages) {
        PickSheet(t("Language"), null, Lang.entries.map { it to it.label }, I18n.lang, { languages = false }) { I18n.pick(context.applicationContext, it) }
    }
    var withSettings by remember { mutableStateOf(false) }
    var replacing by remember { mutableStateOf<String?>(null) }
    fun restore(data: String, mode: String) {
        restoring = null
        model.run {
            val r = Engine.request("restore_backup") { put("base64", data); put("mode", mode); put("settings", withSettings) }.jsonObject
            model.say(joined(
                t("{servers} servers, {subs} subscriptions and {rules} rules added", "servers" to r.number("servers_added"), "subs" to r.number("subs_added"), "rules" to r.number("rules_added")),
                r.number("duplicates").let { if (it > 0) "· " + t("{n} were already there", "n" to it) else "" },
            ), Tone.Good)
        }
    }
    replacing?.let { data ->
        Confirm(t("Replace everything?"), t("Your current servers, subscriptions and rules are removed"), t("Replace"), { replacing = null }) { restore(data, "replace") }
    }
    restoring?.let { data ->
        Sheet({ restoring = null }, t("Restore a backup")) {
            Panel(Modifier.padding(horizontal = 16.dp)) {
            SwitchRow(t("Also restore settings"), withSettings, t("Rules come back either way")) { withSettings = it }
            SettingRow(t("Add to what's here"), icon = R.drawable.ic_plus, trailing = {}, onClick = { restore(data, "merge") })
            SettingRow(t("Replace everything"), note = t("Your current servers, subscriptions and rules are removed"), icon = R.drawable.ic_arrow_uturn_left, danger = true, onClick = { restoring = null; replacing = data })
            }
        }
    }
}

private const val DONATE = "https://buymeacoffee.com/mahan.imanian"

/** Asks once, at the end of Settings, and nowhere else. */
@Composable
internal fun SupportCard(onOpen: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(MaterialTheme.colorScheme.surfaceContainer).padding(20.dp), Arrangement.spacedBy(16.dp)) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(t("Support TunRay"), style = MaterialTheme.typography.titleMedium)
            Prose(t("TunRay is free. If it helps you, you can buy its developer a coffee."), color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        // Buy Me a Coffee's own button, shown as they made it.
        Image(
            painterResource(R.drawable.buy_me_a_coffee), t("Buy me a coffee"),
            Modifier.squish(press).size(178.dp, 50.dp).clip(RoundedCornerShape(7.dp)).clickable(press, LocalIndication.current, role = Role.Button, onClick = onOpen),
        )
    }
}

private fun fingerprints() = listOf("" to t("Xray default"), "chrome" to "Chrome", "firefox" to "Firefox", "safari" to "Safari", "edge" to "Edge", "random" to t("Random"), "unsafe" to t("No disguise"))

/** Android shows its own question for this. */
@RequiresApi(33)
private fun addTile(context: Context, model: AppModel) {
    context.getSystemService(StatusBarManager::class.java).requestAddTileService(
        ComponentName(context, QuickTile::class.java), "TunRay", Icon.createWithResource(context, R.drawable.ic_mark), context.mainExecutor,
    ) { answer ->
        when (answer) {
            StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_ADDED -> model.say(t("Tile added"), Tone.Good)
            StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_ALREADY_ADDED -> model.say(t("The tile is already there"))
        }
    }
}

private fun open(context: Context, model: AppModel, action: String) {
    runCatching { context.startActivity(Intent(action).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.onFailure { model.say(t("This device doesn't have that settings page"), Tone.Bad) }
}

private fun shareFile(context: Context, reply: JsonObject) {
    val file = File(reply.getValue("path").jsonPrimitive.content)
    val uri = FileProvider.getUriForFile(context, "app.tunray.android.files", file)
    val send = Intent(Intent.ACTION_SEND).setType("application/octet-stream").putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    send.clipData = ClipData.newRawUri(file.name, uri)
    context.startActivity(Intent.createChooser(send, file.name))
}

@Composable
fun LogsScreen(model: AppModel) {
    val logs by Engine.logs.collectAsState()
    LaunchedEffect(Unit) { model.run { Engine.logs.value = json.decodeFromJsonElement<List<LogLine>>(Engine.request("get_logs")).takeLast(500) } }
    LogsContent(model, logs)
}

private val account = Regex("""[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}""", RegexOption.IGNORE_CASE)
private val address = Regex("""\b\d{1,3}(\.\d{1,3}){3}\b|\b(?:[0-9a-fA-F]{1,4}:){3,7}[0-9a-fA-F]{0,4}\b""")

@Composable
fun LogsContent(model: AppModel, logs: List<LogLine>) {
    val context = LocalContext.current
    val time = remember { SimpleDateFormat("HH:mm:ss", Locale.ROOT) }
    var clearing by remember { mutableStateOf(false) }
    var query by rememberSaveable { mutableStateOf("") }
    var level by rememberSaveable { mutableStateOf("") }
    val shown = remember(logs, query, level) { logs.asReversed().filter { (level.isEmpty() || it.level == level) && (query.isBlank() || it.line.contains(query.trim(), true) || it.source.contains(query.trim(), true)) } }
    if (clearing) Confirm(t("Clear the logs?"), null, t("Clear"), { clearing = false }) { model.run { Engine.request("clear_logs"); Engine.logs.value = emptyList() } }
    Column(Modifier.fillMaxSize()) {
        TopBar(t("Logs"), model::back) {
            if (logs.isNotEmpty()) {
                IconAction(R.drawable.ic_document_duplicate, t("Copy without addresses")) {
                    val text = logs.joinToString("\n") { "${time.format(Date(it.at))} ${it.level} ${it.source} ${account.replace(address.replace(it.line, "x.x.x.x"), "<id>")}" }
                    context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("TunRay", text))
                    model.say(t("Copied, with IP addresses hidden"), Tone.Good)
                }
                IconAction(R.drawable.ic_trash, t("Clear")) { clearing = true }
            }
        }
        if (logs.isEmpty()) Empty(R.drawable.ic_command_line, t("Nothing logged yet"), t("Messages from TunRay and Xray show up here."))
        else {
        SearchField(query, t("Search the logs"), t("Search the logs"), Modifier.align(Alignment.CenterHorizontally).widthIn(max = 720.dp).padding(horizontal = 16.dp)) { query = it }
        Row(Modifier.align(Alignment.CenterHorizontally).widthIn(max = 720.dp).fillMaxWidth().horizontalScroll(rememberScrollState()).padding(16.dp, 4.dp), Arrangement.spacedBy(8.dp)) {
            for ((l, name) in listOf("" to t("All"), "error" to t("Errors"), "warning" to t("Warnings"))) Chip(name, level == l) { level = l }
        }
        if (shown.isEmpty()) Empty(R.drawable.ic_magnifying_glass, t("Nothing matches"), "")
        else SelectionContainer(Modifier.weight(1f).align(Alignment.CenterHorizontally)) {
            val list = rememberLazyListState()
            // New lines come in on top. They stay out of the way unless the newest ones are being watched.
            LaunchedEffect(logs.lastOrNull()?.no) { if (list.firstVisibleItemIndex <= 2 && !list.isScrollInProgress) list.scrollToItem(0) }
            LazyColumn(Modifier.widthIn(max = 720.dp).fillMaxWidth(), list, contentPadding = PaddingValues(20.dp, 4.dp, 20.dp, roomBelow() + 24.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                items(shown, { it.no }) { l ->
                    val color = when (l.level) {
                        "error" -> MaterialTheme.colorScheme.error
                        "warning" -> LocalInk.current.slow
                        else -> MaterialTheme.colorScheme.onSurfaceVariant
                    }
                    Column {
                        val level = when (l.level) {
                            "error" -> " · " + t("Error")
                            "warning" -> " · " + t("Warning")
                            else -> ""
                        }
                        Text(iso(time.format(Date(l.at))) + " · " + l.source + level, style = MaterialTheme.typography.labelSmall.tabular, color = color)
                        Prose(t(l.line), style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
        }
        }
    }
}

@Composable
fun ActivityScreen(model: AppModel) {
    val list by Engine.activity.collectAsState()
    LaunchedEffect(Unit) { model.run { Engine.activity.value = json.decodeFromJsonElement<List<Activity>>(Engine.request("get_activity")).sortedByDescending { it.last } } }
    ActivityContent(model, list)
}

@Composable
fun ActivityContent(model: AppModel, list: List<Activity>) = Column(Modifier.fillMaxSize()) {
    var clearing by remember { mutableStateOf(false) }
    var site by remember { mutableStateOf<Activity?>(null) }
    var query by rememberSaveable { mutableStateOf("") }
    val context = LocalContext.current
    site?.let { a ->
        // A site seen here can get its own rule straight away, the way Windows offers it.
        val host = a.host.removePrefix("www.")
        Sheet({ site = null }, a.host, requests(a.count)) {
            fun rule(action: String) {
                site = null
                val routing = routingOf(Engine.settings.value)
                val rest = routing.rules.filterNot { it.preset == null && it.match.removePrefix("domain:") == host }
                model.setting { put("routing", json.encodeToJsonElement(routing.copy(rules = listOf(Rule(match = host, action = action)) + rest))) }
                model.say(t("Rule added for {site}", "site" to iso(host)), Tone.Good)
            }
            Panel(Modifier.padding(horizontal = 16.dp)) {
            SettingRow(t("Always direct"), note = t("Skips the server for {site}", "site" to iso(host)), icon = R.drawable.ic_arrow_long_right, trailing = {}) { rule("direct") }
            SettingRow(t("Always through the server"), icon = R.drawable.ic_server_stack, trailing = {}) { rule("proxy") }
            SettingRow(t("Block"), icon = R.drawable.ic_no_symbol, danger = true, trailing = {}) { rule("block") }
            SettingRow(t("Copy the address"), icon = R.drawable.ic_document_duplicate, trailing = {}) {
                site = null
                context.getSystemService(android.content.ClipboardManager::class.java).setPrimaryClip(android.content.ClipData.newPlainText("TunRay", a.host))
            }
            }
        }
    }
    if (clearing) Confirm(t("Clear the list of sites?"), null, t("Clear"), { clearing = false }) { model.run { Engine.request("clear_activity"); Engine.activity.value = emptyList() } }
    TopBar(t("Activity"), model::back) {
        if (list.isNotEmpty()) IconAction(R.drawable.ic_trash, t("Clear")) { clearing = true }
    }
    if (list.isEmpty()) Empty(R.drawable.ic_globe_alt, t("Nothing yet"), t("Connect, and the sites your apps open show up here."))
    else {
        if (list.size > 8) SearchField(query, t("Search sites"), t("Search sites"), Modifier.align(Alignment.CenterHorizontally).widthIn(max = 720.dp).padding(horizontal = 16.dp).padding(bottom = 4.dp)) { query = it }
        var way by rememberSaveable { mutableStateOf("") }
        fun wayOf(a: Activity) = if (a.outbound == "direct" || a.outbound == "block") a.outbound else "proxy"
        val counts = remember(list) { list.groupingBy(::wayOf).eachCount() }
        if (counts.size > 1) Row(Modifier.align(Alignment.CenterHorizontally).widthIn(max = 720.dp).fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp), Arrangement.spacedBy(8.dp)) {
            Chip(t("All"), way.isEmpty()) { way = "" }
            for ((w, name) in listOf("proxy" to t("Server"), "direct" to t("Direct"), "block" to t("Blocked"))) counts[w]?.let { n -> Chip("$name  ${iso(n.toString())}", way == w) { way = w } }
        }
        val shown = list.filter { (way.isEmpty() || wayOf(it) == way) && (query.isBlank() || it.host.contains(query.trim(), ignoreCase = true)) }
        Prose(t("Tap a site to make a rule for it."), Modifier.align(Alignment.CenterHorizontally).widthIn(max = 720.dp).fillMaxWidth().padding(20.dp, 4.dp), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        LazyColumn(Modifier.align(Alignment.CenterHorizontally).widthIn(max = 720.dp), contentPadding = PaddingValues(16.dp, 4.dp, 16.dp, roomBelow() + 24.dp), verticalArrangement = Arrangement.spacedBy(JOIN)) {
        itemsIndexed(shown, { _, it -> "${it.host}:${it.port} ${it.outbound}" }) { i, a ->
            Row(Modifier.fillMaxWidth().clip(stackedShape(i == 0, i == shown.lastIndex, 20.dp, 4.dp)).background(MaterialTheme.colorScheme.surfaceContainer).clickable(onClickLabel = t("Make a rule")) { site = a }.heightIn(min = 64.dp).padding(16.dp, 10.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                val below = largeText() || LocalWindowInfo.current.containerDpSize.width < 350.dp
                val tag = @Composable {
                    when (a.outbound) {
                        "direct" -> Tag(t("Direct"), MaterialTheme.colorScheme.onSurfaceVariant)
                        "block" -> Tag(t("Blocked"), MaterialTheme.colorScheme.error)
                        else -> Tag(t("Server"), MaterialTheme.colorScheme.primary)
                    }
                }
                Column(Modifier.weight(1f)) {
                    // A long address may only break after a dot.
                    Ltr(a.host.replace(".", ".\u200B"), Modifier.fillMaxWidth(), MaterialTheme.typography.bodyLarge, overflow = TextOverflow.StartEllipsis)
                    Prose(listOfNotNull(requests(a.count), a.port.takeIf { it > 0 && it != 443 }?.let { t("Port {port}", "port" to iso(it.toString())) }, a.last.takeIf { it > SANE_TIME }?.let { ago(it, System.currentTimeMillis()) }).joinToString(" · "), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    if (below) tag()
                }
                if (!below) tag()
                Glyph(R.drawable.ic_chevron_right_mini, size = 18.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        }
    }
}

@Composable
fun LicencesScreen(model: AppModel) {
    val context = LocalContext.current
    val text = remember { runCatching { context.assets.open("licences.txt").use { it.readBytes().decodeToString() } }.getOrDefault("") }
    Column(Modifier.fillMaxSize()) {
        TopBar(t("Licences"), model::back)
        LazyColumn(Modifier.align(Alignment.CenterHorizontally).widthIn(max = 720.dp).fillMaxWidth(), contentPadding = PaddingValues(20.dp, 4.dp, 20.dp, roomBelow() + 24.dp)) {
            items(text.split("\n\n")) {
                Text(it, Modifier.padding(bottom = 12.dp), style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace, textDirection = androidx.compose.ui.text.style.TextDirection.Ltr, lineBreak = LineBreak.Simple))
            }
        }
    }
}

@Composable
fun AdvancedScreen(model: AppModel) {
    val settings by Engine.settings.collectAsState()
    AdvancedContent(model, settings)
}

@Composable
fun AdvancedContent(model: AppModel, s: JsonObject) {
    var prints by remember { mutableStateOf(false) }
    var customProbe by remember { mutableStateOf(false) }
    var asking by remember { mutableStateOf("") }
    val many = listOf(1, 2, 4, 8, 12, 16, 24, 32, 48, 64)
    fun secs(n: Int) = t("{n} s", "n" to n)
    Column(Modifier.fillMaxSize()) {
        val max = if (roomy()) 1200.dp else 720.dp
        TopBar(t("Advanced"), { model.back() }, max)
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).align(Alignment.CenterHorizontally).widthIn(max = max).padding(horizontal = 16.dp)) {
            TwoColumns({
            SectionTitle(t("Testing"), first = true)
            Panel {
                Pick(t("Retest in the background"), t("While connected, the live server's group is tested again so the list stays current. It uses a little data each time."), s.number("retest_minutes"), listOf(0 to t("Off"), 15 to t("{n} min", "n" to 15), 30 to t("{n} min", "n" to 30), 60 to t("{n} min", "n" to 60))) { model.setting { put("retest_minutes", it) } }
                SettingRow(t("Servers at once"), note = t("Lower it if your network struggles during a big test."), trailing = { Now(iso(s.number("test_concurrency", 16).toString())) }) { asking = "many" }
                SettingRow(t("Give up after"), note = t("How long a server has to answer before it counts as failed."), trailing = { Now(secs(s.number("test_timeout_secs", 6))) }) { asking = "wait" }
                Pick(t("Speed test size"), t("The most a speed test downloads through each server. It counts against your data plan."), s.number("speed_mb", 10), listOf(1, 2, 5, 10).map { it to t("{mb} MB", "mb" to it) }) { model.setting { put("speed_mb", it) } }
                SettingRow(t("Speed test time limit"), note = t("A slow server stops here, and its speed comes from what arrived."), trailing = { Now(secs(s.number("speed_secs", 10))) }) { asking = "speed" }
                val from = s.text("speed_url").ifEmpty { CLOUDFLARE }
                SettingRow(t("Speed test address"), note = if (from == CLOUDFLARE) "Cloudflare" else iso(from)) { asking = "from" }
                val probes = listOf("https://www.gstatic.com/generate_204" to t("Google"), "https://cp.cloudflare.com/generate_204" to t("Cloudflare"), "http://www.msftconnecttest.com/connecttest.txt" to t("Microsoft"))
                val probe = s.text("probe_url")
                Column(Modifier.fillMaxWidth().cell().padding(16.dp, 12.dp), Arrangement.spacedBy(10.dp)) {
                    Text(t("Test address"), style = MaterialTheme.typography.bodyLarge)
                    Prose(t("A tiny page fetched through each server to see if it answers. If one is blocked where you are, pick another."), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    val custom = probe.isNotEmpty() && probes.none { it.first == probe }
                    Choices(probes + ("" to t("Custom")), if (custom) "" else probe) { url -> if (url.isEmpty()) customProbe = true else model.setting { put("probe_url", url) } }
                    if (custom) Text(iso(probe), style = MaterialTheme.typography.bodySmall.copy(textDirection = TextDirection.Ltr), color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                SwitchRow(t("Check that data flows"), s.flag("check_flow", true), t("A real test also downloads 64 KB and uploads 32 KB through each server that answers, so one whose data stops after the first few packets shows as failed. Uses about 100 KB per working server.")) { on -> model.setting { put("check_flow", on) } }
                SwitchRow(t("Test servers when they are added"), s.flag("test_after_import", true), t("So the working ones rise to the top")) { on -> model.setting { put("test_after_import", on) } }
                SwitchRow(t("Remove failed servers after a test"), s.flag("remove_failed_after_test"), t("Skipped when none worked")) { on -> model.setting { put("remove_failed_after_test", on) } }
            }
            }) { alone ->
            SectionTitle(t("Censorship"), first = alone)
            Panel {
                val split = splitOf(s)
                SettingRow(t("How to split"), note = t("Used while Get past site filters is on") + " · " + iso("${split.first}, ${split.second}, ${split.third}")) { asking = "split" }
                SwitchRow(t("Find a split that works on its own"), s.flag("try_splits", true), t("When a TLS server fails a test or doesn't answer when you connect, it is tried again with the split, with F&F and with a decoy that shows the network an allowed site first. What works is kept for that server on this network and used when it connects. Servers whose link sets its own split are left as they are.")) { on -> model.setting { put("try_splits", on) } }
                SwitchRow(t("Stronger split for Cloudflare servers"), s.flag("ff"), t("Leave it off unless servers fail only on this network")) { on -> model.setting { put("ff", on) } }
                val print = s.text("default_fingerprint")
                SettingRow(t("Default TLS fingerprint"), note = fingerprints().firstOrNull { it.first == print }?.second ?: print, icon = R.drawable.ic_finger_print) { prints = true }
            }
            SectionTitle(t("Engine"))
            Panel {
                SwitchRow(t("Multiplexing"), s.flag("mux"), t("Carries many connections over one, which can help on slow links. Works with VLESS and VMess servers that allow it.")) { on -> model.setting { put("mux", on) } }
                Pick(t("Log detail"), t("How much the engine writes to Logs."), s.text("log_level").ifEmpty { "warning" }, listOf("error" to t("Errors"), "warning" to t("Warnings"), "info" to t("Everything"), "debug" to t("Debug"))) { model.setting { put("log_level", it) } }
            }
            }
            Spacer(Modifier.height(24.dp + roomBelow()))
        }
    }
    val close = { asking = "" }
    when (asking) {
        "many" -> PickSheet(t("Servers at once"), null, many.map { it to iso(it.toString()) }, s.number("test_concurrency", 16), close) { model.setting { put("test_concurrency", it) } }
        "wait" -> AskNumber(t("Give up after"), s.number("test_timeout_secs", 6), 2..30, close) { model.setting { put("test_timeout_secs", it) } }
        "speed" -> AskNumber(t("Speed test time limit"), s.number("speed_secs", 10), 5..30, close) { model.setting { put("speed_secs", it) } }
        "from" -> SpeedFrom(s.text("speed_url").ifEmpty { CLOUDFLARE }, close) { model.setting { put("speed_url", it) } }
        "split" -> SplitSheet(splitOf(s), close) { (packets, length, delay) ->
            model.setting {
                put("fragment_settings", buildJsonObject {
                    put("packets", packets)
                    for ((key, text) in listOf("length" to length, "delay" to delay)) put(key, JsonArray(rangeOf(text)!!.toList().map(::JsonPrimitive)))
                })
            }
        }
    }
    if (customProbe) {
        AskText(t("Custom test address"), s.text("probe_url").ifEmpty { "https://" }, { customProbe = false }, link = true) { url -> model.setting { put("probe_url", url.trim()) } }
    }
    if (prints) {
        PickSheet(
            t("Default TLS fingerprint"), t("Which browser TunRay looks like to TLS servers. Used only when a link doesn't say. No disguise is the easiest to spot."),
            fingerprints(), s.text("default_fingerprint"), { prints = false },
        ) { model.setting { put("default_fingerprint", it) } }
    }
}

private const val CLOUDFLARE = "https://speed.cloudflare.com/__down?bytes={bytes}"

@Composable
internal fun Now(text: String) = Text(text, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.titleSmall.tabular, maxLines = 1, softWrap = false)

/** "a-b" or "a", whole numbers, a no more than b. */
internal fun rangeOf(text: String): Pair<Int, Int>? {
    val m = Regex("""\s*(\d{1,5})\s*(?:-\s*(\d{1,5})\s*)?""").matchEntire(text) ?: return null
    val a = m.groupValues[1].toInt()
    val b = m.groupValues[2].toIntOrNull() ?: a
    return if (a <= b) a to b else null
}

/** The split as it's typed: which packets, the size of a piece and the pause between pieces. */
internal fun splitOf(s: JsonObject): Triple<String, String, String> {
    val saved = s["fragment_settings"] as? JsonObject
    fun range(key: String, or: String) = (saved?.get(key) as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.intOrNull }?.takeIf { it.size == 2 }?.let { (a, b) -> if (a == b) "$a" else "$a-$b" } ?: or
    return Triple(saved?.text("packets")?.ifEmpty { null } ?: "tlshello", range("length", "100-200"), range("delay", "10-20"))
}

@Composable
internal fun SplitSheet(start: Triple<String, String, String>, onClose: () -> Unit, onSave: (Triple<String, String, String>) -> Unit) {
    var packets by remember { mutableStateOf(start.first) }
    var length by remember { mutableStateOf(start.second) }
    var delay by remember { mutableStateOf(start.third) }
    val badPackets = packets.trim() != "tlshello" && rangeOf(packets) == null
    val range = t("Use a number or a range with the smaller number first, such as 100-200")
    Sheet(onClose, t("How to split"), t("tlshello splits only the TLS hello. A range like 1-3 splits the first packets of any kind. Sizes and pauses are ranges, and each piece picks a value in between."), {
        MainButton(t("Save"), Modifier.fillMaxWidth(), enabled = !badPackets && rangeOf(length) != null && rangeOf(delay) != null) {
            onClose()
            onSave(Triple(rangeOf(packets)?.let { (a, b) -> "$a-$b" } ?: "tlshello", length, delay))
        }
    }) {
        Column(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(8.dp)) {
            Field(packets, t("Which packets"), "tlshello", if (badPackets) t("For the packets, use tlshello or a range such as 1-3") else null, plain = true) { packets = it }
            Field(length, t("Piece size, bytes"), "100-200", if (rangeOf(length) == null) range else null, plain = true) { length = it }
            Field(delay, t("Pause, ms"), "10-20", if (rangeOf(delay) == null) range else null, plain = true) { delay = it }
            QuietButton(t("Use the usual values"), Modifier.fillMaxWidth()) { packets = "tlshello"; length = "100-200"; delay = "10-20" }
        }
    }
}

@Composable
private fun SpeedFrom(start: String, onClose: () -> Unit, onSave: (String) -> Unit) {
    var url by remember { mutableStateOf(start) }
    Sheet(onClose, t("Speed test address"), t("Speed tests download from here, only when you run one. {bytes} in the address becomes the size. The default is Cloudflare.", "bytes" to "{bytes}"), {
        MainButton(t("Save"), Modifier.fillMaxWidth(), enabled = url.trim().startsWith("http")) { onClose(); onSave(url.trim()) }
    }) {
        Column(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(8.dp)) {
            Field(url, t("Speed test address"), CLOUDFLARE, null, plain = true) { url = it }
            if (url != CLOUDFLARE) QuietButton(t("Use Cloudflare"), Modifier.fillMaxWidth()) { url = CLOUDFLARE }
        }
    }
}

internal fun requests(n: Long): String = if (n == 1L) t("1 request") else t("{n} requests", "n" to n)
