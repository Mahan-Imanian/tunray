// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import app.tunray.android.I18n
import app.tunray.android.Lang
import app.tunray.android.countryName
import app.tunray.android.countryOf
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Snapshot
import app.tunray.android.iso
import app.tunray.android.land
import app.tunray.android.t
import java.text.Collator
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/** A list to choose from: countries, or the user's groups. */
private enum class Ask { Home, Countries, Avoid, Groups }

private class Item(val id: String, val label: String, val count: Int, val flag: Boolean)

@Composable
fun SwitchingScreen(model: AppModel) {
    val settings by Engine.settings.collectAsState()
    val state by Engine.state.collectAsState()
    SwitchingContent(model, settings, state)
}

/** Where TunRay may move the connection by itself. */
@Composable
fun SwitchingContent(model: AppModel, settings: JsonObject, s: Snapshot) {
    val rules = settings["switching"] as? JsonObject ?: JsonObject(emptyMap())
    fun word(key: String, or: String? = null) = (rules[key] as? JsonPrimitive)?.contentOrNull ?: or
    fun list(key: String) = (rules[key] as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.contentOrNull }.orEmpty()
    // As they are when it's saved, which may be after another change.
    fun set(key: String, value: JsonElement) = model.run {
        val now = Engine.settings.value["switching"] as? JsonObject ?: rules
        Engine.setSettings { put("switching", JsonObject(now + (key to value))) }
    }
    var ask by remember { mutableStateOf<Ask?>(null) }
    val home = word("home")
    val known = home ?: s.homeCountry
    val countries = word("countries", "any")!!
    val groups = word("groups", "any")!!
    val avoidHome = settings["switching"] == null || (rules["avoid_home"] as? JsonPrimitive)?.contentOrNull != "false"
    fun names(list: List<String>) = list.map(::countryName).sorted().joinToString(comma()) { iso(it) }

    Column(Modifier.fillMaxSize()) {
        TopBar(t("Automatic switching"), { model.back() })
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).align(Alignment.CenterHorizontally).widthIn(max = 720.dp).padding(horizontal = 16.dp)) {
            Text(t("Where TunRay may take your connection when it changes the server by itself. A server you pick yourself always connects."), Modifier.padding(4.dp, 0.dp, 4.dp, 12.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
            Panel {
                SwitchRow(t("Never switch to my own country"), avoidHome, t("Skips servers that show sites the country you're in. That includes WARP, which keeps your country. A server you connected to yourself in your own country stays allowed.")) { set("avoid_home", JsonPrimitive(it)) }
                if (avoidHome) SettingRow(
                    t("Your country"), trailing = known?.let { { Flag(it, 32.dp) } },
                    note = when {
                        home != null -> countryName(home)
                        known != null -> t("Automatic: {name}", "name" to iso(countryName(known)))
                        else -> t("TunRay couldn't tell yet, so this rule isn't working. Pick your country.")
                    },
                ) { ask = Ask.Home }
            }
            Spacer(Modifier.height(12.dp))
            Panel {
                Pick(
                    t("Countries to switch to"),
                    when (countries) { "same" -> t("Only servers in the country of the server you connected to."); "only" -> t("Only servers in the countries you add here."); else -> t("Any country, apart from the ones you rule out.") },
                    countries, listOf("any" to t("Any country"), "same" to t("Same country"), "only" to t("Only these")),
                ) { set("countries", JsonPrimitive(it)) }
                if (countries == "only") SettingRow(t("Add a country"), note = names(list("country_list")).ifEmpty { null }) { ask = Ask.Countries }
                SettingRow(t("Countries to never switch to"), note = names(list("avoid")).ifEmpty { t("These are always skipped, whatever the other rules allow.") }) { ask = Ask.Avoid }
            }
            Spacer(Modifier.height(12.dp))
            Panel {
                Pick(
                    t("Groups to switch to"),
                    when (groups) { "own" -> t("Only servers in the group of the server you connected to."); "only" -> t("Only servers in the groups you add here."); else -> t("Another group is used only when none of its own answers, and TunRay goes back once one does.") },
                    groups, listOf("any" to t("Any group"), "own" to t("Same group"), "only" to t("Only these")),
                ) { set("groups", JsonPrimitive(it)) }
                if (groups == "only") SettingRow(t("Add a group"), note = list("group_list").joinToString(comma()) { iso(groupName(it)) }.ifEmpty { null }) { ask = Ask.Groups }
            }
            if (s.servers.isNotEmpty()) {
                val open = s.servers.count { !it.byHand }
                Text(
                    (if (open > 0) t("TunRay can pick {n} of your {total} servers by itself right now.", "n" to open, "total" to s.servers.size) else t("None of your servers fits these rules, so TunRay won't pick one by itself.")) + " " + t("Test your servers to read the country of each."),
                    Modifier.padding(4.dp, 16.dp), if (open > 0) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall,
                )
            }
            Spacer(Modifier.height(24.dp + roomBelow()))
        }
    }
    val every = rememberCountries()
    val all = remember(ask != null, every) { if (ask == null) emptyList() else allCountries(s, every) }
    when (val what = ask) {
        null -> {}
        Ask.Home -> ListSheet(t("Your country"), t("TunRay reads it over your own internet while no VPN is on. Pick it yourself if this is wrong."), listOf(Item("", t("Automatic"), 0, false)) + all, listOf(home.orEmpty()), true, { ask = null }) { set("home", it.first().ifEmpty { null }?.let(::JsonPrimitive) ?: JsonNull) }
        Ask.Groups -> ListSheet(t("Groups to switch to"), null, s.servers.groupBy { it.group }.map { (name, all) -> Item(name, groupName(name), all.size, false) }, list("group_list"), false, { ask = null }) { set("group_list", JsonArray(it.map(::JsonPrimitive))) }
        else -> {
            val key = if (what == Ask.Avoid) "avoid" else "country_list"
            ListSheet(if (what == Ask.Avoid) t("Countries to never switch to") else t("Countries to switch to"), null, all, list(key), false, { ask = null }) { set(key, JsonArray(it.map(::JsonPrimitive))) }
        }
    }
}

