// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import app.tunray.android.engine.Conn
import app.tunray.android.engine.Health
import app.tunray.android.engine.Outcome
import app.tunray.android.engine.Phase
import app.tunray.android.engine.Preset
import app.tunray.android.engine.Rule
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Sub
import app.tunray.android.engine.Testing
import app.tunray.android.engine.after
import app.tunray.android.engine.json
import app.tunray.android.ui.covers
import app.tunray.android.ui.entryChoices
import app.tunray.android.ui.ipOk
import app.tunray.android.ui.rangeOf
import app.tunray.android.ui.siteNameOk
import app.tunray.android.ui.withPreset
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private const val NOW = 1_800_000_000_000

private fun server(id: String, group: String = "a", ms: Int? = null, age: Long = 0, failed: Boolean = false, vpnOnly: Boolean = false) = Server(
    id, "Server $id", group, "VLESS", "TCP", "REALITY",
    real = if (failed) Outcome("failed", reason = "timeout") else ms?.let { Outcome("ok", it) },
    testedAt = if (failed || ms != null) NOW - age else null, vpnOnly = vpnOnly,
)

class LogicTest {
    @Test
    fun `a missed check is a reconnect and the next good one ends it`() {
        val on = Conn(Phase.On, liveId = "1")
        assertEquals(Status.On, statusOf(on, emptyList(), false))
        assertEquals(Status.Reconnecting, statusOf(on, listOf(Health(1, 50), Health(2)), false))
        assertEquals(Status.On, statusOf(on, listOf(Health(1), Health(2, 60)), false))
    }

    @Test
    fun `moving to another server is a reconnect, the first connection is not`() {
        assertEquals(Status.Connecting, statusOf(Conn(Phase.Connecting, targetId = "1"), emptyList(), false))
        assertEquals(Status.Reconnecting, statusOf(Conn(Phase.Connecting, liveId = "1", targetId = "2"), emptyList(), false))
    }

    @Test
    fun `held traffic is never shown as simply off`() {
        assertEquals(Status.Blocked, statusOf(Conn(), emptyList(), true))
        assertEquals(Status.Off, statusOf(Conn(), emptyList(), false))
    }

    @Test
    fun `a picked server is used even when others are faster`() {
        val list = listOf(server("1", ms = 900), server("2", ms = 90))
        assertEquals(Choice.Go("1"), choose(list, Pick("a", "1"), NOW))
    }

    @Test
    fun `a group uses its fastest fresh result and leaves other groups alone`() {
        val list = listOf(server("1", ms = 300), server("2", ms = 200), server("3", "b", 50))
        assertEquals(Choice.Go("2"), choose(list, Pick("a"), NOW))
        assertEquals(Choice.Go("3"), choose(list, Pick(), NOW))
    }

    @Test
    fun `old results mean a new test`() {
        val list = listOf(server("1", ms = 300, age = FRESH_MS + 1), server("2", failed = true))
        assertEquals(Choice.Test(listOf("1", "2")), choose(list, Pick("a"), NOW))
    }

    @Test
    fun `a removed pick falls back to what is there`() {
        assertEquals(Choice.Go("1"), choose(listOf(server("1")), Pick("gone", "x"), NOW))
        assertEquals(Choice.None, choose(emptyList(), Pick(), NOW))
        assertEquals(Choice.None, choose(listOf(server("1", vpnOnly = true)), Pick("a", "1"), NOW))
    }

    @Test
    fun `working servers come first and failed ones last`() {
        val list = listOf(server("f", failed = true), server("n"), server("s", ms = 900), server("q", ms = 90))
        assertEquals(listOf("q", "s", "n", "f"), list.byDelay().map { it.id })
    }

    @Test
    fun `a subscription without servers still has a group`() {
        val s = Snapshot(servers = listOf(server("1", "b")), subs = listOf(Sub("x", "empty"), Sub("y", "b")))
        assertEquals(listOf("b", "empty"), groupsOf(s).map { it.name })
        assertEquals("y", groupsOf(s)[0].sub?.id)
    }

