// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.Looper
import android.os.ParcelFileDescriptor
import androidx.test.core.app.ApplicationProvider
import app.tunray.android.engine.Bridge
import app.tunray.android.engine.Conn
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Health
import app.tunray.android.engine.Outcome
import app.tunray.android.engine.Phase
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Testing
import app.tunray.android.engine.json
import app.tunray.android.vpn.Link
import app.tunray.android.vpn.NetworkWatch
import app.tunray.android.vpn.TunRayVpnService
import app.tunray.android.vpn.Tunnel
import java.time.Duration
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ServiceController
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowNetworkCapabilities

/** The service with an interface that always opens. */
class TestVpnService : TunRayVpnService() {
    override fun establish(): ParcelFileDescriptor? = ParcelFileDescriptor.createPipe()[0]
}

/** Answers like the engine, with the parts of it a test turns on. */
private class FakeEngine : Bridge {
    val asked = mutableListOf<String>()
    var works = true
    /** The servers a test finds working. Without any, a test doesn't end. */
    var answers = setOf<String>()
    val tested = mutableListOf<Set<String>>()
    /** Keeps the answers to these back until [release]. */
    val slow = mutableSetOf<String>()
    var tun: Int? = null
    /** Whether anything on the internet answers. An engine that can't tell says nothing. */
    var internet: Boolean? = null
    private val kept = mutableListOf<Long>()

    override fun send(line: String) {
        val message = json.parseToJsonElement(line).jsonObject
        val req = message.getValue("req").jsonObject
        val type = req.getValue("type").jsonPrimitive.content
        asked += type
        when (type) {
            "connect" -> connect(req)
            "disconnect" -> phase(Conn())
            "test" -> test(req.getValue("ids").jsonArray.map { it.jsonPrimitive.content }.toSet())
            "cancel_test" -> Engine.state.value = Engine.state.value.copy(testing = null)
        }
        val id = message.getValue("id").jsonPrimitive.content.toLong()
        if (type in slow) kept += id else if (type == "check_internet" && internet != null) Engine.receive("""{"id":$id,"ok":true,"data":{"answers":$internet}}""") else reply(id)
    }

    private fun test(ids: Set<String>) {
        tested += ids
        val s = Engine.state.value
        val now = System.currentTimeMillis()
        Engine.state.value = s.copy(testing = Testing("real", 0, 2), servers = s.servers.map { if (it.id in ids && it.id in answers) it.copy(real = Outcome("ok", ms = 80), testedAt = now) else it })
    }

    private fun connect(req: JsonObject) {
        val id = req.getValue("id").jsonPrimitive.content
        phase(if (works) Conn(Phase.On, liveId = id) else Conn())
    }

    private fun phase(conn: Conn) {
        Engine.state.value = Engine.state.value.copy(conn = conn)
    }

    private fun reply(id: Long) = Engine.receive("""{"id":$id,"ok":true,"data":null}""")

    fun release() {
        slow.clear()
        kept.toList().forEach(::reply)
        kept.clear()
    }

    override fun setTun(fd: Int, mtu: Int, ipv6: Boolean) {
        tun = mtu.takeIf { it > 0 }
    }

    override fun reopen() = Unit
    override fun setNetwork(json: String) = Unit
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class ServiceTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val engine = FakeEngine()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private lateinit var service: ServiceController<TestVpnService>
    private var starts = 0

    @Before
    fun setUp() {
        Prefs.load(context)
        I18n.use(context, Lang.En)
        Prefs.setHoldTraffic(false)
        Prefs.set(Pick("a", "1"))
        Engine.settings.value = JsonObject(emptyMap())
        Engine.bridge = engine
        Engine.ready.value = true
        App.broken.value = null
        NetworkWatch.link.value = Link.Wifi
        Engine.state.value = Snapshot(servers = listOf(server("1"), server("2")))
        Tunnel.held.value = false
        Tunnel.waiting.value = false
        Tunnel.missed = null
        Tunnel.choosing.value = false
        Tunnel.left.value = false
        Tunnel.watch(context, scope)
        service = Robolectric.buildService(TestVpnService::class.java).create()
        pass(0)
    }

    @After
    fun tearDown() {
        service.destroy()
        pass(0)
        scope.cancel()
    }

