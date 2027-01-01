// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.os.Bundle
import android.os.SystemClock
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
import app.tunray.android.R
import app.tunray.android.Status
import app.tunray.android.choose
import app.tunray.android.engine.Engine
import app.tunray.android.engine.EngineError
import app.tunray.android.engine.ImportSummary
import app.tunray.android.engine.Notice
import app.tunray.android.engine.Routing
import app.tunray.android.engine.Speeds
import app.tunray.android.engine.SubUpdate
import app.tunray.android.engine.json
import app.tunray.android.explain
import app.tunray.android.importFailed
import app.tunray.android.iso
import app.tunray.android.joined
import app.tunray.android.looksImportable
import app.tunray.android.statusOf
import app.tunray.android.steadied
import app.tunray.android.subscriptionUrl
import app.tunray.android.t
import app.tunray.android.vpn.NetworkWatch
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

enum class Page { Apps, Logs, Activity, Licences, Advanced, Connection, Switching, Subs, Ports, Privacy }

class AppModel : ViewModel() {
    var tab by mutableStateOf(Tab.Home)
        private set
    val pages = mutableStateListOf<Page>()
    var adding by mutableStateOf(false)
    var offer by mutableStateOf<String?>(null)
    /** Set while the app explains the VPN question, before Android asks it. */
    var explainVpn by mutableStateOf<(() -> Unit)?>(null)
    /** The user came from the message about a new version, so the app asks once it can be installed. */
    var installing by mutableStateOf(false)
    var toldReady: String? = null

    /** The last thing that went wrong, shown on Home until the next try. */
    var problem by mutableStateOf<Message?>(null)

    var speedNow by mutableStateOf<SpeedNow?>(null)
    var speedTesting by mutableStateOf(false)
        private set

    /** Set while the last result still shows on Home. */
    var speedShown by mutableStateOf(false)
        private set

    /** The speeds of the last seconds, for the lines on Home. */
    var trail by mutableStateOf(emptyList<Speeds>())

    /** The speeds written on Home. They hold still while [trail] moves. */
    var written by mutableStateOf(Speeds())
        private set

    private var traced = 0L
    private var wroteUp = 0L
    private var wroteDown = 0L

    /** Takes what a second brought. Traffic comes in bursts, so each step goes only part of the way and the line stays calm. */
    fun trace(now: Speeds, at: Long = SystemClock.uptimeMillis()) {
        val last = trail.lastOrNull()?.takeIf { at - traced < 4_000 }
        fun ease(from: Long, to: Long) = (from + (to - from) * .45).toLong().let { if (it < 1_000) 0 else it }
        trail = if (last == null) listOf(now) else (trail + Speeds(ease(last.up, now.up), ease(last.down, now.down))).takeLast(TRAIL)
        traced = at
        val new = trail.last()
        val up = if (last == null) new.up else steadied(written.up, new.up, at - wroteUp)
        val down = if (last == null) new.down else steadied(written.down, new.down, at - wroteDown)
        if (up != written.up) wroteUp = at
        if (down != written.down) wroteDown = at
        written = Speeds(up, down)
    }

    var celebrated: Long? = null

