// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import androidx.compose.runtime.Immutable
import app.tunray.android.engine.Conn
import app.tunray.android.engine.Health
import app.tunray.android.engine.Phase
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Sub
import java.util.Locale
import kotlin.math.abs

/** An address range must not be wider than its address. Anything else after a slash is a page of a site. */
private fun rangeFits(text: String): Boolean {
    val address = text.substringBefore('/')
    val bits = text.substringAfter('/', "").toIntOrNull() ?: return true
    return when {
        Regex("""^[\d.]+$""").matches(address) -> bits <= 32
        Regex("""^[\da-f:]+$""", RegexOption.IGNORE_CASE).matches(address) && ':' in address -> bits <= 128
        else -> true
    }
}

fun looksLikeSite(text: String) = rangeFits(text.trim()) && Regex("""^(https?://|domain:|full:|keyword:)?[\p{L}\p{N}.*_:/?=&%\[\]-]*[\p{L}\p{N}][\p{L}\p{N}.*_:/?=&%\[\]-]*$""", RegexOption.IGNORE_CASE).matches(text.trim())

const val FRESH_MS = 10 * 60_000L

enum class Status {
    Off, Connecting, On, Reconnecting, Blocked,
    /** Nothing on the internet answers. The VPN is closed and TunRay looks for a way out from time to time. */
    Waiting;

    /** Nothing is being connected right now. */
    val idle get() = this == Off || this == Blocked || this == Waiting
}

/**
 * The engine keeps its phase on "on" while it looks for a server that answers, and reports each missed check as a
 * health point without a time.
 */
fun statusOf(conn: Conn, health: List<Health>, held: Boolean, choosing: Boolean = false, waiting: Boolean = false): Status = if (waiting) Status.Waiting else when (conn.phase) {
    // Held traffic stays "blocked" while TunRay tries again by itself, until a server really answers.
    Phase.Off -> if (held) Status.Blocked else if (choosing) Status.Connecting else Status.Off
    Phase.Connecting -> if (conn.liveId != null) Status.Reconnecting else if (held) Status.Blocked else Status.Connecting
    Phase.On -> if (health.isNotEmpty() && health.last().ms == null) Status.Reconnecting else Status.On
}

/** How long to wait before each new try: quickly at first, then less and less often. */
class Backoff(private val first: Long = 500, private val most: Long = 120_000) {
    var tries = 0
        private set

    fun next(): Long = (first shl tries.coerceAtMost(20)).coerceAtMost(most).also { tries++ }

    fun reset() {
        tries = 0
    }
}

/** How long TunRay looks for a way back before it stops: [limit] ms by [now], without the time the phone had no network. */
class Patience(private val limit: Long, private val now: () -> Long) {
    private var from: Long? = null

    val left get() = from?.let { (limit - (now() - it)).coerceAtLeast(0) } ?: limit

    fun begin() {
        if (from == null) from = now()
    }

    fun skip(ms: Long) {
        from = from?.plus(ms)
    }

    fun reset() {
        from = null
    }
}

/** What is left of a plan: bytes, the part of it from 0 to 1, and whole days. Null where the provider doesn't say. */
data class Plan(val left: Long?, val part: Float?, val days: Long?)

fun planOf(sub: Sub?, now: Long): Plan? {
    val info = sub?.info ?: return null
    val total = info.total?.takeIf { it > 0 }
    val left = total?.let { (it - (info.upload ?: 0) - (info.download ?: 0)).coerceAtLeast(0) }
    val days = info.expire?.takeIf { it > 0 }?.let { Math.floorDiv(it * 1000 - now, 86_400_000L) }
    return if (left == null && days == null) null else Plan(left, left?.let { it.toFloat() / total }, days)
}

fun List<Server>.inGroup(group: String) = if (group.isEmpty()) this else filter { it.group == group }

enum class Order { Delay, Speed, Newest, Name, Given }

enum class Show { All, Working, Untested, Failed }

fun Server.shows(show: Show) = when (show) {
    Show.All -> true
    Show.Working -> real?.ok == true
    Show.Untested -> real == null
    Show.Failed -> real?.result == "failed"
}

