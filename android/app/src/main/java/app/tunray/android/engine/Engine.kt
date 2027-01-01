// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.engine

import app.tunray.android.Prefs
import app.tunray.android.next
import app.tunray.android.WarpTimes
import android.content.Context
import android.system.Os
import app.tunray.android.App
import app.tunray.android.Places
import app.tunray.android.Updates
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong
import kotlin.math.abs
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

class EngineError(message: String) : Exception(message)

object Engine {
    /** How long the steps of the last WARP search took. */
    val warpTimes = MutableStateFlow<WarpTimes?>(null)
    val state = MutableStateFlow(Snapshot())
    val ready = MutableStateFlow(false)
    /** The engine's settings as it sent them. Saved back whole, so fields this app doesn't know survive. */
    val settings = MutableStateFlow(JsonObject(emptyMap()))
    val speeds = MutableStateFlow(Speeds())
    /** The same as they come, once a second, also when nothing changed. */
    val traffic = MutableSharedFlow<Speeds>(extraBufferCapacity = 4, onBufferOverflow = BufferOverflow.DROP_OLDEST)
    val downHistory = MutableStateFlow<List<Long>>(emptyList())
    /** The server whose speed is measured right now, and how fast it is so far. */
    val speedNow = MutableStateFlow<LiveSpeed?>(null)
    val activity = MutableStateFlow<List<Activity>>(emptyList())
    val logs = MutableStateFlow<List<LogLine>>(emptyList())
    val notices = MutableSharedFlow<Notice>(extraBufferCapacity = 16, onBufferOverflow = BufferOverflow.DROP_OLDEST)
    val moved = MutableSharedFlow<Pair<String, String>>(extraBufferCapacity = 16, onBufferOverflow = BufferOverflow.DROP_OLDEST)

    internal var bridge: Bridge = NativeBridge

    private val nextId = AtomicLong(1)
    private val waiting = ConcurrentHashMap<Long, CompletableDeferred<JsonElement>>()
    @Volatile private var started = false
    @Volatile private var helloId = 0L

    @Synchronized
    fun start(context: Context) {
        if (started) return
        val app = context.applicationContext
        // Rust and Go both ask for a temp folder, and Android has no shared one.
        Os.setenv("TMPDIR", app.cacheDir.path, true)
        Os.setenv("HOME", app.filesDir.path, true)
        Native.start(
            File(app.filesDir, "engine").path,
            app.applicationInfo.nativeLibraryDir,
            File(app.cacheDir, "shared").path,
            object : Native.Sink {
                override fun onLine(line: String) = receive(line)
            },
        )
        started = true
    }

    /** More addresses have a country now. See [Places]. */
    fun placed() = state.update { it.after(it) }

    /** Asks for the first state, after [start]. */
    suspend fun hello() {
        // receive() reads the state in the reply itself, in its turn, so it can't replace a newer one.
        request("hello") { put("version", 1) }
        ready.value = true
        loadSettings()
    }

    suspend fun loadSettings() {
        settings.value = request("get_settings").jsonObject
    }

    private val changing = Mutex()

    /**
     * Changes some settings. A refused change throws, and the old ones stay. One at a time, because all of them are
     * saved at once: [change] reads [settings] with the change before it already in.
     */
    suspend fun setSettings(change: JsonObjectBuilder.() -> Unit) = changing.withLock {
        val next = JsonObject(settings.value + buildJsonObject(change))
        val saved = request("set_settings") { put("settings", next) }
        if (saved is JsonObject && "routing" in saved) settings.value = saved else loadSettings()
    }

    /** The servers the app asked to test and when, by the kind of test, since the engine only says how many there are. */
    @Volatile var asked: Map<String, Map<String, Long>> = emptyMap()

    /** A test asked for while one of its [kind] runs joins it, and the first one takes a moment to show as running. */
    fun ask(ids: Collection<String>, kind: String = "real") {
        val now = System.currentTimeMillis()
        val before = asked[kind].orEmpty()
        val joins = state.value.testing.let { it != null && !it.background && it.kind == kind } || before.values.any { now - it < 1_000 }
        asked = asked + (kind to (if (joins) before else emptyMap()) + ids.associateWith { now })
    }

    /** Asks the engine for something. Before it's up this waits, since it would never hear the question. */
    suspend fun request(type: String, fields: JsonObjectBuilder.() -> Unit = {}): JsonElement {
        if (type != "hello" && !ready.value) {
            if (!combine(ready, App.broken) { up, broken -> up to broken }.first { (up, broken) -> up || broken != null }.first) throw EngineError("The engine behind the connection didn't start.")
        }
        val id = nextId.getAndIncrement()
        if (type == "hello") helloId = id
        val reply = CompletableDeferred<JsonElement>()
        waiting[id] = reply
        val message = buildJsonObject {
            put("id", id)
            put("req", buildJsonObject {
                put("type", type)
                fields()
            })
        }
        try {
            bridge.send(message.toString())
            return reply.await()
        } finally {
            waiting.remove(id)
        }
    }