    /** When the connection being made was asked for, and how long the last one took. */
    var asked = 0L
    var took by mutableStateOf<Long?>(null)
    var busy by mutableStateOf(false)
        private set
    var importProblem by mutableStateOf<Message?>(null)
    val notes = Notes()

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
        if (Engine.ready.value && Engine.state.value.servers.isEmpty()) adding = true else onConnect()
    }

    /** Uses this server now, connected or not. */
    fun use(pick: Pick) {
        Prefs.set(pick)
        val s = Engine.state.value
        if (pick.server != null && s.conn.liveId == pick.server && statusOf(s.conn, s.health, Tunnel.held.value, Tunnel.choosing.value) == Status.On) return
        if (pick.server == null && Tunnel.status.value == Status.On && choose(s.servers, pick, System.currentTimeMillis(), NetworkWatch.since) == Choice.Go(s.conn.liveId.orEmpty())) return say(Note(t("You're on the fastest server"), tone = Tone.Good, icon = R.drawable.ic_bars))
        connect()
    }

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

    var wantsWarp = false

    /** Something the engine has to say: a failure stays on Home, the rest passes by. */
    fun hear(n: Notice) {
        if (n.level in setOf("info", "success") && n.kind == null) return
        // The engine checks the network before it says a server failed, which can end after a disconnect.
        if (Tunnel.left.value && n.kind in setOf("connect_failed", "switch_failed", "server_down")) return
        val m = explain(n)
        val stays = m.error && n.kind != "sub_expiring" && n.kind != "sub_quota"
        if (stays) problem = m
        if (!stays || tab != Tab.Home) say(Note(m.title, m.body, if (n.level == "error") Tone.Bad else Tone.Plain))
    }

    fun say(text: String, tone: Tone = Tone.Plain) = say(Note(text, tone = tone))

    fun say(note: Note) {
        // It would sit under the open sheet, so the sheet shows it instead.
        if (adding) importProblem = Message(note.title, note.body) else scope.launch { notes.show(note) }
    }

    fun undoable(text: String, undo: () -> Unit) {
        scope.launch { notes.show(Note(text, icon = R.drawable.ic_trash, undo = undo)) }
    }

    fun run(work: suspend () -> Unit) {
        App.scope.launch {
            try {
                work()
            } catch (e: EngineError) {
                say(t(e.message ?: "Something went wrong"), Tone.Bad)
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
                    Tone.Good,
                )
                if (s.added > 0) {
                    // One test at a time: with another running, the engine adds these to it.
                    if (s.ids.isNotEmpty() && (Engine.settings.value["test_after_import"] as? JsonPrimitive)?.booleanOrNull != false) test(s.ids)
                    if (Tunnel.status.value == Status.Off) s.group?.let { Prefs.set(Pick(it)) }
                    open(if (first) Tab.Home else Tab.Servers)
                }
            } catch (e: EngineError) {
                importProblem = importFailed(e.message.orEmpty())
            } finally {
                busy = false
                if (importProblem != null) adding = true
            }
        }
    }

    fun test(ids: List<String>?, kind: String = "real") = run {
        Engine.ask(ids ?: Engine.state.value.servers.map { it.id }, kind)
        Engine.request("test") {
            if (ids != null) put("ids", JsonArray(ids.map(::JsonPrimitive)))
            put("kind", kind)
        }
    }

    internal fun showSpeed(now: SpeedNow) {
        speedNow = now
        speedShown = true
    }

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
                    showSpeed(SpeedNow(live, bps, System.currentTimeMillis()))
                    held = true
                }
                else say(t(r["reason"]?.jsonPrimitive?.contentOrNull ?: "The speed test didn't finish"), Tone.Bad)
            } catch (e: EngineError) {
                say(t(e.message ?: "The speed test didn't finish"), Tone.Bad)
            } finally {
                speedTesting = false
            }
            if (held) delay(8_000)
            if (!speedTesting) speedShown = false
        }
    }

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
            if (r["result"]?.jsonPrimitive?.contentOrNull == "changed") Tone.Good else Tone.Plain,
        )
    }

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

    /** A connect tries the ways past a filter by itself, unless that was turned off. */
    fun passFilters() = run {
        Engine.setSettings { put("try_splits", true) }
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
            if (failed != null) Tone.Bad else Tone.Good,
        )
    }

    fun setting(change: JsonObjectBuilder.() -> Unit) = run { Engine.setSettings(change) }

    /** Changes the rules as they are when it's saved, which may be after another change. */
    fun routing(change: (Routing) -> Routing) = setting { put("routing", json.encodeToJsonElement(change(routingOf(Engine.settings.value)))) }
}

data class SpeedNow(val server: String?, val bytesPerSec: Long, val at: Long)
