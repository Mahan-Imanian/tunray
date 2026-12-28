// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.os.Bundle
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import app.tunray.android.App
import app.tunray.android.Choice
import app.tunray.android.Message
import app.tunray.android.Pick
import app.tunray.android.Prefs
import app.tunray.android.Status
import app.tunray.android.choose
import app.tunray.android.engine.Engine
import app.tunray.android.engine.EngineError
import app.tunray.android.engine.ImportSummary
import app.tunray.android.engine.Routing
import app.tunray.android.engine.Speeds
import app.tunray.android.engine.SubUpdate
import app.tunray.android.engine.json
import app.tunray.android.importFailed
import app.tunray.android.iso
import app.tunray.android.joined
import app.tunray.android.looksImportable
import app.tunray.android.statusOf
import app.tunray.android.subscriptionUrl
import app.tunray.android.t
import app.tunray.android.vpn.Tunnel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

enum class Tab { Home, Servers, Rules, Settings }

enum class Page { Apps, Logs, Activity, Licences, Advanced, Connection, Switching }

/** Where the user is in the app, and what its buttons do. */
class AppModel : ViewModel() {
    var tab by mutableStateOf(Tab.Home)
        private set
    val pages = mutableStateListOf<Page>()
    var adding by mutableStateOf(false)
    /** Text another app sent, waiting for a yes. */
    var offer by mutableStateOf<String?>(null)
    /** Set while the app explains the VPN question, before Android asks it. */
    var explainVpn by mutableStateOf<(() -> Unit)?>(null)
    /** The last thing that went wrong, shown on Home until the next try. */
    var problem by mutableStateOf<Message?>(null)

    /** The last speed test of the live connection, for the server it ran through. */
    var speedNow by mutableStateOf<SpeedNow?>(null)
    var speedTesting by mutableStateOf(false)
        private set

    /** Set while the last result still shows on Home. */
    var speedShown by mutableStateOf(false)
        private set

    /** The speeds of the last seconds, for the lines on Home. */
    var trail by mutableStateOf(emptyList<Speeds>())

    fun trace(now: Speeds) {
        trail = (trail + now).takeLast(TRAIL)
    }

    /** The start of the last connection the phone answered with a tap of its own. */
    var celebrated: Long? = null
    var busy by mutableStateOf(false)
        private set
    /** Why the last import failed, shown next to the button that started it. */
    var importProblem by mutableStateOf<Message?>(null)
    val snackbar = SnackbarHostState()

    /** Messages end with the activity that shows them. */
    var scope: CoroutineScope = App.scope

    var onConnect: () -> Unit = {}
    var onDisconnect: () -> Unit = {}

    fun open(next: Tab) {
        pages.clear()
        tab = next
    }

    /** Leaves the page on top. A second tap while it slides away finds nothing left to close. */
    fun back() {
        pages.removeLastOrNull()
    }

    fun save(to: Bundle) {
        to.putString("tab", tab.name)
        to.putStringArrayList("pages", ArrayList(pages.map { it.name }))
        to.putBoolean("adding", adding)
        to.putString("offer", offer?.take(100_000))
    }

    private var restored = false

    /** After Android ended the app. An activity that was only made anew still has all of this. */
    fun restore(from: Bundle?) {
        if (restored) return
        restored = true
        from?.getString("tab")?.let { tab = Tab.valueOf(it) }
        from?.getStringArrayList("pages")?.forEach { pages += Page.valueOf(it) }
        adding = from?.getBoolean("adding") == true
        offer = from?.getString("offer")
    }

    fun connect() {
        problem = null
        if (Engine.state.value.servers.isEmpty()) adding = true else onConnect()
    }

    /** Uses this server now, connected or not. */
    fun use(pick: Pick) {
        Prefs.set(pick)
        // The server in use stays connected.
        val s = Engine.state.value
        if (pick.server != null && s.conn.liveId == pick.server && statusOf(s.conn, s.health, Tunnel.held.value, Tunnel.choosing.value) == Status.On) return
        if (pick.server == null && Tunnel.status.value == Status.On && choose(s.servers, pick, System.currentTimeMillis()) == Choice.Go(s.conn.liveId.orEmpty())) return say(t("You're on the fastest server"))
        connect()
    }