    internal fun receive(line: String) {
        val message = runCatching { json.parseToJsonElement(line).jsonObject }.getOrNull() ?: return
        val id = message["id"]?.jsonPrimitive?.long
        if (id != null) {
            val reply = waiting.remove(id) ?: return
            val data = message["data"] ?: JsonPrimitive(null as String?)
            if (message["ok"]?.jsonPrimitive?.contentOrNull == "true") {
                if (id == helloId) {
                    try {
                        state.value = json.decodeFromJsonElement<Snapshot>(data).after(Snapshot())
                    } catch (e: IllegalArgumentException) {
                        reply.completeExceptionally(e)
                        return
                    }
                }
                reply.complete(data)
            } else {
                val why = (data as? JsonPrimitive)?.contentOrNull ?: (data as? JsonObject)?.get("message")?.jsonPrimitive?.contentOrNull
                reply.completeExceptionally(EngineError(why ?: data.toString()))
            }
            return
        }
        // One event the app can't read is skipped. The next state brings everything up to date.
        runCatching { event(message["event"]?.jsonObject ?: return) }
    }

    private fun event(e: JsonObject) {
        when (e["type"]?.jsonPrimitive?.content) {
            "state" -> {
                val next = json.decodeFromJsonElement<Snapshot>(e.getValue("snapshot")).after(state.value)
                state.value = next
                if (next.conn.phase != Phase.On) {
                    speeds.value = Speeds()
                    downHistory.value = emptyList()
                }
            }
            "test_result" -> {
                val country = e["country"]?.jsonPrimitive?.contentOrNull
                result(e) { s, r -> if (e["kind"]?.jsonPrimitive?.content == "real") s.copy(real = r, testedAt = System.currentTimeMillis(), country = country ?: s.country) else s }
            }
            "speed_now" -> speedNow.value = LiveSpeed(e.getValue("id").jsonPrimitive.content, e.getValue("bytes_per_sec").jsonPrimitive.long)
            "release_progress" -> Updates.arrived(e.getValue("done").jsonPrimitive.long, e["total"]?.jsonPrimitive?.longOrNull)
            "speed_result" -> {
                result(e) { s, r -> s.copy(speed = r, speedAt = System.currentTimeMillis()) }
                speedNow.value = null
            }
            "warp_scan" -> {
                val scan: WarpScan = json.decodeFromJsonElement(e.getValue("scan"))
                warpTimes.update { it.next(scan, System.currentTimeMillis()) }
                if (scan.stage == "done" && !scan.background) warpTimes.value?.let { Prefs.learnWarp(it) }
                state.update { it.copy(warpScan = scan) }
            }
            "server_moved" -> moved.tryEmit(e.getValue("from").jsonPrimitive.content to e.getValue("to").jsonPrimitive.content)
            "notice" -> notices.tryEmit(json.decodeFromJsonElement<Notice>(e))
            "log" -> {
                val entry: LogLine = json.decodeFromJsonElement(e.getValue("entry"))
                logs.update { (it + entry).takeLast(500) }
            }
            "activity" -> {
                // Only the entries that changed.
                val changed: List<Activity> = json.decodeFromJsonElement(e.getValue("entries") as JsonArray)
                activity.update { old -> mergeActivity(old, changed) }
            }
            "health" -> {
                val point: Health = json.decodeFromJsonElement(e.getValue("point"))
                state.update { it.copy(health = (it.health + point).takeLast(60)) }
            }
            "traffic" -> {
                val now = Speeds(e.getValue("up_per_sec").jsonPrimitive.long, e.getValue("down_per_sec").jsonPrimitive.long)
                speeds.value = now
                traffic.tryEmit(now)
                downHistory.update { (it + now.down).takeLast(60) }
                val totals: Totals = json.decodeFromJsonElement(e)
                state.update { it.copy(conn = it.conn.copy(traffic = totals)) }
            }
        }
    }

    private fun result(e: JsonObject, apply: (Server, Outcome) -> Server) {
        val id = e.getValue("id").jsonPrimitive.content
        val outcome: Outcome = json.decodeFromJsonElement(e.getValue("result"))
        val done = e["done"]?.jsonPrimitive?.int ?: 0
        val total = e["total"]?.jsonPrimitive?.int ?: 0
        state.update { s ->
            s.copy(
                servers = s.servers.map { if (it.id == id) apply(it, outcome) else it },
                testing = s.testing?.copy(done = done, total = total),
            )
        }
    }
}

/**
 * The state with every part that is still the same as in [old] taken from there. The engine sends all of it each time,
 * and a list with hundreds of servers is drawn again only where a server really changed.
 */
internal fun Snapshot.after(old: Snapshot): Snapshot {
    val before = old.servers.associateBy { it.id }
    // WARP comes out in the same place whichever way in it takes: the country picked for it, or usually the user's own.
    val warp = servers.filter { it.warp != null && it.country != null }.maxByOrNull { it.testedAt ?: 0 }?.country ?: warpCountry ?: homeCountry ?: Places.home
    val now = servers.map { new ->
        val near = if (new.warp != null) warp else new.near ?: Places.of(new.address)
        val s = if (near != new.near) new.copy(near = near) else new
        before[s.id]?.takeIf { it.same(s) } ?: s
    }
    val whole = now.size == old.servers.size && now.indices.all { now[it] === old.servers[it] }
    return copy(servers = if (whole) old.servers else now, subs = if (subs == old.subs) old.subs else subs, health = if (health == old.health) old.health else health)
}

private fun Server.same(other: Server): Boolean {
    fun near(a: Long?, b: Long?) = a == b || a != null && b != null && abs(a - b) < 3_000
    return near(testedAt, other.testedAt) && near(speedAt, other.speedAt) && copy(testedAt = other.testedAt, speedAt = other.speedAt) == other
}

internal fun mergeActivity(old: List<Activity>, changed: List<Activity>): List<Activity> {
    val key = { a: Activity -> Triple(a.host, a.port, a.outbound) }
    return (old.associateBy(key) + changed.associateBy(key)).values.sortedByDescending { it.last }.take(300)
}