    @Test
    fun `sizes keep three digits at most`() {
        assertEquals("0 B", bytes(0))
        assertEquals("999 B", bytes(999))
        assertEquals("1.0 KB", bytes(1000))
        assertEquals("1.0 MB", bytes(999_900))
        assertEquals("124 MB", bytes(123_600_000))
        assertEquals("100:00:01", clock(360_001_000))
    }

    @Test
    fun `links are told apart from other text`() {
        assertTrue(looksImportable("  vless://id@host:443#x\nvmess://abc"))
        assertTrue(looksImportable("https://example.com/sub"))
        assertTrue(looksImportable("""{"outbounds": []}"""))
        assertFalse(looksImportable("hello there"))
        assertFalse(looksImportable(""))
        assertEquals("https://example.com/sub", subscriptionUrl(" https://example.com/sub\n"))
        assertNull(subscriptionUrl("https://a.example/1\nhttps://a.example/2"))
        assertNull(subscriptionUrl("http://user@proxy.example:8080"))
    }

    @Test
    fun `a preset is added and removed as one thing`() {
        val p = Preset("iran", "", "", listOf("geosite:category-ir", "geoip:ir"), "direct")
        val own = Rule("1", "example.com", "block")
        val on = withPreset(listOf(own), p, true)
        assertEquals(3, on.size)
        assertEquals(on, withPreset(on, p, true))
        assertEquals(listOf(own), withPreset(on, p, false))
    }

    @Test
    fun `an unknown field from the engine is not an error`() {
        val s = json.decodeFromString<Snapshot>("""{"servers":[],"conn":{"phase":"on","live_id":"1","new":1},"later":{}}""")
        assertEquals(Phase.On, s.conn.phase)
    }

    @Test
    fun `one thing is not written as many`() {
        assertEquals("1\u00A0server", t("{n} servers", "n" to 1))
        assertEquals("21\u00A0servers", t("{n} servers", "n" to 21))
    }

    @Test
    fun `words that belong together stay on one line`() {
        assertEquals("Tests the group every 15\u00A0minutes while\u00A0connected", t("Tests the group every 15 minutes while connected"))
        assertEquals("No servers yet", t("No servers yet"))
        assertEquals("🇩🇪\u00A0Frankfurt 1", unbroken("🇩🇪 Frankfurt 1"))
    }

    @Test
    fun `iranian apps are found by package`() {
        assertTrue(iranianApps("ir.example.bank"))
        assertFalse(iranianApps("org.mozilla.firefox"))
    }

    @Test fun `a rule takes a site or a range and refuses a sentence`() {
        for (good in listOf("example.com", "*.example.org", "https://www.example.com/news?x=1", "10.0.0.0/8", "2001:db8::/32", "full:api.example.com", "пример.рф", "ir", "example.com/2024", "example.com/news/100")) assertTrue(good, looksLikeSite(good))
        for (bad in listOf("", "not a site", "a,b", "...", "ex@mple", "10.0.0.0/99", "2001:db8::/200")) assertFalse(bad, looksLikeSite(bad))
    }

    @Test fun flagsLeaveNames() {
        assertEquals("🇩🇪" to "Frankfurt 1", flagged("🇩🇪 Frankfurt 1"))
        assertEquals("🇳🇱" to "Amsterdam", flagged(" 🇳🇱Amsterdam"))
        assertEquals("🇫🇮" to "Home", flagged("Home 🇫🇮"))
        // A name that is only a flag gets its country's, so the server keeps a name.
        assertEquals("🇯🇵" to countryName("JP"), flagged("🇯🇵"))
        // The phone's own drawing of this flag has an emblem, so it never stays in a name.
        assertFalse("🇮🇷" in flagged("🇮🇷 Tehran 1").second)
        assertEquals("🇩🇪", flagged("🇮🇷 to 🇩🇪 tunnel").first)
        assertEquals(null to "سرور تهران", flagged("سرور تهران"))
    }