    /** Adds what was copied, or opens the sheet where it can be fixed. */
    fun paste(text: String?) {
        if (!text.isNullOrBlank() && looksImportable(text)) return import(text)
        adding = true
        importProblem = Message(if (text.isNullOrBlank()) t("The clipboard is empty") else t("No server links found there"))
    }

    /** Opens the search for a WARP connection and starts it, unless one is running. */
    fun findWarp() {
        wantsWarp = true
        adding = true
    }

    /** Set when the add sheet should open on the WARP search. */
    var wantsWarp = false

    fun say(text: String) {
        // A snackbar would sit under the open sheet, so the sheet shows it instead.
        if (adding) {
            importProblem = Message(text)
            return
        }
        scope.launch {
            snackbar.currentSnackbarData?.dismiss()
            snackbar.showSnackbar(text)
        }
    }

    /** The same with a way back, for something that was just removed. */
    fun undoable(text: String, undo: () -> Unit) {
        scope.launch {
            snackbar.currentSnackbarData?.dismiss()
            if (snackbar.showSnackbar(text, t("Undo"), duration = SnackbarDuration.Long) == SnackbarResult.ActionPerformed) undo()
        }
    }

    /** Runs a request and shows what went wrong, if anything did. */
    fun run(work: suspend () -> Unit) {
        App.scope.launch {
            try {
                work()
            } catch (e: EngineError) {
                say(t(e.message ?: "Something went wrong"))
            }
        }
    }

    fun import(text: String, done: () -> Unit = {}) {
        val url = subscriptionUrl(text)
        import(
            buildJsonObject {
                put("from", if (url != null) "url" else "text")
                if (url != null) put("url", url) else put("text", text)
            },
            done,
        )
    }

    fun import(source: JsonObject, done: () -> Unit = {}) = import(listOf(source), done)

    fun import(sources: List<JsonObject>, done: () -> Unit = {}) {
        if (busy) return
        val first = Engine.state.value.servers.isEmpty()
        busy = true
        importProblem = null
        run {
            try {
                val s = sources.map { source -> json.decodeFromJsonElement<ImportSummary>(Engine.request("import") { put("source", source) }) }.reduce { a, b ->
                    ImportSummary(a.added + b.added, a.duplicates + b.duplicates, a.skipped + b.skipped, a.ids + b.ids, b.group ?: a.group, a.subscriptions + b.subscriptions, b.waiting ?: a.waiting)
                }
                // Nothing new keeps the sheet open, with what was typed, so it can be fixed.
                if (s.added == 0 && s.waiting == null) {
                    importProblem = Message(if (s.duplicates > 0) t("These servers are already in your list") else t("No server links found there"))
                    return@run
                }
                done()
                say(
                    when {
                        s.waiting != null -> t("Subscription saved. It has no servers right now, so TunRay will ask again.")
                        s.added > 0 -> joined(t("Added {n} servers", "n" to s.added), if (s.duplicates > 0) t("{n} were already there", "n" to s.duplicates) else "", if (s.skipped.isNotEmpty()) t("{n} couldn't be read", "n" to s.skipped.size) else "")
                        s.duplicates > 0 -> t("These servers are already in your list")
                        else -> t("No server links found there")
                    },
                )
                if (s.added > 0) {
                    // One test at a time: with another running, the engine adds these to it.
                    if (s.ids.isNotEmpty() && (Engine.settings.value["test_after_import"] as? JsonPrimitive)?.booleanOrNull != false) test(s.ids)
                    // A live connection stays with its own group.
                    if (Tunnel.status.value == Status.Off) s.group?.let { Prefs.set(Pick(it)) }
                    // The first servers lead to the button that uses them.
                    open(if (first) Tab.Home else Tab.Servers)
                }
            } catch (e: EngineError) {
                importProblem = importFailed(e.message.orEmpty())
            } finally {
                busy = false
                // A paste from Home has no sheet open to say why it failed.
                if (importProblem != null) adding = true
            }
        }
    }

