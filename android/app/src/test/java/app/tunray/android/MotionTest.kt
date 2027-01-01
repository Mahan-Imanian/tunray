// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.content.Context
import android.os.SystemClock
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import app.tunray.android.engine.Conn
import app.tunray.android.engine.Exit
import app.tunray.android.engine.Outcome
import app.tunray.android.engine.Phase
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Totals
import app.tunray.android.ui.AppModel
import app.tunray.android.ui.Frame
import app.tunray.android.ui.HomeContent
import app.tunray.android.ui.HomeState
import app.tunray.android.ui.MapArt
import app.tunray.android.ui.TunRayTheme
import app.tunray.android.ui.World
import app.tunray.android.ui.steady
import app.tunray.android.vpn.Link
import com.github.takahirom.roborazzi.captureRoboImage
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule as TestRule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Follows Home from one state of the connection to the next with motion on, and keeps a picture of each moment. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = android.app.Application::class)
class MotionTest {
    @get:TestRule
    val compose = createComposeRule()
    private val servers = listOf("🇩🇪 Frankfurt" to 143, "🇳🇱 Amsterdam" to 212, "🇫🇮 Helsinki" to 310, "🇬🇧 London" to 260).mapIndexed { i, (name, ms) -> Server("${i + 1}", name, "Alpha", "VLESS", "TCP", "REALITY", Outcome("ok", ms)) }
    private var state by mutableStateOf(HomeState(Snapshot(servers), Status.Off, Link.Wifi, home = "IR"))
    private var shots = 0