fun List<Server>.ordered(by: Order) = when (by) {
    Order.Delay -> byDelay()
    Order.Speed -> sortedWith(compareBy({ if (it.speed?.bytesPerSec != null) 0 else 1 }, { -(it.speed?.bytesPerSec ?: 0) })).let { list -> list.filter { it.speed?.bytesPerSec != null } + list.filter { it.speed?.bytesPerSec == null }.byDelay() }
    Order.Newest -> map { Triple(it, counterOf(it.name), nameKey(it.name)) }.sortedWith(compareBy<Triple<Server, String?, String>> { it.second == null }.thenByDescending { it.second?.length ?: 0 }.thenByDescending { it.second.orEmpty() }.thenBy { it.third }).map { it.first }
    Order.Name -> map { it to nameKey(it.name) }.sortedBy { it.second }.map { it.first }
    Order.Given -> this
}

private val Digits = Regex("\\p{Nd}+")
private val Amount = Regex("\\p{Nd}+(?:[.,٫]\\p{Nd}+)?\\s*(?:[kmgt]i?b(?:ps|it)?|ms|%|x)(?![\\p{L}\\p{Nd}])", RegexOption.IGNORE_CASE)

private fun plain(digits: String) = digits.map { '0' + Character.digit(it, 10) }.joinToString("").trimStart('0').ifEmpty { "0" }

/** The number a provider counts its servers with: the last one in the name that isn't an amount such as 5 GB. */
fun counterOf(name: String): String? = Digits.findAll(Amount.replace(name, " ")).lastOrNull()?.let { plain(it.value) }

/** Sorts names as people do, with server 9 before server 10: each number is led by how long it is. */
fun nameKey(name: String) = Digits.replace(name.lowercase()) { plain(it.value).let { n -> "0" + n.length.toString().padStart(3, '0') + n } }

fun List<Server>.byDelay() = sortedWith(compareBy({ if (it.real?.ok == true) 0 else if (it.real == null) 1 else 2 }, { it.real?.ms ?: Int.MAX_VALUE }))

/** The country sites see it in, once a test has read it. Until then the one in its name, or else the one it stands in. */
val Server.land: String? get() = country ?: countryOf(name) ?: near

/** Servers TunRay may pick by itself. When the switching rules leave none, all of them, since the user asked to connect. */
fun List<Server>.open() = filter { !it.byHand }.ifEmpty { this }

/** What Quick switch offers: the fastest server of each country, since it shows flags alone. When those don't fill the row, the next fastest of the others do, with the ones that failed last. */
fun quickOf(servers: List<Server>, without: Set<String>): List<Server> {
    val open = servers.usable().filter { it.id !in without }.byDelay()
    val lands = open.filter { it.land != null && it.real?.failed != true }.distinctBy { it.land }.take(8)
    return lands + (open - lands.toSet()).take((QUICK_ROW - lands.size).coerceAtLeast(0))
}

/** As many as a phone shows beside Fastest. */
private const val QUICK_ROW = 5

/** Servers this phone can use. OpenVPN needs the Windows service. */
fun List<Server>.usable() = filter { !it.vpnOnly }

sealed interface Choice {
    data class Go(val id: String) : Choice
    data class Test(val ids: List<String>) : Choice
    data object None : Choice
}

/** [since] is when the phone moved to the network it's on. Results from before say nothing about this one. */
fun choose(servers: List<Server>, pick: Pick, now: Long, since: Long = 0): Choice {
    val usable = servers.usable()
    pick.server?.let { id -> if (usable.any { it.id == id }) return Choice.Go(id) }
    val group = usable.inGroup(pick.group).ifEmpty { usable }.open()
    if (group.isEmpty()) return Choice.None
    if (group.size == 1) return Choice.Go(group[0].id)
    val best = group.filter { it.real?.ok == true && (it.testedAt ?: 0) >= since }.sortedByDescending { it.testedAt ?: 0 }.minByOrNull { it.real?.ms ?: Int.MAX_VALUE }
    return if (best != null && now - (best.testedAt ?: 0) < FRESH_MS) Choice.Go(best.id) else Choice.Test(group.map { it.id })
}

fun fastest(servers: List<Server>, ids: Collection<String>): Server? =
    servers.filter { it.id in ids && it.real?.ok == true }.minByOrNull { it.real?.ms ?: Int.MAX_VALUE }

/** What a test asked for at [since] has found among [ids] so far: the fastest that answered and [fits], and whether all of them are through. */
fun foundSo(servers: List<Server>, ids: Set<String>, since: Long, fits: (Server) -> Boolean = { true }): Pair<Server?, Boolean> {
    val through = servers.filter { it.id in ids && (it.testedAt ?: 0) >= since }
    return fastest(through.filter(fits), ids) to (through.size >= ids.size)
}

