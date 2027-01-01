// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.engine

import androidx.compose.runtime.Immutable
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.Transient
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject

/** What the engine sends, from core/crates/vpn-ipc. Fields the app doesn't use are left out. */
val json = Json {
    ignoreUnknownKeys = true
    coerceInputValues = true
    encodeDefaults = true
}

@Immutable
@Serializable
data class Outcome(
    val result: String,
    val ms: Int? = null,
    val reason: String? = null,
    @SerialName("bytes_per_sec") val bytesPerSec: Long? = null,
) {
    val ok get() = result == "ok" || result == "reachable"
    val failed get() = result == "failed" || result == "unsupported"
}

@Immutable
@Serializable
data class Server(
    val id: String,
    val name: String,
    val group: String = "",
    val protocol: String = "",
    val transport: String = "",
    val security: String = "",
    val real: Outcome? = null,
    @SerialName("tested_at") val testedAt: Long? = null,
    @SerialName("vpn_only") val vpnOnly: Boolean = false,
    val speed: Outcome? = null,
    val warp: JsonObject? = null,
    val port: Int = 0,
    @SerialName("speed_at") val speedAt: Long? = null,
    @SerialName("can_pin") val canPin: Boolean = false,
    val pinned: Boolean = false,
    /** Reached through a CDN by its domain, so it can move to a clean Cloudflare address. */
    val cdn: Boolean = false,
    val country: String? = null,
    val address: String? = null,
    /** "split", "ff" or "decoy": how it gets past the filter on this network, found when it failed as it was. */
    val split: String? = null,
    @Transient val near: String? = null,
    /** The switching rules leave it out, so only the user connects to it. */
    @SerialName("by_hand") val byHand: Boolean = false,
    /** It can't be reached without UDP. */
    @SerialName("needs_udp") val needsUdp: Boolean = false,
    val entry: Entry? = null,
    /** It runs through its entry server on this network. */
    @SerialName("through_entry") val throughEntry: Boolean = false,
)

/** The server its connections go through first: only when it doesn't connect directly, or [always]. [gone] when an [always] one was removed. */
@Immutable
@Serializable
data class Entry(val id: String = "", val always: Boolean = false, val gone: Boolean = false)

/** How fast the server under a speed test is so far. */
@Immutable
data class LiveSpeed(val id: String, val bytesPerSec: Long)

@Immutable
@Serializable
data class Totals(@SerialName("up_total") val up: Long = 0, @SerialName("down_total") val down: Long = 0)

@Immutable
@Serializable
data class Exit(val ip: String, val country: String? = null)

@Serializable
enum class Phase {
    @SerialName("off") Off,
    @SerialName("connecting") Connecting,
    @SerialName("on") On,
}

@Immutable
@Serializable
data class Conn(
    val phase: Phase = Phase.Off,
    @SerialName("live_id") val liveId: String? = null,
    @SerialName("target_id") val targetId: String? = null,
    @SerialName("verified_ms") val verifiedMs: Int? = null,
    val since: Long? = null,
    val traffic: Totals? = null,
    val exit: Exit? = null,
    /** The local ports as "127.0.0.1:port", and "user:password" for them. */
    val socks: String? = null,
    val http: String? = null,
    val auth: String? = null,
    val stage: Stage? = null,
)

/** What a connect is busy with, such as "past_filter" while it tries ways past a filter. */
@Immutable
@Serializable
data class Stage(val step: String = "")

@Immutable
@Serializable
data class Testing(val kind: String, val done: Int = 0, val total: Int = 0, val background: Boolean = false, @SerialName("started_at") val startedAt: Long = 0)

@Immutable
@Serializable
data class Core(val version: String = "", val verified: Boolean = true, val error: String? = null)

@Immutable
@Serializable
data class Health(val at: Long, val ms: Int? = null)

@Immutable
@Serializable
data class SubInfo(
    val upload: Long? = null,
    val download: Long? = null,
    val total: Long? = null,
    val expire: Long? = null,
    @SerialName("support_url") val supportUrl: String? = null,
    @SerialName("web_page_url") val webPageUrl: String? = null,
)