    fun test(ids: List<String>?, kind: String = "real") = run {
        Engine.asked = ids.orEmpty().toSet()
        Engine.request("test") {
            if (ids != null) put("ids", JsonArray(ids.map(::JsonPrimitive)))
            put("kind", kind)
        }
    }

    /** Shows a result on Home. */
    fun showSpeed(now: SpeedNow) {
        speedNow = now
        speedShown = true
    }

    /** Downloads through the live connection and keeps the speed it reached. */
    fun testConnection() {
        if (speedTesting) return
        val live = Engine.state.value.conn.liveId
        speedTesting = true
        speedShown = true
        App.scope.launch {
            var held = false
            try {
                val r = Engine.request("speed_test_current").jsonObject
                val bps = r["bytes_per_sec"]?.jsonPrimitive?.longOrNull
                if (r["result"]?.jsonPrimitive?.contentOrNull == "ok" && bps != null) {
                    speedNow = SpeedNow(live, bps, System.currentTimeMillis())
                    held = true
                }
                else say(t(r["reason"]?.jsonPrimitive?.contentOrNull ?: "The speed test didn't finish"))
            } catch (e: EngineError) {
                say(t(e.message ?: "The speed test didn't finish"))
            } finally {
                speedTesting = false
            }
            if (held) delay(8_000)
            if (!speedTesting) speedShown = false
        }
    }

    /** Reconnects a live WARP server for another IP address, and says what came of it. */
    fun newWarpIp() = run {
        val r = Engine.request("new_warp_ip").jsonObject
        val ip = r["ip"]?.jsonPrimitive?.contentOrNull.orEmpty()
        say(
            when (r["result"]?.jsonPrimitive?.contentOrNull) {
                "changed" -> t("New IP address: {ip}", "ip" to ip)
                "same" -> t("WARP gave the same IP address again")
                "varies" -> t("WARP WireGuard changes your IP address by itself")
                "unread" -> t("Reconnected, but the new IP address couldn't be checked")
                else -> t("Something went wrong")
            },
        )
    }

    /** Gets new servers from the provider, then tries again with them. */
    fun updateAndConnect(id: String?) {
        if (updating) return
        updating = true
        run {
            try {
                val done: List<SubUpdate> = json.decodeFromJsonElement(
                    Engine.request("update_subs") { if (id != null) put("ids", JsonArray(listOf(JsonPrimitive(id)))) },
                )
                val failed = done.firstOrNull { it.error != null }
                if (failed != null && done.all { it.error != null }) problem = importFailed(failed.error.orEmpty()) else connect()
            } finally {
                updating = false
            }
        }
    }

    /** Turns on the setting that gets past filters on site names, then connects. */
    fun passFilters() = run {
        Engine.setSettings { put("fragment", true) }
        connect()
    }

    var updating by mutableStateOf(false)
        private set

    fun updateSubs(id: String?) = run {
        val done: List<SubUpdate> = json.decodeFromJsonElement(
            Engine.request("update_subs") { if (id != null) put("ids", JsonArray(listOf(JsonPrimitive(id)))) },
        )
        val failed = done.firstOrNull { it.error != null }
        say(
            if (failed != null) t("{name} didn't update: {error}", "name" to iso(failed.name), "error" to t(failed.error.orEmpty()))
            else joined(t("Updated. {added} new, {removed} gone.", "added" to done.sumOf { it.added }, "removed" to done.sumOf { it.removed }), done.sumOf { it.filtered }.let { if (it > 0) t("Your filter left out {n}.", "n" to it) else "" }),
        )
    }

    fun setting(change: JsonObjectBuilder.() -> Unit) = run { Engine.setSettings(change) }

    /** Changes the rules as they are when it's saved, which may be after another change. */
    fun routing(change: (Routing) -> Routing) = setting { put("routing", json.encodeToJsonElement(change(routingOf(Engine.settings.value)))) }
}

data class SpeedNow(val server: String?, val bytesPerSec: Long, val at: Long)