/** The order to try servers in: the quickest known ones, then those never tested, then those that failed. With [noUdp] the ones that need UDP come after all of them. */
fun likelyFirst(servers: List<Server>, ids: Collection<String>, noUdp: Boolean = false): List<String> {
    val wanted = ids.toSet()
    return servers.filter { it.id in wanted }.sortedWith(compareBy({ noUdp && it.needsUdp }, { s -> s.real?.let { if (it.ok) it.ms ?: 0 else Int.MAX_VALUE } ?: (Int.MAX_VALUE - 1) })).map { it.id }
}

/** The first [n] of [order] to try. When all of them need UDP, the last few places go to servers that don't, in case UDP is what's blocked. */
fun firstWave(servers: List<Server>, order: List<String>, n: Int): List<String> {
    val head = order.take(n)
    if (order.size <= n) return head
    val udp = servers.filter { it.needsUdp }.map { it.id }.toSet()
    if (head.any { it !in udp }) return head
    val other = order.drop(n).filter { it !in udp }.take(n / 4)
    return head.dropLast(other.size) + other
}

@Immutable
data class Group(val name: String, val servers: List<Server>, val sub: Sub?)

fun groupsOf(s: Snapshot): List<Group> {
    val by = s.servers.groupBy { it.group }
    val filled = by.map { (name, list) -> Group(name, list, s.subs.firstOrNull { it.name == name }) }
    return filled + s.subs.filter { it.name !in by }.map { Group(it.name, emptyList(), it) }
}

fun Server.matches(query: String): Boolean {
    val q = query.trim()
    return q.isEmpty() || listOf(name, group, protocol, transport, security).any { it.contains(q, ignoreCase = true) }
}

/** "VLESS · REALITY · TCP", without the parts that say nothing. */
fun Server.kind(parts: Int = 3) = listOf(protocol, security, transport).filter { it.isNotBlank() && !it.equals("none", true) }.distinctBy { it.uppercase() }.take(parts).joinToString(" · ")

/** How a server gets past the filter on this network, in a word. */
fun Server.way() = when (split) {
    null -> null
    "decoy" -> t("decoy")
    "ff" -> "F&F"
    else -> t("split")
}

/** Bytes with three digits at most. Latin digits in every language, as elsewhere in the app. */
fun bytes(n: Long): String {
    val units = arrayOf("B", "KB", "MB", "GB", "TB")
    var v = n.toDouble()
    var i = 0
    while (v >= 999.5 && i < units.lastIndex) {
        v /= 1000
        i++
    }
    return if (i == 0 || v >= 99.95) "%.0f %s".format(Locale.ROOT, v, unit(units[i])) else "%.1f %s".format(Locale.ROOT, v, unit(units[i]))
}

/** Earlier times are missing data, not real dates (the start of 2020). */
const val SANE_TIME = 1_577_836_800_000L

/** Live throughput in the same unit as speed tests. With [mega] a small one is in megabits too, so the unit doesn't flip to and fro. */
fun speed(n: Long, mega: Boolean = false): String {
    val bits = n * 8
    return if (!mega && bits < 1_000_000) "${bits / 1000} ${unit("Kbps")}" else "${mbps(n)} ${unit("Mbps")}"
}

/** How long a live speed stands still, so it can be read. */
const val READ_MS = 2_000L

/** The speed to show in place of [shown], which has been there for [held] ms. A change too small to matter isn't shown. */
fun steadied(shown: Long, value: Long, held: Long): Long = when {
    value == 0L || shown == 0L -> value
    held < READ_MS || abs(value - shown) * 8 < shown -> shown
    else -> value
}

/** A live speed in as few digits as it takes: "12 Mbps", "3.4 Mbps", "180 Kbps". */
fun roughly(n: Long, mega: Boolean): String {
    val bits = n * 8
    return when {
        mega && bits >= 9_950_000 -> "${(bits + 500_000) / 1_000_000} ${unit("Mbps")}"
        mega -> speed(n, true)
        bits >= 100_000 -> "${(bits + 5_000) / 10_000 * 10} ${unit("Kbps")}"
        else -> speed(n)
    }
}

/** Megabits a second, the unit speed tests use. */
fun mbps(bytesPerSec: Long): String {
    val m = bytesPerSec * 8 / 1_000_000.0
    return if (m >= 100) "%.0f".format(Locale.ROOT, m) else "%.1f".format(Locale.ROOT, m)
}

fun clock(ms: Long): String {
    val s = (ms / 1000).coerceAtLeast(0)
    return "%02d:%02d:%02d".format(Locale.ROOT, s / 3600, s / 60 % 60, s % 60)
}