    @Before
    fun setUp() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        RuntimeEnvironment.setQualifiers("w412dp-h892dp-xhdpi")
        Prefs.load(context)
        I18n.use(context, Lang.En)
        Prefs.setReduceMotion(false)
        World.load(context.assets)
        MapArt.painter = kotlin.coroutines.EmptyCoroutineContext
    }

    @After
    fun tearDown() = Prefs.setReduceMotion(false)

    private fun to(status: Status, conn: Conn, race: Race?, vararg moments: Long) {
        compose.runOnUiThread { state = state.copy(s = state.s.copy(conn = conn), status = status, race = race) }
        compose.mainClock.advanceTimeByFrame()
        for (ms in moments) {
            compose.mainClock.advanceTimeBy(ms)
            compose.onRoot().captureRoboImage("build/screens/motion-%02d-${status.name.lowercase()}.png".format(++shots))
        }
    }

    @Test
    fun `every change of state can be drawn at any moment`() {
        compose.mainClock.autoAdvance = false
        val model = AppModel()
        compose.setContent { TunRayTheme(true) { Frame(model) { wide -> HomeContent(model, wide, state) } } }
        val live = Conn(Phase.On, "1", since = System.currentTimeMillis(), traffic = Totals(1, 1), exit = Exit("203.0.113.24", "DE"))
        to(Status.Off, Conn(), null, 1500)
        to(Status.Connecting, Conn(Phase.Connecting), Race(0, 4), 1200)
        to(Status.Connecting, Conn(Phase.Connecting), Race(2, 4, servers.take(2)), 500)
        to(Status.Connecting, Conn(Phase.Connecting, targetId = "1"), null, 600, 1000)
        to(Status.On, live, null, 300, 350, 250, 1200)
        to(Status.Reconnecting, live, null, 300, 900)
        to(Status.On, live, null, 700)
        to(Status.Off, Conn(), null, 200, 1500)
        assertEquals(14, shots)
    }

    @Test
    fun `the live speeds stand still long enough to read`() {
        val model = AppModel()
        var at = 10_000L
        val seen = List(40) { i ->
            model.trace(app.tunray.android.engine.Speeds(40_000L + 9_000 * (i % 3), 800_000L + 900_000L * (i * 7 % 5)), at)
            at += 1_000
            model.written.down
        }
        val changes = seen.zipWithNext().withIndex().filter { (_, p) -> p.first != p.second }.map { it.index }
        assertTrue(changes.size in 1..20 && changes.zipWithNext().all { (a, b) -> b - a >= 2 })
        // Traffic that stops says so at once.
        while (model.trail.last().down > 0) { model.trace(app.tunray.android.engine.Speeds(), at); at += 1_000 }
        assertEquals(app.tunray.android.engine.Speeds(), model.written)
    }

    @Test
    fun `servers take their place as results come in`() {
        compose.mainClock.autoAdvance = false
        val names = listOf("🇹🇷 Istanbul 2" to 240, "🇫🇷 Paris 1" to 171, "🇵🇱 Warsaw" to 188, "🇦🇪 Dubai 3" to null, "🇳🇱 Amsterdam 4" to 142, "🇯🇵 Tokyo" to 410, "🇪🇸 Madrid" to 96)
        val then = System.currentTimeMillis() + 60_000
        val all = names.mapIndexed { i, (name, _) -> Server("$i", name, "Alpha", "VLESS", "TCP", "REALITY") }
        var now by mutableStateOf(Snapshot(all, testing = app.tunray.android.engine.Testing("real", 0, all.size)))
        val model = AppModel()
        compose.setContent { TunRayTheme(true) { Frame(model.also { it.open(app.tunray.android.ui.Tab.Servers) }) { wide -> app.tunray.android.ui.ServersContent(model, now, Status.Off, Pick(), wide) } } }
        for (n in 0..all.size) {
            compose.runOnUiThread {
                now = now.copy(all.mapIndexed { i, s -> if (i < n) s.copy(real = names[i].second?.let { Outcome("ok", it) } ?: Outcome("failed"), testedAt = then + i) else s }, testing = app.tunray.android.engine.Testing("real", n, all.size))
            }
            for (part in 1..3) {
                compose.mainClock.advanceTimeBy(130)
                compose.onRoot().captureRoboImage("build/screens/rank-$n-$part.png")
            }
        }
    }

    @Test
    fun `a message grows out of what is there`() {
        compose.mainClock.autoAdvance = false
        val model = AppModel()
        var tab by mutableStateOf(app.tunray.android.ui.Tab.Home)
        compose.setContent { TunRayTheme(false) { Frame(model) { wide -> if (tab == app.tunray.android.ui.Tab.Home) HomeContent(model, wide, state) } } }
        compose.mainClock.advanceTimeBy(1500)
        for (place in listOf(app.tunray.android.ui.Tab.Home, app.tunray.android.ui.Tab.Rules)) {
            compose.runOnUiThread {
                tab = place
                model.open(place)
                model.notes.show(app.tunray.android.ui.Note("Backup saved", tone = app.tunray.android.ui.Tone.Good))
            }
            for ((i, ms) in listOf(64L, 80, 100, 160, 400, 1_810, 80, 80, 80, 80, 80, 80, 80).withIndex()) {
                compose.mainClock.advanceTimeBy(ms)
                compose.onRoot().captureRoboImage("build/screens/message-${place.name.lowercase()}-$i.png")
            }
            compose.mainClock.advanceTimeBy(1000)
            assertEquals(null, model.notes.now)
        }
    }

    @Test
    fun `the WARP ring swells where an address answers`() {
        compose.mainClock.autoAdvance = false
        var tries by mutableStateOf(0)
        val began = System.currentTimeMillis() - 5_000
        compose.setContent {
            val lanes = listOf(0, 1, 2).map { app.tunray.android.engine.WarpLane(listOf("wireguard", "http2", "http3")[it], List(tries) { n -> it == 1 && n == 3 }, if (it == 1 && tries > 3) 142 else null) }
            TunRayTheme(true) { app.tunray.android.ui.WarpButton(AppModel(), Snapshot(warpScan = app.tunray.android.engine.WarpScan("search", lanes = lanes, startedAt = began))) }
        }
        compose.mainClock.advanceTimeBy(600)
        for (i in 0..7) {
            compose.runOnUiThread { tries = i }
            compose.mainClock.advanceTimeBy(260)
            compose.onRoot().captureRoboImage("build/screens/warp-try-$i.png")
        }
    }

    @Test
    fun `the main button stays where it is in every state`() {
        Prefs.setReduceMotion(true)
        val model = AppModel()
        var size by mutableStateOf(DpSize.Zero)
        compose.setContent {
            CompositionLocalProvider(LocalDensity provides Density(2f)) {
                TunRayTheme(true) { Box(Modifier.requiredSize(size)) { HomeContent(model, size.width >= 600.dp, state) } }
            }
        }
        val live = Conn(Phase.On, "1", traffic = Totals(1, 1), exit = Exit("203.0.113.24", "DE"))
        val states = listOf(
            state,
            state.copy(status = Status.Connecting, s = state.s.copy(conn = Conn(Phase.Connecting)), race = Race(2, 4, servers.take(2))),
            state.copy(status = Status.Connecting, s = state.s.copy(conn = Conn(Phase.Connecting, targetId = "1"))),
            state.copy(status = Status.On, s = state.s.copy(conn = live)),
            state.copy(status = Status.Reconnecting, s = state.s.copy(conn = live)),
            state.copy(status = Status.Blocked, s = state.s.copy(conn = live)),
            state.copy(status = Status.Waiting),
        )
        val sizes = listOf(DpSize(412.dp, 892.dp), DpSize(360.dp, 740.dp), DpSize(320.dp, 640.dp), DpSize(320.dp, 568.dp), DpSize(740.dp, 360.dp), DpSize(800.dp, 1280.dp))
        // Long labels only matter where there is little room.
        for (lang in Lang.entries) for (to in if (lang == Lang.En) sizes else sizes.subList(1, 3)) {
            compose.runOnUiThread { I18n.use(ApplicationProvider.getApplicationContext(), lang) }
            val places = states.map { now ->
                compose.runOnUiThread { size = to; state = now }
                compose.waitForIdle()
                val main = compose.onNodeWithTag("main").fetchSemanticsNode()
                val others = compose.onAllNodes(hasClickAction()).fetchSemanticsNodes().filter { it.id != main.id }
                val gap = others.minOf { o -> main.boundsInRoot.let { m -> maxOf(o.boundsInRoot.top - m.bottom, m.top - o.boundsInRoot.bottom, o.boundsInRoot.left - m.right, m.left - o.boundsInRoot.right) } } / 2
                assertTrue("$lang $to ${now.status}: ${gap}dp to the next button", gap >= 12f)
                main.boundsInRoot
            }
            assertEquals("$lang $to ${states.map { it.status }.zip(places) { s, r -> "$s ${r.top}" }}", listOf(places[0]), places.distinct())
        }
    }

    @Test
    fun `a panel opens, changes with the step, and goes`() {
        val model = AppModel()
        var step by mutableStateOf(0)
        var closed = 0
        compose.setContent {
            TunRayTheme(true) {
                Frame(model) { wide ->
                    HomeContent(model, wide, state)
                    if (step == 1) app.tunray.android.ui.PickSheet("Pick", null, List(6) { it to "Choice $it" }, 0, { closed++; step = 0 }) { step = 2 }
                    if (step == 2) app.tunray.android.ui.Confirm("Remove it?", "It can't be brought back.", "Remove", { closed++; step = 0 }) {}
                }
            }
        }
        compose.mainClock.autoAdvance = false
        fun film(name: String, vararg moments: Long) = moments.forEachIndexed { i, ms ->
            compose.mainClock.advanceTimeBy(ms)
            compose.onRoot().captureRoboImage("build/screens/panel-$name-$i.png")
        }
        compose.runOnUiThread { step = 1 }
        film("open", 48, 64, 64, 400)
        compose.onNodeWithText("Choice 5").assertExists()
        compose.runOnUiThread { step = 2 }
        film("step", 64, 80, 400)
        compose.onNodeWithText("Choice 5").assertDoesNotExist()
        compose.onNodeWithTag("tray").performTouchInput { swipeDown(durationMillis = 100) }
        film("close", 64, 500)
        assertEquals(1, closed)
        compose.onNodeWithTag("tray").assertDoesNotExist()
        compose.onNodeWithTag("main").assertExists()
    }

    @Test
    fun `a stopped scan says what stopped it`() {
        fun failed(at: Long, error: String) = app.tunray.android.engine.WarpScan("failed", error, startedAt = at)
        var scan by mutableStateOf(failed(1, "nothing"))
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.WarpButton(AppModel(), Snapshot(warpScan = scan), byHand = {}) } }
        compose.onNodeWithText("Nothing got through").assertDoesNotExist()
        fun shows(next: app.tunray.android.engine.WarpScan, name: String, vararg texts: String) {
            scan = next
            compose.waitForIdle()
            compose.onRoot().captureRoboImage("build/screens/warp-stopped-$name.png")
            for (text in texts) compose.onNodeWithText(text, substring = true).assertExists()
        }
        shows(failed(2, "nothing"), "nothing", "Nothing got through", "Try another network")
        shows(failed(3, "keys"), "keys", "Couldn't get keys from Cloudflare", "WARP needs keys from Cloudflare")
        shows(failed(4, "Xray 26.12.31 failed its integrity check (expected aa, got bb)"), "xray", "Something stopped the scan", "The Xray engine failed its integrity check.", "Install TunRay again")
        compose.onNodeWithText("Nothing got through").assertDoesNotExist()
    }

    @Test
    fun `a tap beside a field lets go of it`() {
        val model = AppModel()
        compose.setContent { TunRayTheme(true) { Frame(model.also { it.open(app.tunray.android.ui.Tab.Rules) }) { app.tunray.android.ui.RulesContent(model, app.tunray.android.engine.Routing(rules = listOf(app.tunray.android.engine.Rule("1", "example.com", "proxy"))), emptyList(), AppMode.All, 0) } } }
        val field = compose.onNode(hasSetTextAction())
        field.performScrollTo().performClick()
        field.assertIsFocused().performClick()
        field.assertIsFocused()
        compose.onNodeWithText("Sites").performTouchInput { click() }
        field.assertIsNotFocused()
    }

    @Test
    fun `a map that moves never jumps`() {
        compose.mainClock.autoAdvance = false
        val model = AppModel()
        compose.setContent { TunRayTheme(true) { Frame(model) { wide -> HomeContent(model, wide, state) } } }
        val far = state.copy(s = state.s.copy(conn = Conn(Phase.On, "3", since = 1, exit = Exit("203.0.113.24", "JP"))), status = Status.On)
        compose.mainClock.advanceTimeBy(1500)
        compose.runOnUiThread { state = far }
        for (i in 0..8) {
            compose.mainClock.advanceTimeBy(if (i == 0) 16 else 200)
            compose.onRoot().captureRoboImage("build/screens/glide-$i.png")
        }
    }

    @Test
    fun `a double tap on connect does not cancel`() {
        var on by mutableStateOf(false)
        var taps = 0
        compose.setContent { Box(Modifier.size(80.dp).testTag("button").clickable(onClick = steady(on) { taps++; on = !on })) }
        compose.onNodeWithTag("button").performClick()
        compose.onNodeWithTag("button").performClick()
        assertEquals(1, taps)
        SystemClock.sleep(600)
        compose.onNodeWithTag("button").performClick()
        assertEquals(2, taps)
    }
}
