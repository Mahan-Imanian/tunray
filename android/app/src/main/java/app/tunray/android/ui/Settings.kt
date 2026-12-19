// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.provider.Settings
import android.util.Base64
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import app.tunray.android.BuildConfig
import app.tunray.android.I18n
import app.tunray.android.Lang
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Theme
import app.tunray.android.engine.Activity
import app.tunray.android.engine.Engine
import app.tunray.android.engine.LogLine
import app.tunray.android.engine.json
import app.tunray.android.iso
import app.tunray.android.t
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

private fun JsonObject.flag(key: String, or: Boolean = false) = (this[key] as? JsonPrimitive)?.booleanOrNull ?: or
private fun JsonObject.number(key: String, or: Int = 0) = (this[key] as? JsonPrimitive)?.intOrNull ?: or
private fun JsonObject.text(key: String) = (this[key] as? JsonPrimitive)?.contentOrNull.orEmpty()

/** Choices the phone keeps itself, gathered so tests can render the screen. */
data class OwnSettings(val theme: Theme = Theme.System, val reduceMotion: Boolean = false, val onBoot: Boolean = false, val hold: Boolean = false)

@Composable
fun SettingsScreen(model: AppModel) {
    val settings by Engine.settings.collectAsState()
    val theme by Prefs.theme.collectAsState()
    val reduce by Prefs.reduceMotion.collectAsState()
    val boot by Prefs.onBoot.collectAsState()
    val hold by Prefs.holdTraffic.collectAsState()
    val core by Engine.state.collectAsState()
    SettingsContent(model, settings, OwnSettings(theme, reduce, boot, hold), core.core.version)
}

