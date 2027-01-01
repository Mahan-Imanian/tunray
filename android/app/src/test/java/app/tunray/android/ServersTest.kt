// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.content.ClipboardManager
import android.content.Context
import android.os.Bundle
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import androidx.test.core.app.ApplicationProvider
import app.tunray.android.engine.Conn
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Outcome
import app.tunray.android.engine.Phase
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Testing
import app.tunray.android.ui.AppModel
import app.tunray.android.ui.NotesHost
import app.tunray.android.ui.Page
import app.tunray.android.ui.ServersContent
import app.tunray.android.ui.Sheet
import app.tunray.android.ui.Tab
import app.tunray.android.ui.TunRayTheme
import app.tunray.android.ui.copy
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** What the server list does, apart from how it looks. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = android.app.Application::class, qualifiers = "w400dp-h900dp-port-xhdpi")
class ServersTest {
    @get:Rule val compose = createComposeRule()
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val model = AppModel()

    @Before
    fun setUp() {
        Prefs.load(context)
        I18n.use(context, Lang.En)
        Prefs.set(Pick())
        app.tunray.android.ui.MapArt.painter = kotlin.coroutines.EmptyCoroutineContext
    }

    private fun server(id: String, ms: Int?, group: String = "A") =
        Server(id, id, group, "VLESS", real = if (ms == null) null else if (ms < 0) Outcome("failed") else Outcome("ok", ms), testedAt = 1)