    @Test fun `a server without a flag still shows its country`() {
        for ((name, code) in listOf(
            "Germany 1 0" to "DE", "DE-Frankfurt 02" to "DE", "nl-ams-3" to "NL", "[US] fast" to "US", "UK London" to "GB", "آلمان ۱" to "DE", "Финляндия 2" to "FI", "日本 01" to "JP",
            "NO-1 Oslo" to "NO", "50 GB left" to null, "SS WS TV" to null, "Home" to null, "NO LIMIT" to null, "fast in" to null, "سرور تهران" to "IR",
        )) assertEquals(name, code, countryOf(name))
    }

    @Test fun `a new state keeps what did not change`() {
        val a = Server("a", "A", testedAt = 1_000_000)
        val b = Server("b", "B")
        val old = Snapshot(listOf(a, b))
        // The engine notes a result a moment before the app does.
        val same = Snapshot(listOf(a.copy(testedAt = 999_500), b.copy())).after(old)
        assertTrue(same.servers === old.servers)
        val other = Snapshot(listOf(a.copy(), b.copy(name = "C"))).after(old)
        assertTrue(other.servers[0] === a)
        assertEquals("C", other.servers[1].name)
    }

    @Test fun `likely servers are asked first`() {
        val servers = listOf(Server("dead", "d", real = Outcome("failed")), Server("new", "n"), Server("slow", "s", real = Outcome("ok", 400)), Server("quick", "q", real = Outcome("ok", 60)), Server("other", "o"))
        assertEquals(listOf("quick", "slow", "new", "dead"), likelyFirst(servers, listOf("dead", "new", "slow", "quick")))
        val udp = servers.map { if (it.id == "quick") it.copy(needsUdp = true) else it }
        assertEquals(listOf("slow", "new", "dead", "quick"), likelyFirst(udp, listOf("dead", "new", "slow", "quick"), noUdp = true))
        val many = (1..20).map { server("u$it").copy(needsUdp = true) } + server("tcp")
        assertTrue("a TCP server is in the first wave", "tcp" in firstWave(many, many.map { it.id }, 16))
        assertEquals(16, firstWave(many, many.map { it.id }, 16).size)
    }

    @Test fun `a rule covers the hosts the engine says it does`() {
        assertTrue(covers("domain:example.com", "www.example.com"))
        assertFalse(covers("domain:example.com", "notexample.com"))
        assertFalse(covers("full:example.com", "www.example.com"))
        assertTrue(covers("keyword:ads", "my-ads.net"))
        assertTrue(covers("10.0.0.0/8", "10.4.5.6"))
        assertFalse(covers("10.0.0.0/8", "11.4.5.6"))
    }

    @Test fun `what is typed by hand is checked`() {
        assertEquals(100 to 200, rangeOf("100-200"))
        assertEquals(5 to 5, rangeOf(" 5 "))
        assertNull(rangeOf("20-10"))
        assertTrue(siteNameOk("chatgpt.com") && siteNameOk("") && !siteNameOk("1.2.3.4") && !siteNameOk("local"))
        assertTrue(ipOk("162.159.198.40") && ipOk("2606:4700::1") && !ipOk("1.2.3.400") && !ipOk("example.com"))
    }

    @Test fun `held traffic stays blocked while TunRay tries again`() {
        assertEquals(Status.Blocked, statusOf(Conn(), emptyList(), held = true, choosing = true))
        assertEquals(Status.Blocked, statusOf(Conn(Phase.Connecting, targetId = "1"), emptyList(), held = true))
        assertEquals(Status.Connecting, statusOf(Conn(), emptyList(), held = false, choosing = true))
        assertEquals(Status.On, statusOf(Conn(Phase.On, "1"), emptyList(), held = true))
    }

    @Test fun `an entry server comes from outside the subscription`() {
        val s = { id: String, group: String -> Server(id, id, group) }
        val sub = Sub("a", "Alpha")
        val found = entryChoices(sub, listOf(sub, Sub("b", "Beta", entry = "w")), listOf(s("1", "Alpha"), s("2", "Beta"), s("3", "Other"), s("4", "Other").copy(vpnOnly = true), s("w", "WARP")))
        assertEquals(listOf("w", "3"), found.map { it.id })
    }