@Immutable
@Serializable
data class Sub(
    val id: String,
    val name: String,
    val url: String = "",
    @SerialName("updated_at") val updatedAt: Long? = null,
    val error: String? = null,
    val auto: Boolean = true,
    val count: Int = 0,
    val updating: Boolean = false,
    val info: SubInfo? = null,
    @SerialName("user_agent") val userAgent: String? = null,
    val filter: String? = null,
    val entry: String? = null,
    @SerialName("device_id") val deviceId: Boolean = false,
)

@Immutable
@Serializable
data class WarpScan(
    val stage: String,
    val error: String? = null,
    val background: Boolean = false,
    /** The server that didn't connect, when the search looks for another way in for it. */
    val repair: String? = null,
    val found: List<WarpFound> = emptyList(),
    val lanes: List<WarpLane> = emptyList(),
    @SerialName("started_at") val startedAt: Long = 0,
) {
    val running get() = stage in setOf("keys", "search", "confirm", "upload")
    val tried get() = lanes.sumOf { it.tries.size }
    val best get() = lanes.filter { it.bestMs != null }.minByOrNull { it.bestMs ?: 0 }
}

/** One kind of WARP connection the scan tries: every address so far, and whether it answered. */
@Immutable
@Serializable
data class WarpLane(val lane: String, val tries: List<Boolean> = emptyList(), @SerialName("best_ms") val bestMs: Int? = null)

@Immutable
@Serializable
data class WarpFound(val id: String, val lane: String, val ms: Int = 0, val upload: Long? = null)

@Immutable
@Serializable
data class Snapshot(
    val servers: List<Server> = emptyList(),
    val conn: Conn = Conn(),
    val testing: Testing? = null,
    val core: Core = Core(),
    val health: List<Health> = emptyList(),
    val subs: List<Sub> = emptyList(),
    @SerialName("warp_scan") val warpScan: WarpScan? = null,
    @SerialName("home_country") val homeCountry: String? = null,
    /** The country WARP comes out in when it isn't the user's own. */
    @SerialName("warp_country") val warpCountry: String? = null,
    /** UDP doesn't get through on this network for now. */
    @SerialName("no_udp") val noUdp: Boolean = false,
)

@Immutable
@Serializable
data class ServiceCheck(val service: String, val reach: String, val ms: Int? = null)

@Immutable
@Serializable
data class CleanIp(val ip: String, val ms: Int)

@Immutable
@Serializable
data class Rule(
    val id: String = "",
    val match: String,
    val action: String,
    val enabled: Boolean = true,
    val preset: String? = null,
)

@Immutable
@Serializable
data class Preset(val id: String, val name: String, val description: String, val matchers: List<String>, val action: String)

@Immutable
@Serializable
data class Routing(val mode: String = "rules", val rules: List<Rule> = emptyList())

@Immutable
@Serializable
data class Activity(val host: String, val port: Int = 0, val outbound: String = "proxy", val count: Long = 0, val last: Long = 0)

@Immutable
@Serializable
data class LogLine(val at: Long, val level: String, val source: String, val line: String) {
    @Transient val no = count.incrementAndGet()

    companion object {
        val count = java.util.concurrent.atomic.AtomicLong()
    }
}

@Immutable
@Serializable
data class ImportSummary(
    val added: Int = 0,
    val duplicates: Int = 0,
    val skipped: List<String> = emptyList(),
    val ids: List<String> = emptyList(),
    val group: String? = null,
    val subscriptions: Int = 0,
    val waiting: String? = null,
)

@Immutable
@Serializable
data class SubUpdate(val name: String, val added: Int = 0, val removed: Int = 0, val total: Int = 0, val filtered: Int = 0, val error: String? = null)

@Immutable
@Serializable
data class Notice(
    val level: String = "info",
    val title: String = "",
    val detail: String? = null,
    val kind: String? = null,
    val server: String? = null,
    val kept: String? = null,
    val diagnosis: String? = null,
    val amount: Long? = null,
    val cause: String? = null,
    /** The ways past a filter were tried for this connect, and none worked. */
    @SerialName("tried_ways") val triedWays: Boolean = false,
)

data class Speeds(val up: Long = 0, val down: Long = 0)