fun ago(at: Long, now: Long): String {
    val m = (now - at) / 60_000
    return when {
        m < 1 -> t("just now")
        m < 60 -> t("{n} min ago", "n" to m)
        m < 48 * 60 -> t("{n} h ago", "n" to m / 60)
        else -> t("{n} days ago", "n" to m / (60 * 24))
    }
}

/** A share link, a subscription address or a config, as far as the app can tell before the engine reads it. */
fun looksImportable(text: String): Boolean {
    val s = text.trim()
    if (s.isEmpty()) return false
    val first = s.lineSequence().first().trim()
    return Regex("""^(vless|vmess|trojan|ss|socks|http|https|hysteria2|hy2|wireguard)://\S+""", RegexOption.IGNORE_CASE).containsMatchIn(first) ||
        (s.startsWith("{") && s.contains("outbounds")) || s.contains("proxies:") ||
        (s.length > 60 && Regex("""^[A-Za-z0-9+/=_\-\s]+$""").matches(s))
}

fun subscriptionUrl(text: String) = text.trim().takeIf { Regex("""^https?://\S+$""", RegexOption.IGNORE_CASE).matches(it) && !it.contains('@') }

private val iranian = setOf("com.farsitel.bazaar", "cab.snapp.passenger", "taxi.tapsi.passenger", "com.sheypoor.mobile")

fun iranianApps(id: String) = id.startsWith("ir.") || id in iranian

/** A test of several servers: the ones that answered, the fastest first, and the ones that didn't. */
data class Race(val done: Int, val total: Int, val answered: List<Server> = emptyList(), val failed: Set<String> = emptySet(), val speed: Boolean = false) {
    val over get() = done >= total
    val best get() = answered.firstOrNull()
}

private fun asked(s: Snapshot, kind: String) = s.testing?.takeIf { !it.background && it.kind == kind && it.total > 1 }

fun raceOf(s: Snapshot, since: Long): Race? = asked(s, "real")?.let { test ->
    val fresh = s.servers.filter { (it.testedAt ?: 0) >= since }
    Race(test.done, test.total, fresh.filter { it.real?.ok == true }.byDelay(), fresh.filter { it.real?.failed == true }.map { it.id }.toSet())
}

fun speedRaceOf(s: Snapshot, since: Long): Race? = asked(s, "speed")?.let { test ->
    Race(test.done, test.total, s.servers.filter { (it.speedAt ?: 0) >= since && it.speed?.bytesPerSec != null }.sortedByDescending { it.speed?.bytesPerSec }, speed = true)
}

/** The servers of the test that runs which have no result yet. */
fun underTest(s: Snapshot, since: Long, asked: Map<String, Long>): Set<String> {
    val test = s.testing?.takeIf { !it.background } ?: return emptySet()
    fun at(it: Server) = (if (test.kind == "speed") it.speedAt else it.testedAt) ?: 0
    val left = s.servers.filter { server -> asked[server.id]?.let { at(server) < it } == true }
    return left.ifEmpty { waitingIn(s, test.total, s.servers.filter { at(it) >= since }) }.mapTo(HashSet()) { it.id }
}

/** The order of the list while a test runs: results rise to their place, then the servers still [waiting], then the rest. The one in use stays on top. */
fun List<Server>.ranked(by: Order, waiting: Set<String>, live: String?): List<Server> {
    if (by == Order.Newest || by == Order.Name || by == Order.Given) return ordered(by)
    val list = ordered(by)
    fun done(s: Server) = if (by == Order.Speed) s.speed?.bytesPerSec != null else s.real?.ok == true
    val (wait, rest) = list.partition { it.id in waiting }
    val (first, last) = rest.partition(::done)
    val out = first + wait + last
    val top = if (by == Order.Delay) out.firstOrNull { it.id == live } else null
    return if (top == null) out else listOf(top) + (out - top)
}

/** The engine only counts a test, so the servers of one the app didn't ask for are known when the count fits the whole list or one group. */
private fun waitingIn(s: Snapshot, total: Int, fresh: List<Server>): List<Server> {
    val all = if (s.servers.size == total) s.servers else s.servers.groupBy { it.group }.values.singleOrNull { it.size == total } ?: return emptyList()
    val seen = fresh.mapTo(HashSet()) { it.id }
    return all.filter { it.id !in seen }.takeIf { it.size + fresh.size == total }.orEmpty()
}