    @Test fun `a server of the user's own can have an entry`() {
        val s = { id: String, group: String -> Server(id, id, group) }
        val subs = listOf(Sub("a", "Alpha"), Sub("b", "Beta", entry = "w"))
        val list = listOf(s("1", "Alpha"), s("2", "Beta"), s("3", "Mine").copy(entry = app.tunray.android.engine.Entry("c")), s("4", "Mine").copy(vpnOnly = true), s("w", "WARP"), s("c", "Mine"), s("5", "Mine"))
        fun of(id: String) = entryChoices(list.first { it.id == id }, subs, list)?.map { it.id }
        assertEquals(listOf("w", "1", "c"), of("5"))
        assertEquals("one that has an entry keeps its choice", listOf("w", "1", "c", "5"), of("3"))
        assertNull("a subscription's server", of("1"))
        assertNull("it carries another server", of("c"))
        assertNull("it carries a subscription", of("w"))
        assertNull("OpenVPN", of("4"))
    }

    @Test fun `tries come quickly at first and never stop`() {
        val wait = Backoff()
        assertEquals(listOf(500L, 1_000L, 2_000L, 4_000L), List(4) { wait.next() })
        repeat(100) { wait.next() }
        assertEquals(120_000L, wait.next())
        wait.reset()
        assertEquals(500L, wait.next())
    }

    @Test fun `an error names the server without its flag`() {
        val said = explain(app.tunray.android.engine.Notice(kind = "connect_failed", server = "🇩🇪 Frankfurt"))
        assertEquals("Couldn't connect to Frankfurt", said.title.filter { it.code !in 0x2066..0x2069 })
    }

    @Test fun `the engine's filter fields are read`() {
        val conn = app.tunray.android.engine.json.decodeFromString<Conn>("""{"phase":"connecting","target_id":"1","stage":{"step":"past_filter"}}""")
        assertEquals("past_filter", conn.stage?.step)
        assertEquals("address", app.tunray.android.engine.json.decodeFromString<Conn>("""{"phase":"connecting","stage":{"step":"address","n":1,"of":2}}""").stage?.step)
        val n = app.tunray.android.engine.json.decodeFromString<app.tunray.android.engine.Notice>("""{"kind":"connect_failed","server":"a","diagnosis":"name_blocked","tried_ways":true}""")
        val said = explain(n)
        assertEquals(false to true, said.filtered to said.tried)
        assertEquals(true, explain(n.copy(triedWays = false)).filtered)
        assertEquals(false, explain(n.copy(diagnosis = "offline")).tried)
    }

    @Test fun `an old result that was quicker is tested again`() {
        val list = listOf(server("1", ms = 94), server("2", ms = 68, age = FRESH_MS + 1))
        assertEquals(Choice.Test(listOf("1", "2")), choose(list, Pick(), NOW))
        assertEquals(Choice.Go("1"), choose(listOf(server("1", ms = 60), list[1]), Pick(), NOW))
    }

    @Test
    fun `the switching rules leave servers out of the fastest`() {
        val list = listOf(server("1", ms = 40).copy(byHand = true), server("2", ms = 90), server("3", ms = 120))
        assertEquals(Choice.Go("2"), choose(list, Pick("a"), NOW))
        assertEquals("a server the user picked still connects", Choice.Go("1"), choose(list, Pick("a", "1"), NOW))
        assertEquals("with none left the user still gets a connection", Choice.Go("1"), choose(list.map { it.copy(byHand = true) }, Pick("a"), NOW))
    }

    @Test
    fun `a server without a country in its name shows the one a test found`() {
        assertEquals("NL", server("1").copy(country = "NL").land)
        assertEquals("what a test read beats the name", "NL", server("1").copy(name = "Frankfurt 1", country = "NL").land)
        assertEquals("DE", server("1").copy(name = "Frankfurt 1", near = "NL").land)
        assertEquals(null, server("1").land)
    }