    @Test
    fun `a message on Home leaves the main button free`() {
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.Frame(model) { wide -> app.tunray.android.ui.HomeContent(model, wide, app.tunray.android.ui.HomeState(Snapshot(servers = listOf(Server(id = "one", name = "One"))), Status.Off, app.tunray.android.vpn.Link.Wifi)) } } }
        model.say("Added 1 server")
        compose.waitForIdle()
        assertTrue(compose.onNodeWithText("Added 1 server").getUnclippedBoundsInRoot().bottom < compose.onNodeWithText(t("Connect")).getUnclippedBoundsInRoot().top)
    }

    @Test
    fun `Fastest comes first in Quick switch once connected`() {
        val lands = listOf("DE", "NL", "FI", "SE", "FR", "GB", "US", "JP", "TR")
        val all = lands.mapIndexed { i, land -> server("Server ${i + 1}", 61 + i).copy(country = land) }
        var h by mutableStateOf(app.tunray.android.ui.HomeState(Snapshot(all), Status.Off, app.tunray.android.vpn.Link.Wifi))
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.Frame(model) { wide -> app.tunray.android.ui.HomeContent(model, wide, h) } } }
        compose.waitForIdle()
        h = h.copy(s = Snapshot(all, conn = Conn(Phase.On, "Server 1", since = System.currentTimeMillis())), status = Status.On)
        compose.waitForIdle()
        assertTrue(compose.onNodeWithContentDescription("Fastest server", substring = true).getUnclippedBoundsInRoot().left.value >= 0f)
    }

    @Test
    fun `the traffic shows as soon as it is connected`() {
        val all = listOf(server("Server 1", 60))
        fun home(phase: Phase, status: Status) = app.tunray.android.ui.HomeState(Snapshot(all, conn = Conn(phase, "Server 1", since = System.currentTimeMillis())), status, app.tunray.android.vpn.Link.Wifi)
        var h by mutableStateOf(home(Phase.Connecting, Status.Connecting))
        compose.mainClock.autoAdvance = false
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.Frame(model) { wide -> app.tunray.android.ui.HomeContent(model, wide, h) } } }
        compose.mainClock.advanceTimeBy(1000)
        compose.onNodeWithContentDescription("Download", substring = true).assertDoesNotExist()
        h = home(Phase.On, Status.On)
        compose.mainClock.advanceTimeBy(300)
        compose.onNodeWithContentDescription("Download", substring = true).assertExists()
    }

    @Test
    fun `a message goes with a tap, a swipe or its button`() {
        var undone = 0
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.Frame(model.also { it.open(Tab.Rules) }) {} } }
        fun show() {
            model.undoable("Rule removed") { undone++ }
            compose.waitForIdle()
            compose.onNodeWithText("Rule removed").assertIsDisplayed()
        }
        for (send in listOf<androidx.compose.ui.test.TouchInjectionScope.() -> Unit>({ click() }, { swipe(center, center + Offset(0f, 200f)) }, { swipe(center, center - Offset(200f, 0f)) })) {
            show()
            compose.onNodeWithText("Rule removed").performTouchInput(send)
            compose.waitForIdle()
            compose.onNodeWithText("Rule removed").assertDoesNotExist()
        }
        assertEquals(0, undone)
        model.open(Tab.Home)
        show()
        compose.onNodeWithText("Rule removed").performTouchInput { swipe(center, Offset(center.x, -4f)) }
        compose.waitForIdle()
        compose.onNodeWithText("Rule removed").assertDoesNotExist()
        assertEquals(0, undone)
        show()
        compose.onNodeWithText("Undo").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Rule removed").assertDoesNotExist()
        assertEquals(1, undone)
    }

    @Test
    fun `a server says how it gets past the filter`() {
        for ((split, word) in listOf(null to null, "split" to "split", "ff" to "F&F", "decoy" to "decoy")) assertEquals(word, server("a", 1).copy(split = split).way())
        val read = kotlinx.serialization.json.Json { ignoreUnknownKeys = true }.decodeFromString<Server>("""{"id":"a","name":"A","split":"decoy"}""")
        assertEquals("decoy", read.split)
    }

    /** Its row in the list, not the card of the fastest above it. */
    private fun row(name: String) = compose.onNode(hasText(name) and hasClickAction() and !hasText("Fastest"))

    private fun arrow(name: String) = compose.onAllNodesWithContentDescription("Expand, $name").onLast()

    private fun top(name: String) = row(name).getUnclippedBoundsInRoot().top

    @Test fun `rows change places as results come in`() {
        val then = System.currentTimeMillis() + 1_000
        val (a, b, c) = listOf(server("one", 100), server("two", 200), server("three", 300))
        var s by mutableStateOf(Snapshot(listOf(a, b, c), testing = Testing("real", 0, 3)))
        compose.setContent { TunRayTheme(false) { ServersContent(model, s, Status.Off, Pick()) } }
        assertTrue(top("one") < top("two"))
        s = s.copy(servers = listOf(a, b, server("three", 250).copy(testedAt = then)), testing = Testing("real", 1, 3))
        compose.waitForIdle()
        assertTrue("a result goes above the ones still waiting", top("three") < top("one"))
        s = s.copy(servers = listOf(a, server("two", 50).copy(testedAt = then), s.servers[2]), testing = Testing("real", 2, 3))
        compose.waitForIdle()
        assertTrue("a faster one goes above it", top("two") < top("three"))
        row("three").performTouchInput { down(center) }
        s = s.copy(servers = listOf(server("one", 10).copy(testedAt = then), s.servers[1], s.servers[2]), testing = Testing("real", 3, 3))
        compose.waitForIdle()
        assertTrue("moved under a finger", top("two") < top("one"))
        row("three").performTouchInput { cancel() }
        compose.waitForIdle()
        assertTrue(top("one") < top("two"))
    }

    @Test fun `a tap connects, the arrow only opens`() {
        var connects = 0
        model.onConnect = { connects++ }
        val s = Snapshot(listOf(server("one", 100), server("two", 200)))
        app.tunray.android.engine.Engine.state.value = s
        compose.setContent { TunRayTheme(false) { Column { NotesHost(model.notes, true); ServersContent(model, s, Status.Off, Pick()) } } }
        arrow("two").performClick()
        compose.waitForIdle()
        assertEquals("opening it does not connect", 0, connects)
        compose.onNodeWithContentDescription("Test two").assertExists()
        row("two").performClick()
        assertEquals(Pick("A", "two"), Prefs.pick.value)
        assertEquals(1, connects)
        assertEquals(Tab.Home, model.tab)
    }

    @Test
    @Config(qualifiers = "w1280dp-h800dp-land-xhdpi")
    fun `beside its details a tap only shows a server`() {
        var connects = 0
        model.onConnect = { connects++ }
        val s = Snapshot(listOf(server("one", 100), server("two", 200)), conn = Conn(Phase.On, "one"))
        Engine.state.value = s
        compose.setContent { TunRayTheme(false) { ServersContent(model, s, Status.On, Pick("A", "one"), wide = true) } }
        compose.onAllNodesWithText("two")[0].performClick()
        compose.waitForIdle()
        assertEquals(0, connects)
        assertEquals(2, compose.onAllNodesWithText("two").fetchSemanticsNodes().size)
    }

    @Test fun `a tap on the server in use keeps the connection`() {
        var connects = 0
        model.onConnect = { connects++ }
        val s = Snapshot(listOf(server("one", 100), server("two", 200)), conn = Conn(Phase.On, "one"))
        Engine.state.value = s
        model.use(Pick("A", "one"))
        assertEquals(0, connects)
        model.use(Pick("A", "two"))
        assertEquals(1, connects)
    }

    @Test fun `a speed test of many servers says what it costs first`() {
        val s = Snapshot((1..8).map { server("s$it", it * 100) })
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.Frame(model) { ServersContent(model, s, Status.Off, Pick()) } } }
        compose.onNodeWithContentDescription("Test speed").performClick()
        compose.onNodeWithText(t("Fastest {n}, up to {mb} MB", "n" to 5, "mb" to 50)).assertExists()
        compose.onNodeWithText(t("All {n}, up to {mb} MB", "n" to 8, "mb" to 80)).assertExists()
    }

    @Test fun `a filtered network offers the way past it`() {
        Engine.settings.value = kotlinx.serialization.json.JsonObject(mapOf("try_splits" to kotlinx.serialization.json.JsonPrimitive(false)))
        model.problem = explain(app.tunray.android.engine.Notice(kind = "connect_failed", server = "one", diagnosis = "filtered"))
        val s = Snapshot(listOf(server("one", 100)))
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.HomeContent(model, false, app.tunray.android.ui.HomeState(s, Status.Off, app.tunray.android.vpn.Link.Wifi)) } }
        compose.onNodeWithText(t("Get past the filter")).assertExists()
        compose.onNode(androidx.compose.ui.test.hasText(t("Connect again")) or androidx.compose.ui.test.hasContentDescription(t("Connect again"))).assertExists()
    }

    @Test fun `ways past the filter that failed are not offered again`() {
        Engine.settings.value = kotlinx.serialization.json.JsonObject(mapOf("try_splits" to kotlinx.serialization.json.JsonPrimitive(false)))
        model.problem = explain(app.tunray.android.engine.Notice(kind = "connect_failed", server = "one", diagnosis = "name_blocked", triedWays = true))
        val s = Snapshot(listOf(server("one", 100)))
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.HomeContent(model, false, app.tunray.android.ui.HomeState(s, Status.Off, app.tunray.android.vpn.Link.Wifi)) } }
        compose.onNodeWithText(t("Get past the filter")).assertDoesNotExist()
        compose.onNodeWithText(triedAll(), substring = true).assertExists()
        compose.onNodeWithContentDescription(t("Choose another server")).assertExists()
    }

    @Test fun `trying ways past a filter is said and can be cancelled`() {
        var ended = 0
        model.onDisconnect = { ended++ }
        val s = Snapshot(listOf(server("one", 100)), conn = Conn(Phase.Connecting, targetId = "one", stage = app.tunray.android.engine.Stage("past_filter")))
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.HomeContent(model, false, app.tunray.android.ui.HomeState(s, Status.Connecting, app.tunray.android.vpn.Link.Wifi)) } }
        compose.onNodeWithText(t("Trying ways past a filter…"), substring = true).assertExists()
        compose.onNodeWithText(t("Cancel")).performClick()
        assertEquals(1, ended)
    }

    @Test fun `an open server is tested where it stands`() {
        Engine.asked = emptyMap()
        var s by mutableStateOf(Snapshot(listOf(server("one", 100), server("two", 200), server("three", null))))
        compose.setContent { TunRayTheme(false) { ServersContent(model, s, Status.Off, Pick()) } }
        arrow("one").performClick()
        compose.waitForIdle()
        val before = top("one")
        compose.onNodeWithContentDescription("Test one").performClick()
        assertEquals(setOf("one"), Engine.asked["real"]?.keys)
        assertEquals("it doesn't connect", null, Prefs.pick.value.server)
        s = s.copy(testing = Testing("real", 0, 1))
        compose.mainClock.autoAdvance = false
        compose.mainClock.advanceTimeBy(500)
        compose.onNodeWithText("Testing 0 of 1").assertDoesNotExist()
        s = s.copy(servers = s.servers.map { if (it.id == "one") it.copy(real = Outcome("ok", 900), testedAt = System.currentTimeMillis() + 1000) else it }, testing = null)
        compose.mainClock.advanceTimeBy(1000)
        assertEquals("it stays until it has been read", before, top("one"))
        compose.mainClock.advanceTimeBy(5000)
        assertTrue("then it takes its place", top("one") > top("two"))
    }

    @Test fun `a group is tested from its tab`() {
        Engine.asked = emptyMap()
        val s = Snapshot(listOf(server("one", 100), server("two", null), server("three", 30, "B")))
        compose.setContent { TunRayTheme(false) { ServersContent(model, s, Status.Off, Pick()) } }
        compose.onNode(hasText("A") and hasClickAction()).performClick()
        compose.waitForIdle()
        compose.onNodeWithContentDescription("Test this group").performClick()
        assertEquals(setOf("one", "two"), Engine.asked["real"]?.keys)
    }

    @Test fun `the fastest is looked for in every group once a server is picked`() {
        Engine.settings.value = kotlinx.serialization.json.JsonObject(emptyMap())
        Prefs.set(Pick("a", "one"))
        val s = Snapshot(listOf(server("one", 300, "a"), server("two", 90, "b")))
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.HomeContent(model, false, app.tunray.android.ui.HomeState(s, Status.Off, app.tunray.android.vpn.Link.Wifi)) } }
        compose.onNodeWithContentDescription("Fastest server", substring = true).performClick()
        assertEquals(Pick(), Prefs.pick.value)
    }

    @Test fun `filters count and show their servers`() {
        val s = Snapshot(listOf(server("one", 100), server("two", -1), server("three", null)))
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.Frame(model) { ServersContent(model, s, Status.Off, Pick()) } } }
        compose.onNodeWithContentDescription("Sort", substring = true).performClick()
        compose.onNodeWithText("No answer  ", substring = true).performClick()
        compose.waitForIdle()
        row("two").assertExists()
        row("one").assertDoesNotExist()
        compose.onNodeWithText("Remove", substring = true).assertIsDisplayed()
    }

    @Test fun `another order starts at the top`() {
        val s = Snapshot((1..60).map { server("s%02d".format(it), it * 10) })
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.Frame(model) { ServersContent(model, s, Status.Off, Pick()) } } }
        compose.onNode(hasScrollToIndexAction()).performScrollToIndex(50)
        row("s01").assertDoesNotExist()
        compose.onNode(hasScrollToIndexAction()).performScrollToIndex(1)
        compose.onNodeWithContentDescription("Sort", substring = true).performClick()
        compose.onNodeWithText("By name").performClick()
        row("s01").assertIsDisplayed()
    }

    @Test fun `search finds by group and closes`() {
        val s = Snapshot(listOf(server("one", 100), server("two", 200, "Beta")))
        compose.setContent { TunRayTheme(false) { ServersContent(model, s, Status.Off, Pick()) } }
        compose.onNodeWithContentDescription("Search servers").performClick()
        compose.waitForIdle()
        compose.onNodeWithContentDescription("Search servers").performTextInput("bet")
        compose.onNodeWithText("two").assertExists()
        compose.onNodeWithText("one").assertDoesNotExist()
        compose.onNodeWithContentDescription("Close search").performClick()
        row("one").assertExists()
    }

    @Test fun `a message shows on the open sheet`() {
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.Frame(model) { Sheet({}, "Menu") } } }
        model.say("Renamed")
        compose.waitForIdle()
        compose.onNodeWithText("Renamed").assertExists()
    }

    @Test fun `back twice at once closes one page and no more`() {
        model.open(Tab.Settings)
        model.pages += Page.Logs
        model.back()
        model.back()
        assertEquals(Tab.Settings, model.tab)
        assertTrue(model.pages.isEmpty())
    }

    @Test fun `WARP asks how before it does anything`() {
        compose.setContent { TunRayTheme(false) { app.tunray.android.ui.Frame(model) { if (model.adding) app.tunray.android.ui.AddSheet(model) } } }
        model.findWarp()
        compose.waitForIdle()
        compose.onNodeWithContentDescription("Scan automatically").assertExists()
        compose.onNodeWithContentDescription(t("Set it up by hand")).performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.OnClick)
        compose.waitForIdle()
        compose.onNodeWithText(t("Set up WARP by hand")).assertExists()
    }

    @Test fun `a new activity finds the open sheet and the offer`() {
        val saved = Bundle()
        model.adding = true
        model.offer = "vless://x"
        model.save(saved)
        val next = AppModel().apply { restore(saved) }
        assertTrue(next.adding)
        assertEquals("vless://x", next.offer)
    }

    @Test fun `copied links are marked secret`() {
        copy(context, "vless://x", secret = true)
        val clip = context.getSystemService(ClipboardManager::class.java).primaryClip!!
        assertTrue(clip.description.extras.getBoolean("android.content.extra.IS_SENSITIVE"))
    }
}