    private fun server(id: String) = Server(id, "Server $id", "a", "VLESS", "TCP", "REALITY")

    private fun pass(ms: Long) = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms))

    private fun send(action: String) {
        service.get().onStartCommand(Intent(action), 0, ++starts)
        pass(0)
    }

    private fun connect() = send(TunRayVpnService.CONNECT)
    private fun disconnect() = send(TunRayVpnService.DISCONNECT)

    @Test
    fun `connects, and disconnects with the interface closed`() {
        connect()
        assertEquals(Status.On, Tunnel.status.value)
        assertNotNull(engine.tun)
        disconnect()
        assertEquals(Status.Off, Tunnel.status.value)
        assertNull(engine.tun)
        assertFalse(Prefs.wanted)
    }

    @Test
    fun `only the user's own disconnect counts as leaving`() {
        connect()
        disconnect()
        assertTrue(Tunnel.left.value)
        engine.works = false
        connect()
        pass(400_000)
        assertEquals(Status.Off, Tunnel.status.value)
        assertFalse(Tunnel.left.value)
    }

    @Test
    fun `off and quickly on again ends connected`() {
        connect()
        engine.slow += "disconnect"
        disconnect()
        connect()
        engine.release()
        pass(100)
        assertEquals(Status.On, Tunnel.status.value)
        assertNotNull(engine.tun)
        assertTrue(Prefs.wanted)
        assertFalse(shadowOf(service.get()).isStoppedBySelf)
    }

    @Test
    fun `a connect can be cancelled while the engine loads`() {
        Engine.ready.value = false
        connect()
        assertEquals(Status.Connecting, Tunnel.status.value)
        disconnect()
        assertEquals(Status.Off, Tunnel.status.value)
        Engine.ready.value = true
        pass(5_000)
        assertFalse("connect" in engine.asked)
    }

    @Test
    fun `an engine that can't start ends the connect`() {
        Engine.ready.value = false
        connect()
        App.broken.value = "no library"
        pass(100)
        assertEquals(Status.Off, Tunnel.status.value)
        assertFalse(TunRayVpnService.busy)
    }

    @Test
    fun `cancelling the search for the fastest server stops its test`() {
        Prefs.set(Pick("a"))
        connect()
        assertEquals(Status.Connecting, Tunnel.status.value)
        assertTrue("test" in engine.asked)
        disconnect()
        assertTrue("cancel_test" in engine.asked)
        assertNull(Engine.state.value.testing)
        assertEquals(Status.Off, Tunnel.status.value)
    }

    @Test
    fun `connecting during a test uses what it found and lets it go on`() {
        val now = System.currentTimeMillis()
        val found = server("2").copy(real = Outcome("ok", ms = 80), testedAt = now - 800_000)
        // The test has run for long, so its first answer is no longer fresh by itself.
        Engine.state.value = Snapshot(servers = listOf(server("1"), found, server("3")), testing = Testing("real", 1, 3, startedAt = now - 900_000))
        Prefs.set(Pick("a"))
        connect()
        pass(400)
        assertEquals("2", Engine.state.value.conn.liveId)
        assertFalse("the user's own test isn't stopped", "cancel_test" in engine.asked)
        assertNotNull(Engine.state.value.testing)
    }

    @Test
    fun `a test from before the network changed isn't waited for`() {
        val now = System.currentTimeMillis()
        NetworkWatch.since = now - 1_000
        try {
            val old = server("2").copy(real = Outcome("ok", ms = 80), testedAt = now - 5_000)
            Engine.state.value = Snapshot(servers = listOf(server("1"), old), testing = Testing("real", 1, 2, startedAt = now - 9_000))
            Prefs.set(Pick("a"))
            connect()
            assertEquals(listOf("cancel_test", "test"), engine.asked.filter { "test" in it })
            assertFalse("connect" in engine.asked)
        } finally {
            NetworkWatch.since = 0
        }
    }

    @Test
    fun `servers that stay silent don't hold up the rest`() {
        Engine.state.value = Snapshot(servers = List(40) { server("$it") })
        Prefs.set(Pick("a"))
        connect()
        assertEquals(1, engine.asked.count { it == "test" })
        pass(2_100)
        assertEquals("the rest join in", 2, engine.asked.count { it == "test" })
        assertFalse("cancel_test" in engine.asked)
        Engine.state.value = Engine.state.value.run { copy(servers = servers.map { if (it.id == "39") it.copy(real = Outcome("ok", ms = 80), testedAt = System.currentTimeMillis()) else it }) }
        pass(400)
        assertEquals("39", Engine.state.value.conn.liveId)
    }

    @Test
    fun `without blocking it gives up after a few tries and lets traffic out`() {
        engine.works = false
        Engine.state.value = Snapshot(servers = listOf(server("1")))
        connect()
        assertEquals(Status.Connecting, Tunnel.status.value)
        pass(20_000)
        assertEquals(4, engine.asked.count { it == "connect" })
        assertEquals(Status.Off, Tunnel.status.value)
        assertNull(engine.tun)
    }

    /** Ends a connection to server 1 the way a crashed core does. */
    private fun drop(vararg servers: Server) {
        Engine.state.value = Snapshot(servers = servers.toList())
        connect()
        assertEquals(Status.On, Tunnel.status.value)
        engine.works = false
        Engine.state.value = Engine.state.value.copy(conn = Conn())
    }

    @Test
    fun `a connection that ended is given up after a few tries`() {
        drop(server("1"))
        pass(400_000)
        assertEquals("the first connect and three more", 4, engine.asked.count { it == "connect" })
        assertEquals(Status.Off, Tunnel.status.value)
        assertNull(engine.tun)
    }

    @Test
    fun `a connection that ended is brought back`() {
        drop(server("1"))
        pass(1_000)
        engine.works = true
        pass(5_000)
        assertEquals(Status.On, Tunnel.status.value)
    }

    @Test
    fun `a connection that keeps ending at once is given up too`() {
        drop(server("1"))
        engine.works = true
        repeat(3) {
            pass(10_000)
            assertEquals(Status.On, Tunnel.status.value)
            Engine.state.value = Engine.state.value.copy(conn = Conn())
        }
        pass(400_000)
        assertEquals(4, engine.asked.count { it == "connect" })
        assertEquals(Status.Off, Tunnel.status.value)
    }

    @Test
    fun `one that lasted gets all its tries again`() {
        drop(server("1"))
        engine.works = true
        repeat(5) {
            pass(130_000)
            assertEquals(Status.On, Tunnel.status.value)
            Engine.state.value = Engine.state.value.copy(conn = Conn())
        }
        pass(10_000)
        assertEquals(Status.On, Tunnel.status.value)
    }

    @Test
    fun `the tries end after the other groups were tested too`() {
        drop(server("1"), server("2"), server("3").copy(group = "b"), server("4").copy(group = "b"))
        pass(400_000)
        assertTrue(setOf("3", "4") in engine.tested)
        assertEquals(1, engine.asked.count { it == "connect" })
        assertEquals(Status.Off, Tunnel.status.value)
    }

    @Test
    fun `its own group is tried before the others`() {
        drop(server("1"), server("2"), server("3").copy(group = "b"), server("4").copy(group = "b", byHand = true))
        engine.answers = setOf("3", "4")
        engine.works = true
        pass(40_000)
        assertEquals(setOf("1", "2"), engine.tested.first())
        assertEquals(setOf("3"), engine.tested.last())
        assertEquals("3", Engine.state.value.conn.liveId)
    }

    @Test
    fun `the rules can keep it in its own group`() {
        Engine.settings.value = json.parseToJsonElement("""{"switching":{"groups":"own"}}""").jsonObject
        drop(server("1"), server("2"), server("3").copy(group = "b"))
        engine.answers = setOf("3")
        engine.works = true
        pass(60_000)
        assertTrue(engine.tested.isNotEmpty() && engine.tested.none { "3" in it })
    }

    @Test
    fun `without automatic switching only the same server is tried`() {
        Engine.settings.value = JsonObject(mapOf("auto_switch" to JsonPrimitive(false)))
        drop(server("1"), server("2"))
        pass(1_000)
        engine.works = true
        pass(5_000)
        assertTrue(engine.tested.isEmpty())
        assertEquals("1", Engine.state.value.conn.liveId)
    }

    @Test
    fun `without automatic switching the tries end too`() {
        Engine.settings.value = JsonObject(mapOf("auto_switch" to JsonPrimitive(false)))
        drop(server("1"), server("2"))
        pass(400_000)
        assertTrue(engine.tested.isEmpty())
        assertEquals(4, connects())
        assertEquals(Status.Off, Tunnel.status.value)
    }

    private fun connects() = engine.asked.count { it == "connect" }

    private fun passUntilConnect(n: Int) {
        repeat(300) { if (connects() < n) pass(100) }
        assertEquals(n, connects())
    }

    @Test
    fun `another network gives a dropped connection all its tries again`() {
        drop(server("1"))
        passUntilConnect(3)
        NetworkWatch.changes.value++
        pass(400_000)
        assertEquals(7, connects())
        assertEquals(Status.Off, Tunnel.status.value)
    }

    @Test
    fun `another network during the last try counts as well`() {
        drop(server("1"))
        passUntilConnect(4)
        NetworkWatch.changes.value++
        engine.works = true
        pass(5_000)
        assertEquals(5, connects())
        assertEquals(Status.On, Tunnel.status.value)
    }

    @Test
    fun `disconnecting between two tries ends them`() {
        drop(server("1"))
        pass(100)
        assertEquals(1, connects())
        disconnect()
        engine.works = true
        pass(400_000)
        assertEquals(1, connects())
        assertEquals(Status.Off, Tunnel.status.value)
        assertNull(engine.tun)
        assertFalse(Prefs.wanted)
    }

    @Test
    fun `removing the server in use moves on, or ends it without automatic switching`() {
        drop(server("1"), server("2"))
        Engine.state.value = Snapshot(servers = listOf(server("2")))
        engine.works = true
        pass(2_000)
        assertEquals("2", Engine.state.value.conn.liveId)
        Engine.settings.value = JsonObject(mapOf("auto_switch" to JsonPrimitive(false)))
        Engine.state.value = Snapshot(servers = listOf(server("5")))
        pass(2_000)
        assertEquals(Status.Off, Tunnel.status.value)
        assertNull(engine.tun)
    }

    private fun udp(id: String, group: String = "a") = server(id).copy(group = group, needsUdp = true)

    @Test
    fun `where UDP is blocked a group with only UDP servers leads to another group`() {
        engine.answers = setOf("3")
        Prefs.set(Pick("a"))
        Engine.state.value = Snapshot(listOf(udp("1"), udp("2"), server("3").copy(group = "b")), noUdp = true)
        connect()
        pass(3_000)
        assertEquals("3", Engine.state.value.conn.liveId)
        assertEquals(setOf("3"), engine.tested.first())
    }

    @Test
    fun `a picked UDP server that fails leads to another group`() {
        engine.works = false
        engine.answers = setOf("3")
        Engine.state.value = Snapshot(listOf(udp("1"), udp("2"), server("3").copy(group = "b")))
        connect()
        engine.works = true
        pass(25_000)
        assertEquals("3", Engine.state.value.conn.liveId)
    }

    @Test
    fun `the rules keep it in a group with only UDP servers`() {
        Engine.settings.value = json.parseToJsonElement("""{"switching":{"groups":"own"}}""").jsonObject
        engine.answers = setOf("3")
        Prefs.set(Pick("a"))
        Engine.state.value = Snapshot(listOf(udp("1"), udp("2"), server("3").copy(group = "b")), noUdp = true)
        val said = mutableListOf<String?>()
        scope.launch { Engine.notices.collect { said += it.kind } }
        connect()
        pass(200_000)
        assertEquals(Status.Off, Tunnel.status.value)
        assertTrue(engine.tested.none { "3" in it })
        assertTrue("group_udp" in said)
    }

    private fun notes() = shadowOf(context.getSystemService(android.app.NotificationManager::class.java)).allNotifications.map { shadowOf(it).contentTitle.toString() }

    /** A shutdown in the middle of a connection to server 1. */
    private fun shutdown() {
        drop(server("1"))
        engine.internet = false
        pass(20_000)
        assertEquals(Status.Waiting, Tunnel.status.value)
        assertNull("apps aren't held", engine.tun)
    }

    @Test
    fun `in a shutdown it looks for 15 minutes and then stops`() {
        shutdown()
        val tries = engine.asked.count { it == "connect" }
        pass(13 * 60_000)
        assertEquals(Status.Waiting, Tunnel.status.value)
        assertEquals("only the cheap check runs", tries, engine.asked.count { it == "connect" })
        val looks = engine.asked.count { it == "check_internet" }
        assertTrue("$looks looks", looks in 12..20)
        pass(3 * 60_000)
        assertEquals(Status.Off, Tunnel.status.value)
        assertTrue("TunRay stopped trying" in notes())
        val asked = engine.asked.size
        engine.internet = true
        pass(3_600_000)
        assertEquals("it doesn't start again by itself", asked, engine.asked.size)
    }

    @Test
    fun `it reconnects after a shutdown and says so once`() {
        shutdown()
        pass(300_000)
        engine.internet = true
        engine.works = true
        pass(62_000)
        assertEquals(Status.On, Tunnel.status.value)
        assertNotNull(engine.tun)
        assertEquals(1, notes().count { it == "TunRay reconnected" })
    }

    @Test
    fun `without notifications the app says it when it opens`() {
        shadowOf(context.getSystemService(android.app.NotificationManager::class.java)).setNotificationsEnabled(false)
        shutdown()
        engine.internet = true
        engine.works = true
        pass(62_000)
        assertEquals("TunRay reconnected", Tunnel.missed?.title)
    }

    @Test
    fun `another network ends the wait at once`() {
        shutdown()
        pass(60_000)
        engine.internet = true
        engine.works = true
        NetworkWatch.changes.value++
        pass(100)
        assertEquals(Status.On, Tunnel.status.value)
    }

    @Test
    fun `disconnecting ends the wait`() {
        shutdown()
        disconnect()
        pass(1_000)
        val asked = engine.asked.size
        engine.internet = true
        engine.works = true
        pass(20 * 60_000)
        assertEquals(Status.Off, Tunnel.status.value)
        assertEquals("nothing runs on", asked, engine.asked.size)
        assertFalse(Prefs.wanted)
    }

    @Test
    fun `time without a network doesn't count`() {
        shutdown()
        NetworkWatch.link.value = Link.None
        pass(30 * 60_000)
        assertEquals(Status.Waiting, Tunnel.status.value)
        NetworkWatch.link.value = Link.Wifi
        engine.internet = true
        engine.works = true
        pass(62_000)
        assertEquals(Status.On, Tunnel.status.value)
    }

    @Test
    fun `turning blocking on during the wait holds the apps again`() {
        shutdown()
        Prefs.setHoldTraffic(true)
        pass(1_000)
        assertNotNull(engine.tun)
        pass(60 * 60_000)
        assertNotNull(engine.tun)
        assertEquals(Status.Blocked, Tunnel.status.value)
    }

    private fun taken(other: Boolean = true): Pair<String, String> {
        Engine.state.value = Snapshot(servers = listOf(server("1")))
        connect()
        service.get().onRevoke()
        pass(1_000)
        if (other) {
            val network = context.getSystemService(ConnectivityManager::class.java)
            shadowOf(network).setNetworkCapabilities(network.activeNetwork, ShadowNetworkCapabilities.newInstance().also { shadowOf(it).addTransportType(NetworkCapabilities.TRANSPORT_VPN) })
        }
        pass(3_000)
        assertEquals(Status.Off, Tunnel.status.value)
        return shadowOf(context.getSystemService(android.app.NotificationManager::class.java)).allNotifications.map { shadowOf(it) }
            .map { it.contentTitle.toString() to it.contentText.toString() }.single { it.first.startsWith("TunRay disc") }
    }

    @Test
    fun `another VPN taking over says the connection ended`() {
        val (_, text) = taken()
        assertTrue(text, "took over" in text && "Block traffic" !in text)
    }

    @Test
    fun `turned off in Android it doesn't name another VPN app`() {
        val (_, text) = taken(other = false)
        assertEquals("The VPN was turned off in Android, so TunRay disconnected", text)
    }

    @Test
    fun `with blocking it also says the block is off`() {
        Prefs.setHoldTraffic(true)
        val (_, text) = taken()
        assertTrue(text, text.endsWith("Block traffic is off until you connect again."))
    }

    /** The server stops answering while the engine keeps the connection. */
    private fun silence() {
        Engine.state.value = Snapshot(servers = listOf(server("1")))
        connect()
        Engine.state.value = Engine.state.value.copy(health = listOf(Health(1)))
        pass(0)
        assertEquals(Status.Reconnecting, Tunnel.status.value)
    }

    @Test
    fun `a silent server is left after 15 minutes`() {
        engine.internet = true
        silence()
        pass(14 * 60_000)
        assertEquals(Status.Reconnecting, Tunnel.status.value)
        assertNotNull(engine.tun)
        pass(2 * 60_000)
        assertEquals(Status.Off, Tunnel.status.value)
        assertNull(engine.tun)
    }

    @Test
    fun `a silent server is left early when nothing answers`() {
        engine.internet = false
        silence()
        pass(100_000)
        assertEquals(Status.Waiting, Tunnel.status.value)
        assertNull(engine.tun)
    }

    @Test
    fun `with blocking a silent server or a shutdown never lets traffic out`() {
        Prefs.setHoldTraffic(true)
        engine.internet = false
        silence()
        pass(60 * 60_000)
        assertEquals(Status.Reconnecting, Tunnel.status.value)
        assertNotNull(engine.tun)
        engine.works = false
        Engine.state.value = Engine.state.value.copy(conn = Conn(), health = emptyList())
        pass(60 * 60_000)
        assertEquals(Status.Blocked, Tunnel.status.value)
        assertNotNull(engine.tun)
    }

    @Test
    fun `with blocking it holds traffic and connects once a server answers`() {
        Prefs.setHoldTraffic(true)
        engine.works = false
        Engine.state.value = Snapshot(servers = listOf(server("1")))
        connect()
        pass(60_000)
        assertEquals(Status.Blocked, Tunnel.status.value)
        assertNotNull(engine.tun)
        val before = engine.asked.count { it == "connect" }
        engine.works = true
        pass(120_000)
        assertEquals(Status.On, Tunnel.status.value)
        assertEquals(before + 1, engine.asked.count { it == "connect" })
    }

    @Test
    fun `another network is tried at once`() {
        Prefs.setHoldTraffic(true)
        engine.works = false
        Engine.state.value = Snapshot(servers = listOf(server("1")))
        connect()
        pass(100_000)
        engine.works = true
        NetworkWatch.changes.value++
        pass(100)
        assertEquals(Status.On, Tunnel.status.value)
    }

    @Test
    fun `a connection the engine brings back by itself is kept`() {
        Prefs.setHoldTraffic(true)
        engine.works = false
        Engine.state.value = Snapshot(servers = listOf(server("1"), server("2")))
        connect()
        pass(100_000)
        val before = engine.asked.count { it == "connect" }
        Engine.state.value = Engine.state.value.copy(conn = Conn(Phase.On, liveId = "2"))
        pass(100)
        assertEquals(Status.On, Tunnel.status.value)
        assertEquals(before, engine.asked.count { it == "connect" })
    }

    @Test
    fun `the first state doesn't replace a newer one`() {
        val hello = CoroutineScope(Dispatchers.Unconfined)
        val sent = mutableListOf<String>()
        Engine.bridge = object : Bridge by engine {
            override fun send(line: String) { sent += line }
        }
        hello.launch { Engine.hello() }
        val id = json.parseToJsonElement(sent.first()).jsonObject.getValue("id").jsonPrimitive.content
        val state = { name: String -> """{"servers":[{"id":"9","name":"$name"}]}""" }
        Engine.receive("""{"id":$id,"ok":true,"data":${state("first")}}""")
        Engine.receive("""{"event":{"type":"state","snapshot":${state("newer")}}}""")
        pass(100)
        assertEquals("newer", Engine.state.value.servers.single().name)
        hello.cancel()
    }

    @Test
    fun `Android ending the service ends the connection too`() {
        connect()
        service.destroy()
        pass(100)
        assertEquals("disconnect", engine.asked.last())
        assertEquals(Status.Off, Tunnel.status.value)
        service = Robolectric.buildService(TestVpnService::class.java).create()
    }
}