    @Test fun `an address gives its country, before a name or a test does`() {
        assertEquals(1L * 256 * 256 * 256 + 2, literal("1.0.0.2"))
        assertEquals(listOf(null, null, null), listOf("example.com", "1.2.3", "1.2.3.256").map(::literal))
        // Two countries: 5 to 9 is DE, 300 to 301 is NL.
        val table = byteArrayOf(2) + "DENL".toByteArray() + byteArrayOf(5, 4, 0, (290 % 128 + 128).toByte(), 2, 1, 1)
        assertEquals(mapOf(5L to "DE", 9L to "DE", 300L to "NL"), countriesIn(table, listOf(4, 5, 9, 10, 299, 300, 302)))
        assertEquals("FI", server("1").copy(near = "FI").land)
        assertEquals("NL", server("1").copy(country = "NL", near = "FI").land)
    }

    @Test fun `the table in the app knows large networks`() {
        val table = java.io.File("src/main/assets/places.bin").readBytes()
        val at = listOf("8.8.8.8", "168.119.0.1", "10.0.0.1").associateWith { literal(it)!! }
        val found = countriesIn(table, at.values)
        assertEquals(listOf("US", "DE", null), at.values.map { found[it] })
    }

    @Test fun `a line of traffic flows without a jump`() {
        val drift = app.tunray.android.ui.Drift()
        drift.take(1, 60_000f)
        assertEquals(0f, drift.behind)
        drift.take(2, 1_000_000f)
        assertEquals("a burst doesn't change the height at once", 60_000f, drift.most)
        var last = drift.behind
        repeat(60) {
            drift.step(1 / 60f, 1_000_000f)
            assertTrue(last - drift.behind in 0f..0.03f)
            last = drift.behind
        }
        assertTrue(drift.behind < .2f && drift.most > 900_000f)
    }

    @Test fun `a speed keeps its unit when asked to`() {
        assertEquals("400 Kbps", speed(50_000))
        assertEquals("0.4 Mbps", speed(50_000, true))
        assertEquals("180 Kbps", roughly(22_700, false))
        assertEquals("3.4 Mbps", roughly(427_000, true))
        assertEquals("12 Mbps", roughly(1_540_000, true))
        assertEquals("10 Mbps", roughly(1_245_000, true))
    }

    @Test fun `a name filter counts what it keeps`() {
        val names = listOf("Germany 1", "NL 2", "France")
        assertEquals(listOf(3, 2, 1, null), listOf("", "germany|nl", "!germany|nl", "(").map { app.tunray.android.ui.keptBy(it, names) })
    }

    @Test fun `servers under test are known only when the count fits`() {
        val list = (1..5).map { Server("$it", "$it", if (it < 4) "A" else "B", testedAt = if (it == 1) 2_000L else 1L, real = Outcome("ok", 5)) }
        fun wait(done: Int, total: Int, asked: Map<String, Long> = emptyMap()) = underTest(Snapshot(list, testing = Testing("real", done, total)), 1_000, asked)
        assertEquals(setOf("2", "3"), wait(1, 3))
        assertEquals(4, wait(1, 5).size)
        assertEquals(emptySet<String>(), wait(1, 4))
        assertEquals("or when it is what the app asked for", setOf("2", "4", "5"), wait(1, 4, listOf("1", "2", "4", "5").associateWith { 1_500L }))
        assertEquals("a server tested twice in one run counts twice", setOf("4"), wait(2, 3, mapOf("1" to 1_500L, "4" to 1_500L)))
    }

