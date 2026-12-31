// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.content.Context
import android.content.Intent
import android.os.Looper
import android.os.ParcelFileDescriptor
import androidx.test.core.app.ApplicationProvider
import app.tunray.android.engine.Bridge
import app.tunray.android.engine.Conn
import app.tunray.android.engine.Engine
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

/** The service with an interface that always opens. */
class TestVpnService : TunRayVpnService() {
    override fun establish(): ParcelFileDescriptor? = ParcelFileDescriptor.createPipe()[0]
}

/** Answers like the engine, with the parts of it a test turns on. */
private class FakeEngine : Bridge {
    val asked = mutableListOf<String>()
    var works = true
    /** Keeps the answers to these back until [release]. */
    val slow = mutableSetOf<String>()
    var tun: Int? = null
    private val kept = mutableListOf<Long>()

    override fun send(line: String) {
        val message = json.parseToJsonElement(line).jsonObject
        val req = message.getValue("req").jsonObject
        val type = req.getValue("type").jsonPrimitive.content
        asked += type
        when (type) {
            "connect" -> connect(req)
            "disconnect" -> phase(Conn())
            "test" -> Engine.state.value = Engine.state.value.copy(testing = Testing("real", 0, 2))
            "cancel_test" -> Engine.state.value = Engine.state.value.copy(testing = null)
        }
        val id = message.getValue("id").jsonPrimitive.content.toLong()
        if (type in slow) kept += id else reply(id)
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
        Engine.bridge = engine
        Engine.ready.value = true
        App.broken.value = null
        NetworkWatch.link.value = Link.Wifi
        Engine.state.value = Snapshot(servers = listOf(server("1"), server("2")))
        Tunnel.held.value = false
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
