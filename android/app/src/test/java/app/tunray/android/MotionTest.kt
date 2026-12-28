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
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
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
    fun `the wheel turns past every server and stops on the fastest`() {
        compose.mainClock.autoAdvance = false
        val names = listOf("🇹🇷 Istanbul 2" to 240, "🇫🇷 Paris 1" to 171, "🇵🇱 Warsaw" to 188, "🇦🇪 Dubai 3" to null, "🇳🇱 Amsterdam 4" to 142, "🇯🇵 Tokyo" to 410, "🇪🇸 Madrid" to 196, "🇬🇧 London 7" to 160, "🇮🇹 Milan" to null, "🇸🇪 Stockholm" to 127, "🇨🇭 Zurich" to 109, "🇱🇻 Riga" to 148)
        val all = names.mapIndexed { i, (name, ms) -> Server("$i", name, "A", real = if (ms == null) Outcome("failed") else Outcome("ok", ms)) }
        fun race(n: Int): Race {
            val seen = all.take(n)
            return Race(n, all.size, seen.filter { it.real?.ok == true }.byDelay(), seen.filter { it.real?.failed == true }.map { it.id }.toSet(), seen, all.drop(n))
        }
        var now by mutableStateOf(race(0))
        compose.setContent { TunRayTheme(false) { androidx.compose.foundation.layout.Column(Modifier.requiredSize(328.dp, 92.dp)) { app.tunray.android.ui.RaceHead(now, "Testing ${now.done} of 12"); app.tunray.android.ui.Wheel(now, Modifier.requiredSize(328.dp, 60.dp)) } } }
        for (part in 1..3) {
            compose.mainClock.advanceTimeBy(350)
            compose.onRoot().captureRoboImage("build/screens/wheel-00-$part.png")
        }
        for (n in 1..12) {
            compose.runOnUiThread { now = race(n) }
            for (part in 1..2) {
                compose.mainClock.advanceTimeBy(210)
                compose.onRoot().captureRoboImage("build/screens/wheel-%02d-$part.png".format(n))
            }
        }
        compose.mainClock.advanceTimeBy(1200)
        compose.onRoot().captureRoboImage("build/screens/wheel-13-1.png")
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
            assertEquals("$lang $to", listOf(places[0]), places.distinct())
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