    @Test fun `servers asked for one after another are all under test`() {
        val e = app.tunray.android.engine.Engine
        e.asked = emptyMap()
        e.state.value = Snapshot()
        e.ask(listOf("a"))
        e.ask(listOf("b"))
        assertEquals("before the first shows as running", setOf("a", "b"), e.asked["real"]?.keys)
        e.asked = mapOf("real" to mapOf("a" to 5L))
        e.ask(listOf("b"))
        assertEquals("an old test is over", setOf("b"), e.asked["real"]?.keys)
        e.asked = mapOf("real" to mapOf("a" to 5L))
        e.state.value = Snapshot(testing = Testing("real", 0, 1))
        e.ask(listOf("b"))
        assertEquals("one that runs is joined", setOf("a", "b"), e.asked["real"]?.keys)
        e.ask(listOf("c"), "speed")
        assertEquals(setOf("c"), e.asked["speed"]?.keys)
        assertEquals(setOf("a", "b"), e.asked["real"]?.keys)
        e.state.value = Snapshot()
        e.asked = emptyMap()
    }

    @Test fun `results rise to their place while a test runs`() {
        val list = listOf(server("dead").copy(real = Outcome("failed")), server("new"), server("slow").copy(real = Outcome("ok", 400)), server("wait").copy(real = Outcome("ok", 10)), server("quick").copy(real = Outcome("ok", 60)))
        assertEquals(listOf("quick", "slow", "wait", "new", "dead"), list.ranked(Order.Delay, setOf("wait"), null).map { it.id })
        assertEquals("the one in use stays on top", listOf("slow", "quick", "wait", "new", "dead"), list.ranked(Order.Delay, setOf("wait"), "slow").map { it.id })
        val sped = listOf(server("a").copy(speed = Outcome("ok", bytesPerSec = 5)), server("b"), server("c").copy(speed = Outcome("ok", bytesPerSec = 9)), server("d"))
        assertEquals(listOf("c", "a", "d", "b"), sped.ranked(Order.Speed, setOf("d"), null).map { it.id })
    }

    @Test
    fun `every WARP server has a country`() {
        val warp = kotlinx.serialization.json.JsonObject(emptyMap())
        val all = Snapshot(listOf(Server("a", "WARP", warp = warp), Server("b", "WARP 2", warp = warp), Server("c", "Mine")), homeCountry = "TR")
        assertEquals(listOf("TR", "TR", null), all.after(Snapshot()).servers.map { it.land })
        // A country a test read counts for the others too.
        val read = all.copy(servers = all.servers.map { if (it.id == "b") it.copy(country = "DE") else it })
        assertEquals(listOf("DE", "DE", null), read.after(all.after(Snapshot())).servers.map { it.land })
        // Before a test has read one, the country picked for WARP stands in.
        assertEquals(listOf("NL", "NL", null), all.copy(warpCountry = "NL").after(Snapshot()).servers.map { it.land })
    }

    @Test
    fun `WARP can come out where the user has a server`() {
        fun server(id: String, country: String?, real: Outcome? = null, name: String = id) = Server(id, name, country = country, real = real)
        val s = Snapshot(
            listOf(
                server("slow", "DE", Outcome("ok", 300)), server("fast", "DE", Outcome("ok", 90)), server("dead", "FR", Outcome("failed")), server("new", "FR"),
                server("home", "TR", Outcome("ok", 20)), server("named", null, name = "🇳🇱 Amsterdam"), server("guess", null).copy(near = "US"),
                server("warp", "SE").copy(warp = kotlinx.serialization.json.JsonObject(emptyMap())), server("open", "JP").copy(vpnOnly = true),
            ), homeCountry = "TR",
        )
        fun places(picked: String) = app.tunray.android.ui.warpCountries(s, picked).associate { it.first to it.second?.id }
        assertEquals(mapOf("DE" to "fast", "FR" to "new", "NL" to "named"), places("DE"))
        assertEquals("a picked one stays in the list without a server", mapOf("DE" to "fast", "FR" to "new", "NL" to "named", "CA" to null), places("CA"))
    }

    @Test
    fun `Quick switch has every country once, with its fastest server`() {
        fun at(id: String, land: String, ms: Int) = Server(id, id, country = land, real = Outcome("ok", ms))
        val many = (1..9).map { at("de$it", "DE", 50 + it) } + at("nl", "NL", 300) + at("fi", "FI", 400)
        val shown = quickOf(many, setOf("de1")).map { it.id }
        assertEquals(listOf("de2", "nl", "fi", "de3", "de4"), shown)
    }