@Composable
fun SettingsContent(model: AppModel, s: JsonObject, own: OwnSettings, core: String) {
    val context = LocalContext.current
    var languages by remember { mutableStateOf(false) }
    var restoring by remember { mutableStateOf<String?>(null) }
    val pickBackup = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) model.run {
            val data = withContext(Dispatchers.IO) { runCatching { context.contentResolver.openInputStream(uri)!!.use { it.readBytes() } }.getOrNull() }
            if (data == null) model.say(t("That file couldn't be read")) else restoring = Base64.encodeToString(data, Base64.NO_WRAP)
        }
    }
    val saveBackup = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri != null) model.run {
            val made = File(Engine.request("save_backup").jsonObject.getValue("path").jsonPrimitive.content)
            val saved = withContext(Dispatchers.IO) {
                // The engine's copy holds passwords too, so it doesn't stay behind.
                try { runCatching { context.contentResolver.openOutputStream(uri, "wt")!!.use { out -> made.inputStream().use { it.copyTo(out) } } }.isSuccess } finally { made.delete() }
            }
            model.say(if (saved) t("Backup saved") else t("The backup couldn't be saved there"))
        }
    }

    Column(Modifier.fillMaxSize()) {
        TopBar(t("Settings"))
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).align(Alignment.CenterHorizontally).widthIn(max = 720.dp).padding(horizontal = 16.dp)) {
            SectionTitle(t("Appearance"), first = true)
            Panel {
                SettingRow(t("Language"), note = I18n.lang.label, icon = R.drawable.ic_language) { languages = true }
            }
            Spacer(Modifier.height(12.dp))
            Panel {
                Column(Modifier.padding(16.dp, 12.dp), Arrangement.spacedBy(10.dp)) {
                    Text(t("Theme"), style = MaterialTheme.typography.bodyLarge)
                    Choices(listOf(Theme.System to t("System"), Theme.Light to t("Light"), Theme.Dark to t("Dark")), own.theme) { Prefs.set(it) }
                }
                Line()
                SwitchRow(t("Reduce motion"), own.reduceMotion, t("Turns off the animations in the app. Android's own setting is not used.")) { Prefs.setReduceMotion(it) }
            }
            SectionTitle(t("Connection"))
            Panel {
                SwitchRow(t("Connect when the device starts"), own.onBoot, t("Uses the server or group you picked last")) { Prefs.setOnBoot(it) }
                Line()
                SwitchRow(t("Block traffic if the connection ends"), own.hold, t("Apps get no internet until you connect again or disconnect yourself")) { Prefs.setHoldTraffic(it) }
            }
            Spacer(Modifier.height(12.dp))
            Panel {
                SettingRow(t("Always-on VPN"), note = t("Android's own setting: it starts TunRay and can block everything outside it"), icon = R.drawable.ic_shield_check) {
                    open(context, model, Settings.ACTION_VPN_SETTINGS)
                }
                Line()
                SettingRow(t("Battery"), note = t("If your device closes TunRay in the background, let it run without limits"), icon = R.drawable.ic_battery_100) {
                    open(context, model, Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
                }
            }
            SectionTitle(t("Automation"))
            Panel {
                SwitchRow(t("Move to a working server"), s.flag("auto_switch", true), t("Tries the whole group when your server stops answering, then the other groups")) { on -> model.setting { put("auto_switch", on) } }
                Line()
                SwitchRow(t("Keep WARP working on every network"), s.flag("warp_scout", true), t("Looks for a way to Cloudflare WARP on each network and remembers it")) { on -> model.setting { put("warp_scout", on) } }
                Line()
                SwitchRow(t("Retest in the background"), s.number("retest_minutes") > 0, t("Tests the group every 15 minutes while connected")) { on -> model.setting { put("retest_minutes", if (on) 15 else 0) } }
                Line()
                SwitchRow(t("Move to a much faster server"), s.flag("switch_to_faster"), t("After a background test"), s.number("retest_minutes") > 0) { on -> model.setting { put("switch_to_faster", on) } }
            }
            SectionTitle(t("Subscriptions"))
            Panel {
                Column(Modifier.padding(16.dp, 12.dp), Arrangement.spacedBy(10.dp)) {
                    Text(t("Update automatically"), style = MaterialTheme.typography.bodyLarge)
                    val hours = s.number("sub_auto_hours", 12)
                    val options = listOf(0 to t("Off"), 6 to t("{n} h", "n" to 6), 12 to t("{n} h", "n" to 12), 24 to t("{n} h", "n" to 24))
                    Choices(if (options.any { it.first == hours }) options else options + (hours to t("{n} h", "n" to hours)), hours) { model.setting { put("sub_auto_hours", it) } }
                }
                Line()
                SwitchRow(t("Also update through your server"), s.flag("sub_via_proxy", true), t("For providers that are blocked where you are")) { on -> model.setting { put("sub_via_proxy", on) } }
                Line()
                SwitchRow(t("Remove failed servers after a test"), s.flag("remove_failed_after_test"), t("Skipped when none worked")) { on -> model.setting { put("remove_failed_after_test", on) } }
            }
            SectionTitle(t("Censorship"))
            Panel {
                SwitchRow(t("Split the TLS hello"), s.flag("fragment"), t("Can get through filters that read the name of the site")) { on -> model.setting { put("fragment", on) } }
                Line()
                SwitchRow(t("Stronger split for Cloudflare servers"), s.flag("ff"), t("Leave both off unless servers fail only on this network")) { on -> model.setting { put("ff", on) } }
            }
            SectionTitle(t("Backup"))
            Panel {
                SettingRow(t("Save a backup"), note = t("Servers, subscriptions and rules in one file. Anyone with the file can use your servers."), icon = R.drawable.ic_arrow_down_tray) {
                    saveBackup.launch("tunray-backup-${SimpleDateFormat("yyyyMMdd-HHmm", Locale.ROOT).format(Date())}.json")
                }
                Line()
                SettingRow(t("Restore a backup"), note = t("Also takes a file from TunRay for Windows"), icon = R.drawable.ic_arrow_up_tray) { pickBackup.launch(arrayOf("*/*")) }
            }
            SectionTitle(t("Help"))
            Panel {
                SettingRow(t("Activity"), note = t("Sites your apps reached this session. It stays on this device."), icon = R.drawable.ic_clock) { model.pages += Page.Activity }
                Line()
                SettingRow(t("Logs"), icon = R.drawable.ic_command_line) { model.pages += Page.Logs }
                Line()
                SettingRow(t("Diagnostics report"), note = t("Addresses and server details are removed"), icon = R.drawable.ic_document_magnifying_glass) {
                    model.run { shareFile(context, Engine.request("save_diagnostics").jsonObject) }
                }
            }
            SectionTitle(t("About"))
            Panel {
                SettingRow("TunRay " + BuildConfig.VERSION_NAME, note = iso("Xray $core"), icon = R.drawable.ic_information_circle)
                Line()
                SettingRow(t("Licences"), icon = R.drawable.ic_document_text) { model.pages += Page.Licences }
            }
            Spacer(Modifier.height(24.dp))
        }
    }
    if (languages) {
        Sheet({ languages = false }, t("Language")) {
            for (lang in Lang.entries) Row(
                Modifier.fillMaxWidth().selectable(I18n.lang == lang, role = Role.RadioButton) {
                    languages = false
                    I18n.pick(context.applicationContext, lang)
                }.padding(horizontal = 12.dp, vertical = 4.dp),
                Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
            ) {
                RadioButton(I18n.lang == lang, null, Modifier.padding(12.dp))
                Text(lang.label, style = MaterialTheme.typography.bodyLarge)
            }
        }
    }
    var replacing by remember { mutableStateOf<String?>(null) }
    fun restore(data: String, mode: String) {
        restoring = null
        model.run {
            val r = Engine.request("restore_backup") { put("base64", data); put("mode", mode) }.jsonObject
            model.say(t("Added {n} servers", "n" to r.number("servers_added")))
        }
    }
    replacing?.let { data ->
        Confirm(t("Replace everything?"), t("Your current servers, subscriptions and rules are removed"), t("Replace"), { replacing = null }) { restore(data, "replace") }
    }
    restoring?.let { data ->
        Sheet({ restoring = null }, t("Restore a backup")) {
            SettingRow(t("Add to what's here"), icon = R.drawable.ic_plus, trailing = {}, onClick = { restore(data, "merge") })
            SettingRow(t("Replace everything"), note = t("Your current servers, subscriptions and rules are removed"), icon = R.drawable.ic_arrow_path, danger = true, onClick = { restoring = null; replacing = data })
        }
    }
}

