// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Looper
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import app.tunray.android.engine.Bridge
import app.tunray.android.engine.Conn
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Notice
import app.tunray.android.engine.Phase
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Sub
import app.tunray.android.engine.json
import app.tunray.android.ui.AppModel
import app.tunray.android.ui.MainActivity
import app.tunray.android.ui.RulesScreen
import app.tunray.android.ui.Tab
import app.tunray.android.ui.TunRayTheme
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
import kotlinx.serialization.json.put
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** An engine that saves settings and imports, and answers when told to. Like the real one, it hears nothing before it starts. */
private class SlowEngine : Bridge {
    var saved = json.parseToJsonElement("""{"a":1,"b":1,"routing":{"mode":"rules","rules":[]},"presets":[{"id":"iran","name":"Iranian sites go direct","description":"","action":"direct","matchers":["geoip:ir"]},{"id":"ads","name":"Block common ad and tracking hosts","description":"","action":"block","matchers":["ads"]}]}""").jsonObject
    var holding = false
    private val kept = ArrayDeque<() -> Unit>()

    override fun send(line: String) {
        val message = json.parseToJsonElement(line).jsonObject
        val req = message.getValue("req").jsonObject
        val type = req.getValue("type").jsonPrimitive.content
        if (!Engine.ready.value && type != "hello") return
        val id = message.getValue("id").jsonPrimitive.content
        val answer = {
            val data = when (type) {
                "set_settings" -> { saved = req.getValue("settings").jsonObject; saved.toString() }
                "get_settings" -> saved.toString()
                "import" -> """{"added":1,"duplicates":0,"group":"New"}"""
                else -> "null"
            }
            Engine.receive("""{"id":$id,"ok":true,"data":$data}""")
        }
        if (holding) kept += answer else answer()
    }

    fun release() {
        holding = false
        while (kept.isNotEmpty()) kept.removeFirst()()
    }

    override fun setTun(fd: Int, mtu: Int, ipv6: Boolean) = Unit
    override fun reopen() = Unit
    override fun setNetwork(json: String) = Unit
}

/** Things that overlap: two changes at once, an answer after the screen is gone, a tap before the engine is up. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = android.app.Application::class, qualifiers = "w400dp-h900dp-port-xhdpi")
class StateTest {
    @get:Rule val compose = createComposeRule()
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val engine = SlowEngine()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val model = AppModel()

    @Before
    fun setUp() {
        Prefs.load(context)
        I18n.use(context, Lang.En)
        Prefs.set(Pick("a", "1"))
        Engine.bridge = engine
        Engine.ready.value = true
        Engine.settings.value = engine.saved
        Engine.state.value = Snapshot(servers = listOf(server("1", "a"), server("2", "a")), subs = listOf(Sub("s", "a")))
        App.broken.value = null
        Tunnel.held.value = false
        Tunnel.choosing.value = false
        Tunnel.left.value = false
        Tunnel.watch(context, scope)
        pass()
    }

    @After
    fun tearDown() = scope.cancel()

    private fun server(id: String, group: String) = Server(id, "Server $id", group, "VLESS")
    private fun pass(ms: Long = 50) = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms))

    @Test fun `two settings changed at once are both kept`() {
        engine.holding = true
        scope.launch { Engine.setSettings { put("a", 2) } }
        scope.launch { Engine.setSettings { put("b", 2) } }
        pass()
        engine.release()
        pass()
        assertEquals("2", engine.saved.getValue("a").jsonPrimitive.content)
        assertEquals("2", engine.saved.getValue("b").jsonPrimitive.content)
    }

    @Test fun `a failure that comes after a disconnect is not shown`() {
        val down = Notice(level = "error", kind = "server_down", server = "one", diagnosis = "offline")
        model.hear(down)
        assertEquals("Your server isn't answering", model.problem?.title)
        model.problem = null
        Tunnel.left.value = true
        model.hear(down)
        assertNull(model.problem)
    }

    @Test fun `two rules switched on at once are both kept`() {
        compose.setContent { TunRayTheme(false) { RulesScreen(model) } }
        engine.holding = true
        compose.onNodeWithText("Iranian sites go direct", substring = true).performClick()
        compose.onNodeWithText("Block common ad and tracking hosts", substring = true).performClick()
        engine.release()
        pass()
        compose.waitForIdle()
        compose.onNodeWithText("Iranian sites go direct", substring = true).assertIsOn()
        compose.onNodeWithText("Block common ad and tracking hosts", substring = true).assertIsOn()
    }

    @Test fun `a renamed group stays picked`() {
        Engine.state.value = Snapshot(servers = listOf(server("1", "b"), server("2", "b")), subs = listOf(Sub("s", "b")))
        pass()
        assertEquals(Pick("b", "1"), Prefs.pick.value)
    }

    @Test fun `a removed group doesn't stay picked`() {
        Engine.state.value = Snapshot(servers = listOf(server("9", "z")))
        pass()
        assertEquals(Pick(), Prefs.pick.value)
    }

    @Test fun `an import before the engine is up goes through once it is`() {
        Engine.ready.value = false
        model.import("vless://x@example.com:443#a")
        pass()
        Engine.ready.value = true
        pass()
        assertFalse(model.busy)
        assertNull(model.importProblem)
    }

    @Test fun `new servers don't take over a live connection`() {
        Engine.state.value = Engine.state.value.copy(conn = Conn(Phase.On, liveId = "1"))
        pass()
        model.import("vless://x@example.com:443#a")
        pass()
        assertEquals(Pick("a", "1"), Prefs.pick.value)
    }

    @Test fun `coming back from recents doesn't offer an old link again`() {
        val link = Intent(Intent.ACTION_VIEW, Uri.parse("vless://x@example.com:443#a"))
        val fresh = Robolectric.buildActivity(MainActivity::class.java, link).setup()
        assertEquals("vless://x@example.com:443#a", fresh.get().model.offer)
        fresh.pause().stop().destroy()
        val again = Robolectric.buildActivity(MainActivity::class.java, Intent(link).addFlags(Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY)).setup()
        assertNull(again.get().model.offer)
        again.pause().stop().destroy()
    }

    @Test fun `an import finishes when the text size changes under it`() {
        val screen = Robolectric.buildActivity(MainActivity::class.java).setup()
        engine.holding = true
        // The sheet stays closed here: its spinner never lets the test's clock rest.
        screen.get().model.import("vless://x@example.com:443#a")
        screen.recreate()
        assertEquals(true, screen.get().model.busy)
        engine.release()
        pass()
        assertFalse(screen.get().model.busy)
        assertEquals(Tab.Servers, screen.get().model.tab)
        screen.pause().stop().destroy()
    }
}