    @Test
    fun `Quick switch isn't empty when no country is known or the others failed`() {
        val plain = listOf(Server("a", "Server 1", real = Outcome("ok", 60)), Server("b", "Server 2", real = Outcome("ok", 90)), Server("c", "Server 3"), Server("d", "Server 4", real = Outcome("failed")))
        assertEquals(listOf("b", "c", "d"), quickOf(plain, setOf("a")).map { it.id })
        val lands = ('A'..'J').map { Server("$it", "x", country = "D$it", real = Outcome("ok", 50)) } + plain
        assertEquals("enough countries leave no room for others", 8, quickOf(lands, emptySet()).size)
    }

    @Test fun `a WARP search times its steps and learns from them`() {
        fun scan(stage: String) = app.tunray.android.engine.WarpScan(stage, startedAt = 100)
        var times: WarpTimes? = null
        for ((stage, at) in listOf("keys" to 100L, "search" to 1_100L, "search" to 2_000L, "confirm" to 5_100L, "upload" to 9_100L, "done" to 12_100L, "done" to 20_000L)) times = times.next(scan(stage), at)
        assertEquals(listOf(1_000L, 4_000L, 4_000L, 3_000L), List(4) { times!!.took(it) })
        assertEquals(listOf(2_000L, 6_000L, 6_500L, 5_500L), WarpPace.learn(WarpPace.Guess, times!!))
        val back = WarpTimes(100, listOf(100, 1_100, 0, 0)).after(scan("keys"), 9_000)
        assertEquals("it went back for new keys", listOf(9_000L, 0L, 0L, 0L), back.began)
        assertEquals("a step nobody saw teaches nothing", WarpPace.Guess, WarpPace.learn(WarpPace.Guess, WarpTimes(1, listOf(0, 5, 6, 7), 9)))
    }

    @Test fun `the time left only goes down within a step`() {
        val left = (0L..30_000 step 500).map { WarpPace.left(WarpPace.Guess, 1, it) }
        assertEquals(left.sortedDescending(), left)
        assertEquals(30, WarpPace.round(WarpPace.Guess.sum()))
        assertEquals(null, WarpPace.round(1_000))
        assertTrue((0L..60_000 step 500).all { WarpPace.part(8_000, it) < 1f })
    }

    @Test fun `servers sort by the numbers in their names`() {
        fun by(order: Order, vararg names: String) = names.mapIndexed { i, n -> Server("$i", n) }.ordered(order).map { it.name }
        assertEquals(listOf("DE 1", "DE 9", "DE 10", "DE 100"), by(Order.Name, "DE 100", "DE 9", "DE 10", "DE 1"))
        assertEquals("the newest leads whatever country it's in", listOf("NL 120", "🇩🇪 DE 101", "FI-99", "DE 007", "Backup"), by(Order.Newest, "FI-99", "Backup", "DE 007", "NL 120", "🇩🇪 DE 101"))
        assertEquals("an amount isn't a counter", listOf("DE 12 | 5 GB", "DE 11 | 900GB", "DE 3 1.5MB"), by(Order.Newest, "DE 3 1.5MB", "DE 11 | 900GB", "DE 12 | 5 GB"))
        assertEquals(listOf("سرور ۱۲", "سرور ۹"), by(Order.Newest, "سرور ۹", "سرور ۱۲"))
        assertEquals("a long number is no trouble", "1".repeat(30), counterOf("x" + "1".repeat(30)))
    }

    @Test fun `results from another network don't choose the server`() {
        val list = listOf(server("1", ms = 60, age = 5_000), server("2", ms = 90, age = 1_000))
        assertEquals(Choice.Go("2"), choose(list, Pick("a"), NOW, NOW - 2_000))
        assertEquals(Choice.Test(listOf("1", "2")), choose(list, Pick("a"), NOW, NOW - 500))
        assertEquals("a server the user picked still connects", Choice.Go("1"), choose(list, Pick("a", "1"), NOW, NOW))
    }
}