private fun open(context: Context, model: AppModel, action: String) {
    runCatching { context.startActivity(Intent(action).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.onFailure { model.say(t("This device doesn't have that settings page")) }
}

/** Hands a report the engine wrote to another app, to keep or send. */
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

private val address = Regex("""\b\d{1,3}(\.\d{1,3}){3}\b|\b(?:[0-9a-fA-F]{1,4}:){3,7}[0-9a-fA-F]{0,4}\b""")

@Composable
fun LogsContent(model: AppModel, logs: List<LogLine>) {
    val context = LocalContext.current
    val time = remember { SimpleDateFormat("HH:mm:ss", Locale.ROOT) }
    var clearing by remember { mutableStateOf(false) }
    if (clearing) Confirm(t("Clear the logs?"), null, t("Clear"), { clearing = false }) { model.run { Engine.request("clear_logs"); Engine.logs.value = emptyList() } }
    Column(Modifier.fillMaxSize()) {
        TopBar(t("Logs"), { model.pages.removeAt(model.pages.lastIndex) }) {
            if (logs.isNotEmpty()) {
                IconAction(R.drawable.ic_document_duplicate, t("Copy without addresses")) {
                    val text = logs.joinToString("\n") { "${time.format(Date(it.at))} ${it.level} ${it.source} ${address.replace(it.line, "x.x.x.x")}" }
                    context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("TunRay", text))
                    model.say(t("Copied, with IP addresses hidden"))
                }
                IconAction(R.drawable.ic_trash, t("Clear")) { clearing = true }
            }
        }
        if (logs.isEmpty()) Empty(R.drawable.ic_command_line, t("Nothing logged yet"), t("Messages from TunRay and Xray show up here."))
        else SelectionContainer(Modifier.weight(1f).align(Alignment.CenterHorizontally)) {
            LazyColumn(Modifier.widthIn(max = 720.dp).fillMaxWidth(), contentPadding = PaddingValues(20.dp, 4.dp, 20.dp, 24.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                items(logs.asReversed()) { l ->
                    val color = when (l.level) {
                        "error" -> MaterialTheme.colorScheme.error
                        "warning" -> LocalSignal.current.warnText
                        else -> MaterialTheme.colorScheme.onSurfaceVariant
                    }
                    Column {
                        Text(iso(time.format(Date(l.at))) + " · " + l.source, style = MaterialTheme.typography.labelSmall.tabular, color = color)
                        Text(t(l.line), style = MaterialTheme.typography.bodySmall)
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
    if (clearing) Confirm(t("Clear the list of sites?"), null, t("Clear"), { clearing = false }) { model.run { Engine.request("clear_activity"); Engine.activity.value = emptyList() } }
    TopBar(t("Activity"), { model.pages.removeAt(model.pages.lastIndex) }) {
        if (list.isNotEmpty()) IconAction(R.drawable.ic_trash, t("Clear")) { clearing = true }
    }
    if (list.isEmpty()) Empty(R.drawable.ic_clock, t("Nothing yet"), t("Connect, and the sites your apps open show up here."))
    else LazyColumn(Modifier.align(Alignment.CenterHorizontally).widthIn(max = 720.dp), contentPadding = PaddingValues(20.dp, 4.dp, 20.dp, 24.dp)) {
        items(list, { "${it.host}:${it.port} ${it.outbound}" }) { a ->
            Row(Modifier.fillMaxWidth().padding(vertical = 10.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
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
                    Text(t("{n} requests", "n" to a.count), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    if (largeText()) tag()
                }
                if (!largeText()) tag()
            }
        }
    }
}

@Composable
fun LicencesScreen(model: AppModel) {
    val context = LocalContext.current
    val text = remember { runCatching { context.assets.open("licences.txt").use { it.readBytes().decodeToString() } }.getOrDefault("") }
    Column(Modifier.fillMaxSize()) {
        TopBar(t("Licences"), { model.pages.removeAt(model.pages.lastIndex) })
        LazyColumn(Modifier.align(Alignment.CenterHorizontally).widthIn(max = 720.dp).fillMaxWidth(), contentPadding = PaddingValues(20.dp, 4.dp, 20.dp, 24.dp)) {
            items(text.split("\n\n")) {
                Text(it, Modifier.padding(bottom = 12.dp), style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace, textDirection = androidx.compose.ui.text.style.TextDirection.Ltr, lineBreak = LineBreak.Simple))
            }
        }
    }
}
