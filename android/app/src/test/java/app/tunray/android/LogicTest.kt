// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import app.tunray.android.ui.entryChoices
import app.tunray.android.engine.Conn
import app.tunray.android.engine.Health
import app.tunray.android.engine.Outcome
import app.tunray.android.engine.Phase
import app.tunray.android.engine.Preset
import app.tunray.android.engine.Rule
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Sub
import app.tunray.android.engine.json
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
        assertEquals(null to "Home 🇫🇮", flagged("Home 🇫🇮"))
        // A name that is only a flag stays whole, so the server keeps a name.
        assertEquals(null to "🇹🇷", flagged("🇹🇷"))
        assertEquals(null to "سرور تهران", flagged("سرور تهران"))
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

    @Test fun `an old result that was quicker is tested again`() {
        val list = listOf(server("1", ms = 94), server("2", ms = 68, age = FRESH_MS + 1))
        assertEquals(Choice.Test(listOf("1", "2")), choose(list, Pick(), NOW))
        assertEquals(Choice.Go("1"), choose(listOf(server("1", ms = 60), list[1]), Pick(), NOW))
    }
}