/** Every country in the order of its names. Naming and sorting them takes seconds on a slow phone, so it is done once, beside the screen. */
@Composable
private fun rememberCountries(): List<Pair<String, String>> {
    val lang = I18n.lang
    var made by remember { mutableStateOf(countries.takeIf { it.first == lang }?.second.orEmpty()) }
    LaunchedEffect(lang) {
        if (countries.first != lang) countries = lang to withContext(Dispatchers.Default) {
            val by = Collator.getInstance(I18n.locale)
            Locale.getISOCountries().map { it to countryName(it) }.sortedBy { by.getCollationKey(it.second) }
        }
        made = countries.second
    }
    return made
}

private var countries: Pair<Lang?, List<Pair<String, String>>> = null to emptyList()

/** The ones the user has servers in come first. */
private fun allCountries(s: Snapshot, all: List<Pair<String, String>>): List<Item> {
    val had = s.servers.mapNotNull { it.country ?: it.land }.groupingBy { it }.eachCount()
    return all.map { (code, name) -> Item(code, name, had[code] ?: 0, true) }.sortedByDescending { it.count > 0 }
}

@Composable
private fun ListSheet(title: String, note: String?, items: List<Item>, chosen: List<String>, single: Boolean, onClose: () -> Unit, onSave: (List<String>) -> Unit) {
    var picked by remember { mutableStateOf(chosen) }
    var query by remember { mutableStateOf("") }
    val q = query.trim()
    // A country is also found by its cities and its name in another language, as in a server's name.
    val shown = remember(q, items) { if (q.isEmpty()) items else countryOf(q).let { named -> items.filter { it.label.contains(q, true) || it.flag && (it.id.equals(q, true) || it.id == named) } } }
    Sheet(onClose, title, note, if (single) null else ({ MainButton(t("Save"), Modifier.fillMaxWidth()) { onClose(); onSave(picked) } })) {
        if (items.size > 8) SearchField(query, t("Search countries"), t("Search countries"), Modifier.padding(16.dp, 0.dp, 16.dp, 8.dp)) { query = it }
        LazyColumn(Modifier.heightIn(max = 420.dp)) {
            if (shown.isEmpty()) item { Text(t("Nothing matches."), Modifier.padding(20.dp, 16.dp), MaterialTheme.colorScheme.onSurfaceVariant) }
            items(shown, { it.id }) { item ->
                val on = item.id in picked
                Row(
                    Modifier.fillMaxWidth().toggleable(on, role = if (single) Role.RadioButton else Role.Checkbox) {
                        if (single) { onClose(); onSave(listOf(item.id)) } else picked = if (on) picked - item.id else picked + item.id
                    }.heightIn(min = 56.dp).padding(horizontal = 20.dp, vertical = 6.dp),
                    Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
                ) {
                    if (item.flag) Flag(item.id, 32.dp)
                    Column(Modifier.weight(1f)) {
                        Text(item.label, style = MaterialTheme.typography.bodyLarge)
                        if (item.count > 0) Text(if (item.count == 1) t("1 server") else t("{n} servers", "n" to item.count), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    if (single) RadioButton(on, null) else Checkbox(on, null)
                }
            }
        }
    }
}

private fun comma() = when (I18n.locale.language) { "fa" -> "، "; "zh" -> "、"; else -> ", " }
