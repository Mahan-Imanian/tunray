// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.test.performClick
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import app.tunray.android.engine.Activity
import app.tunray.android.engine.CleanIp
import app.tunray.android.engine.Conn
import app.tunray.android.engine.Core
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Exit
import app.tunray.android.engine.Health
import app.tunray.android.engine.LogLine
import app.tunray.android.engine.Outcome
import app.tunray.android.engine.Phase
import app.tunray.android.engine.Preset
import app.tunray.android.engine.Routing
import app.tunray.android.engine.Rule
import app.tunray.android.engine.Server
import app.tunray.android.engine.ServiceCheck
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Speeds
import app.tunray.android.engine.Sub
import app.tunray.android.engine.SubInfo
import app.tunray.android.engine.Testing
import app.tunray.android.engine.Totals
import app.tunray.android.engine.WarpLane
import app.tunray.android.engine.WarpScan
import app.tunray.android.ui.ActivityContent
import app.tunray.android.ui.AddSheet
import app.tunray.android.ui.AppInfo
import app.tunray.android.ui.AppModel
import app.tunray.android.ui.AppsContent
import app.tunray.android.ui.Confirm
import app.tunray.android.ui.ExplainVpn
import app.tunray.android.ui.Frame
import app.tunray.android.ui.GroupSheet
import app.tunray.android.ui.HomeContent
import app.tunray.android.ui.HomeState
import app.tunray.android.ui.LogsContent
import app.tunray.android.ui.OwnSettings
import app.tunray.android.ui.PickSheet
import app.tunray.android.ui.RuleSheet
import app.tunray.android.ui.RulesContent
import app.tunray.android.ui.ServerSheet
import app.tunray.android.ui.ServersContent
import app.tunray.android.ui.SettingsContent
import app.tunray.android.ui.Sheet
import app.tunray.android.ui.SubOptions
import app.tunray.android.ui.Tab
import app.tunray.android.ui.TunRayTheme
import app.tunray.android.ui.Panel
import app.tunray.android.ui.UpdateRows
import app.tunray.android.ui.WarpButton
import app.tunray.android.ui.oneColumn
import app.tunray.android.vpn.Link
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.captureRoboImage
import com.github.takahirom.roborazzi.captureScreenRoboImage
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule as TestRule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import androidx.compose.ui.Modifier

/** Renders every screen in four languages, two themes and three sizes, with made-up servers. */
@RunWith(ParameterizedRobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = android.app.Application::class)
class ScreensTest(private val name: String, private val size: String, private val lang: Lang, private val dark: Boolean) {
    @get:TestRule
    val compose = createComposeRule()
    private val model = AppModel()

    @Before
    fun setUp() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        RuntimeEnvironment.setQualifiers(size)
        RuntimeEnvironment.setFontScale(if ("large" in name) 2f else 1f)
        Prefs.load(context)
        I18n.use(context, lang)
        // A still picture has no moving line.
        Prefs.setReduceMotion(true)
        app.tunray.android.ui.World.load(context.assets)
        app.tunray.android.ui.MapArt.painter = kotlin.coroutines.EmptyCoroutineContext
    }

    private fun shot(screen: String, content: @Composable (Boolean) -> Unit) {
        compose.setContent { TunRayTheme(dark) { Frame(model) { wide -> androidx.compose.foundation.layout.Box(androidx.compose.ui.Modifier.oneColumn(wide, model.tab.name)) { content(wide) } } } }
        compose.onRoot().captureRoboImage("build/screens/$name-$screen.png")
        check(screen)
    }

    /** Every control needs a name for a screen reader and room for a finger. Cut texts go to a list for a person to judge. */
    private fun check(screen: String) {
        val isControl = SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick)
        val least = with(compose.density) { 47.5.dp.toPx() }
        val bad = compose.onAllNodes(isControl).fetchSemanticsNodes().mapNotNull { n ->
            val said = n.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty() + n.config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text } + listOfNotNull(n.config.getOrNull(SemanticsProperties.EditableText)?.text, n.config.getOrNull(SemanticsProperties.PaneTitle))
            val at = n.touchBoundsInRoot
            // What a scroll cuts off is reached by scrolling on.
            val whole = n.boundsInRoot.height >= n.size.height && n.boundsInRoot.width >= n.size.width
            when {
                said.all { it.isBlank() } && SemanticsActions.SetText !in n.config -> "no name at $at"
                whole && (at.width < least || at.height < least) -> "too small: $said $at"
                else -> null
            }
        }
        val cut = compose.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsActions.GetTextLayoutResult), useUnmergedTree = true).fetchSemanticsNodes().mapNotNull { n ->
            val out = mutableListOf<TextLayoutResult>()
            n.config[SemanticsActions.GetTextLayoutResult].action?.invoke(out)
            out.firstOrNull()?.takeIf { l -> l.multiParagraph.didExceedMaxLines || (0 until l.lineCount).any(l::isLineEllipsized) }?.layoutInput?.text?.text
        }
        val short = compose.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsActions.GetTextLayoutResult), useUnmergedTree = true).fetchSemanticsNodes().mapNotNull { n ->
            val out = mutableListOf<TextLayoutResult>()
            n.config[SemanticsActions.GetTextLayoutResult].action?.invoke(out)
            out.firstOrNull()?.takeIf { l -> l.lineCount > 1 && (l.getLineRight(l.lineCount - 1) - l.getLineLeft(l.lineCount - 1)) < .35f * (0 until l.lineCount).maxOf { l.getLineRight(it) - l.getLineLeft(it) } }?.layoutInput?.text?.text
        }
        if (short.isNotEmpty()) java.io.File("build/screens/short.txt").appendText(short.joinToString("") { "$name-$screen: $it\n" })
        if (cut.isNotEmpty()) java.io.File("build/screens/cut.txt").appendText(cut.joinToString("") { "$name-$screen: $it\n" })
        assertEquals("$name-$screen", emptyList<String>(), bad)
    }

    @Test fun homeEmpty() = shot("home-empty") { HomeContent(model, it, HomeState(Snapshot(), Status.Off, Link.Wifi, home = "IR")) }

    @Test fun homeOff() = shot("home-off") { HomeContent(model, it, HomeState(demo, Status.Off, Link.Wifi, home = "IR")) }

    @Test fun homeOn() = shot("home-on") {
        val conn = Conn(Phase.On, "1", since = System.currentTimeMillis() - 4_325_000, verifiedMs = 143, traffic = Totals(48_200_000, 1_240_000_000), exit = Exit("203.0.113.24", "DE"))
        HomeContent(model, it, HomeState(demo.copy(conn = conn, health = listOf(Health(1, 143))), Status.On, Link.Cellular, home = "IR", speeds = Speeds(182_000, 3_420_000), trail = trail))
    }

    @Test fun homeSpeed() = shot("home-speed") {
        model.showSpeed(app.tunray.android.ui.SpeedNow("1", 5_550_000, System.currentTimeMillis() - 60_000))
        val conn = Conn(Phase.On, "1", since = System.currentTimeMillis() - 600_000, exit = Exit("203.0.113.24", "DE"))
        HomeContent(model, it, HomeState(demo.copy(conn = conn), Status.On, Link.Wifi, home = "IR", speeds = Speeds(40_000, 900_000)))
    }

    @Test fun homeConnecting() = shot("home-connecting") {
        HomeContent(model, it, HomeState(demo.copy(conn = Conn(Phase.Connecting, targetId = "2")), Status.Connecting, Link.Wifi, home = "IR"))
    }

    @Test fun homeTesting() = shot("home-testing") {
        HomeContent(model, it, HomeState(demo.copy(conn = Conn(Phase.Connecting), testing = Testing("real", 3, 5)), Status.Connecting, Link.Wifi, home = "IR", race = Race(3, 5, demo.servers.take(2), setOf("4"))))
    }

    @Test fun homeTestAll() = shot("home-test-all") {
        HomeContent(model, it, HomeState(demo.copy(conn = Conn(Phase.On, "1", traffic = Totals(1, 1)), testing = Testing("real", 4, 9)), Status.On, Link.Wifi, home = "IR"))
    }

    @Test fun homeReconnecting() = shot("home-reconnecting") {
        HomeContent(model, it, HomeState(demo.copy(conn = Conn(Phase.On, "1", traffic = Totals(1, 1)), health = listOf(Health(1))), Status.Reconnecting, Link.Wifi, home = "IR"))
    }

    @Test fun homeBlocked() = shot("home-blocked") {
        model.problem = Message(t("No server answered"), t("Your servers may be blocked on this network. Update the subscription, or try another group or network."))
        HomeContent(model, it, HomeState(demo, Status.Blocked, Link.Wifi, home = "IR"))
    }

    @Test fun homePastFilter() = shot("home-past-filter") {
        HomeContent(model, it, HomeState(demo.copy(conn = Conn(Phase.Connecting, targetId = "2", stage = app.tunray.android.engine.Stage("past_filter"))), Status.Connecting, Link.Wifi, home = "IR"))
    }

    @Test fun homeFilterTried() = shot("home-filter-tried") {
        model.problem = explain(app.tunray.android.engine.Notice(kind = "connect_failed", server = "Frankfurt 1", diagnosis = "name_blocked", triedWays = true))
        HomeContent(model, it, HomeState(demo, Status.Off, Link.Wifi, home = "IR"))
    }

    @Test fun homeFiltered() {
        Engine.settings.value = JsonObject(mapOf("try_splits" to JsonPrimitive(false)))
        shot("home-filtered") {
            model.problem = explain(app.tunray.android.engine.Notice(kind = "connect_failed", server = "Frankfurt 1", diagnosis = "filtered"))
            HomeContent(model, it, HomeState(demo, Status.Off, Link.Wifi, home = "IR"))
        }
        Engine.settings.value = JsonObject(emptyMap())
    }

    @Test fun advanced() {
        model.open(Tab.Settings)
        shot("advanced") { app.tunray.android.ui.AdvancedContent(model, JsonObject(mapOf("retest_minutes" to JsonPrimitive(15)))) }
    }

    @Test fun sheetSpeed() = sheet("sheet-speed") { app.tunray.android.ui.SpeedSheet((1..42).map { "$it" }, true, {}) {} }

    @Test fun serversSpeed() {
        model.open(Tab.Servers)
        Engine.asked = mapOf("speed" to listOf("1", "2", "3", "4", "8").associateWith { System.currentTimeMillis() })
        Engine.speedNow.value = app.tunray.android.engine.LiveSpeed("3", 3_900_000)
        val now = System.currentTimeMillis()
        val list = demo.servers.map { s -> when (s.id) { "1" -> s.copy(speedAt = now + 1); "2" -> s.copy(speedAt = now + 2); else -> s } }
        shot("servers-speed") { ServersContent(model, demo.copy(servers = list, testing = Testing("speed", 2, 5)), Status.Off, Pick("Alpha"), it) }
        Engine.speedNow.value = null
    }

    @Test fun serversOnePing() {
        model.open(Tab.Servers)
        Engine.asked = mapOf("real" to mapOf("1" to System.currentTimeMillis()))
        shot("servers-one-ping") { ServersContent(model, demo.copy(testing = Testing("real", 0, 1)), Status.Off, Pick("Alpha"), it) }
        Engine.asked = emptyMap()
    }

    @Test fun notes() {
        model.open(Tab.Servers)
        model.notes.show(app.tunray.android.ui.Note(t("You're on the fastest server"), tone = app.tunray.android.ui.Tone.Good, icon = R.drawable.ic_bars))
        shot("note") { ServersContent(model, demo, Status.Off, Pick("Alpha"), it) }
    }

    @Test fun noteOnPanel() = sheet("note-panel") {
        app.tunray.android.ui.WarpCountrySheet(model, demo.copy(homeCountry = "IR"), "NL") {}
        androidx.compose.runtime.LaunchedEffect(Unit) { model.notes.show(app.tunray.android.ui.Note(t("Backup saved"), tone = app.tunray.android.ui.Tone.Good)) }
    }

    @Test fun warpSheet() = sheet("sheet-server-warp") { ServerSheet(model, demo.servers.first { it.warp != null }, false) {} }

    @Test fun warpCountry() = sheet("warp-country") { app.tunray.android.ui.WarpCountrySheet(model, demo.copy(homeCountry = "IR"), "DE") {} }

    @Test fun noteUndo() {
        model.open(Tab.Rules)
        model.undoable(t("Rule removed")) {}
        shot("note-undo") { RulesContent(model, Routing(), presets, AppMode.All, 0) }
    }

    @Test fun noteFailed() {
        model.notes.show(app.tunray.android.ui.Note(t("No server answered"), t("Your servers may be blocked on this network. Update the subscription, or try another group or network."), app.tunray.android.ui.Tone.Bad))
        shot("note-failed") { HomeContent(model, it, HomeState(demo, Status.Off, Link.Wifi, home = "IR")) }
    }

    @Test fun subscriptions() {
        model.open(Tab.Settings)
        val more = Sub("s2", "Second provider", "https://sub.example.org/x", System.currentTimeMillis() - 86_400_000, count = 40, auto = false, entry = "6", filter = "DE|NL")
        shot("subscriptions") { app.tunray.android.ui.SubsContent(model, demo.copy(subs = listOf(demo.subs[0].copy(url = "https://panel.example.com/sub"), more))) }
    }

    @Test fun ports() {
        model.open(Tab.Settings)
        val s = JsonObject(mapOf("fixed_ports" to JsonPrimitive(true), "allow_lan" to JsonPrimitive(true)))
        shot("ports") { app.tunray.android.ui.PortsContent(model, s, Conn(Phase.On, "1", socks = "127.0.0.1:10880", http = "127.0.0.1:10881", auth = "user:made-up"), "192.0.2.8") }
    }

    @Test fun privacy() {
        model.open(Tab.Settings)
        shot("privacy") { app.tunray.android.ui.PrivacyScreen(model) }
    }

    @Test fun servers() {
        model.open(Tab.Servers)
        shot("servers") { ServersContent(model, demo.copy(conn = Conn(Phase.On, "1"), testing = Testing("real", 4, 9)), Status.On, Pick("Alpha"), it) }
    }

    @Test fun serversIdle() {
        model.open(Tab.Servers)
        shot("servers-idle") { ServersContent(model, demo, Status.Off, Pick("Alpha", "2"), it) }
    }

    @Test fun serversEmpty() {
        model.open(Tab.Servers)
        shot("servers-empty") { ServersContent(model, Snapshot(), Status.Off, Pick(), it) }
    }

    @Test fun rules() {
        model.open(Tab.Rules)
        shot("rules") { RulesContent(model, Routing(rules = listOf(Rule("1", "geosite:category-ir", "direct", preset = "iran"), Rule("2", "example.com", "proxy"), Rule("3", "ads.example.net", "block"))), presets, AppMode.Except, 4) }
    }

    @Test fun rulesOff() {
        model.open(Tab.Rules)
        shot("rules-off") { RulesContent(model, Routing(mode = "global"), presets, AppMode.All, 0) }
    }

    @Test fun warpScan() {
        val at = System.currentTimeMillis() - 5_400
        app.tunray.android.engine.Engine.warpTimes.value = WarpTimes(at, listOf(at, at + 1_200, 0, 0))
        sheet("warp-scan") {
            val lanes = listOf(
                WarpLane("wireguard", List(19) { it % 4 == 1 || it == 9 }, 96),
                WarpLane("http2", List(12) { it == 7 }, 188),
                WarpLane("http3", List(8) { false }),
            )
            Sheet({}, t("Free WARP from Cloudflare")) {
                WarpButton(model, Snapshot(warpScan = WarpScan("search", lanes = lanes, startedAt = at)), androidx.compose.ui.Modifier.padding(horizontal = 16.dp))
            }
        }
    }

    @Test fun warpConfirm() {
        val at = System.currentTimeMillis() - 11_000
        app.tunray.android.engine.Engine.warpTimes.value = WarpTimes(at, listOf(at, at + 1_200, at + 6_900, 0))
        sheet("warp-confirm") {
            val lanes = listOf(WarpLane("wireguard", List(19) { it % 4 == 1 }, 96), WarpLane("http2", List(12) { it == 7 }, 188), WarpLane("http3", List(8) { false }))
            Sheet({}, t("Free WARP from Cloudflare")) {
                WarpButton(model, Snapshot(warpScan = WarpScan("confirm", lanes = lanes, startedAt = at)), androidx.compose.ui.Modifier.padding(horizontal = 16.dp))
            }
        }
    }

    @Test fun warpFailed() = sheet("warp-failed") {
        app.tunray.android.ui.Sheet({}, t("Free WARP from Cloudflare")) {
            app.tunray.android.ui.WarpBoard(WarpScan("failed", lanes = listOf(WarpLane("wireguard", List(30) { false }), WarpLane("http2", List(30) { false }), WarpLane("http3", List(30) { false }))), androidx.compose.ui.Modifier.padding(horizontal = 16.dp))
        }
    }

    @Test fun warpDone() = sheet("warp-done") {
        val lanes = listOf(WarpLane("wireguard", List(19) { it % 4 == 1 }, 96), WarpLane("http2", List(12) { it == 7 }, 188), WarpLane("http3", List(8) { false }))
        Sheet({}, t("Free WARP from Cloudflare")) {
            app.tunray.android.ui.WarpBoard(WarpScan("done", lanes = lanes, startedAt = 1), androidx.compose.ui.Modifier.padding(horizontal = 16.dp), WarpTimes(1, listOf(1, 1_201, 6_901, 13_301), 18_401))
        }
    }

    @Test fun homeWarpRepair() {
        model.problem = Message("WARP didn't connect", "Nothing answered.")
        shot("home-warp-repair") { HomeContent(model, it, HomeState(demo.copy(warpScan = WarpScan("search", background = true, repair = "6", lanes = listOf(WarpLane("http2", List(5) { false })), startedAt = System.currentTimeMillis())), Status.Off, Link.Wifi, home = "IR")) }
    }

    @Test fun dialogRemove() = sheet("dialog-remove") { Confirm(t("Remove {name}?", "name" to "Alpha"), t("Its {n} servers go too.", "n" to 5), t("Remove"), {}) {} }

    @Test fun apps() {
        model.open(Tab.Rules)
        Prefs.set(AppMode.Except)
        Prefs.setApps(setOf("ir.example.bank"))
        shot("apps") { AppsContent(model, listOf(AppInfo("org.example.browser", "Browser", false, null), AppInfo("ir.example.bank", "همراه بانک نمونه", false, null), AppInfo("ir.example.taxi", "Taxi", false, null), AppInfo("org.example.chat", "Chat", false, null))) }
    }

    @Test fun settings() {
        model.open(Tab.Settings)
        shot("settings") { SettingsContent(model, JsonObject(mapOf("retest_minutes" to JsonPrimitive(15))), OwnSettings(onBoot = true), "26.12.31") }
    }

    @Test fun support() {
        model.open(Tab.Settings)
        compose.setContent { TunRayTheme(dark) { Frame(model) { wide -> androidx.compose.foundation.layout.Box(androidx.compose.ui.Modifier.oneColumn(wide, model.tab.name)) { SettingsContent(model, JsonObject(emptyMap()), OwnSettings(), "26.12.31") } } } }
        compose.onNodeWithContentDescription(t("Buy me a coffee")).performScrollTo()
        // The bar at the bottom lies over the page, so it has to go all the way, from above the bar.
        repeat(3) { compose.onRoot().performTouchInput { swipeUp(height * .7f, height * .2f) } }
        compose.waitForIdle()
        compose.onRoot().captureRoboImage("build/screens/$name-support.png")
        check("support")
    }

    @Test fun update() {
        model.open(Tab.Settings)
        val states = listOf(Update.Idle, Update.None, Update.Out("0.4.0", 79_254_971), Update.Downloading("0.4.0", 31_000_000, 79_254_971), Update.Ready("0.4.0"), Update.Failed(t("Couldn't reach GitHub. Check your connection and try again.")))
        shot("update") {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp), Arrangement.spacedBy(12.dp)) { for (s in states) Panel { UpdateRows(model, s, true) } }
        }
    }

    @Test fun updateReady() {
        model.notes.show(app.tunray.android.ui.Note(t("TunRay {v} is ready", "v" to "0.4.0"), act = t("Install")) {})
        shot("note-update") { HomeContent(model, it, HomeState(demo, Status.Off, Link.Wifi, home = "IR")) }
    }

    @Test fun logs() {
        model.open(Tab.Settings)
        shot("logs") { LogsContent(model, listOf(LogLine(1_800_000_000_000, "info", "tunray", "Connected to the server"), LogLine(1_800_000_004_000, "warning", "xray", "a connection timed out"), LogLine(1_800_000_009_000, "error", "tunray", "The server didn't answer"))) }
    }

    @Test fun activity() {
        model.open(Tab.Settings)
        shot("activity") { ActivityContent(model, listOf(Activity("www.example.com", 443, "proxy", 18), Activity("bank.example.ir", 443, "direct", 3), Activity("ads.example.net", 443, "block", 41))) }
    }

    @OptIn(ExperimentalRoborazziApi::class)
    private fun sheet(screen: String, content: @Composable () -> Unit) {
        compose.setContent { TunRayTheme(dark) { Frame(model) { content() } } }
        compose.waitForIdle()
        captureScreenRoboImage("build/screens/$name-$screen.png")
        check(screen)
    }

    @Test fun sheetAdd() = sheet("sheet-add") { AddSheet(model) }
    @Test fun sheetWarp() = sheet("sheet-warp") { AddSheet(model.also { it.findWarp() }) }

    @Test fun sheetServerDecoy() = sheet("sheet-server-decoy") { ServerSheet(model, demo.servers[2], false) {} }
    private val entered = demo.servers.first { s -> demo.subs.none { it.name == s.group } && s.warp == null && !s.vpnOnly }.let { it.copy(id = "mine", entry = app.tunray.android.engine.Entry(demo.servers.first { s -> s.id != it.id && !s.vpnOnly }.id), throughEntry = true) }
    @Test fun sheetServerEntry() = sheet("sheet-server-entry") { app.tunray.android.ui.ServerEntrySheet(model, entered) {} }
    @Test fun sheetServerThrough() = sheet("sheet-server-through") { ServerSheet(model, entered, false) {} }
    @Test fun sheetServer() = sheet("sheet-server") { ServerSheet(model, demo.servers[0], false) {} }

    @Test fun sheetConfirm() = sheet("sheet-confirm") { app.tunray.android.ui.Confirm(t("Remove {name}?", "name" to "Frankfurt 1"), t("You're connected to it, so this also disconnects you."), t("Remove"), {}) {} }
    @Test fun sheetRename() = sheet("sheet-rename") { app.tunray.android.ui.AskText(t("Rename"), "Frankfurt 1", {}) {} }
    @Test fun sheetLink() = sheet("sheet-link") { app.tunray.android.ui.AskText(t("Edit link"), "vless://11111111-1111-1111-1111-111111111111@example.com:443?security=reality&type=tcp#Frankfurt%201", {}, link = true) {} }
    @Test fun sheetNumber() = sheet("sheet-number") { app.tunray.android.ui.AskNumber(t("Speed test time limit"), 10, 5..30, {}) {} }
    @Test fun sheetQr() = sheet("sheet-qr") { app.tunray.android.ui.QrDialog("Frankfurt 1", "vless://11111111-1111-1111-1111-111111111111@example.com:443#Frankfurt", {}) }
    @Test fun sheetExplain() = sheet("sheet-explain") { app.tunray.android.ui.ExplainVpn({}) {} }

    @Test fun sheetGroup() = sheet("sheet-group") { GroupSheet(model, groupsOf(demo)[0]) {} }

    @Test fun sheetOptions() {
        Engine.state.value = demo
        sheet("sheet-options") { SubOptions(model, demo.subs[0].copy(entry = demo.servers.last().id)) {} }
    }

    @Test fun sheetPick() = sheet("sheet-pick") {
        PickSheet(t("Default TLS fingerprint"), t("Which browser TunRay looks like to TLS servers. Used only when a link doesn't say. No disguise is the easiest to spot."), listOf("" to t("Xray default"), "chrome" to "Chrome", "firefox" to "Firefox", "random" to t("Random"), "unsafe" to t("No disguise")), "", {}) {}
    }

    @Test fun sheetRule() = sheet("sheet-rule") { RuleSheet(Rule("2", "example.com", "proxy"), {}, {}) {} }

    @Test fun sheetWarpByHand() = sheet("sheet-warp-by-hand") { app.tunray.android.ui.WarpByHand(model, null) {} }

    @Test fun sheetSplit() = sheet("sheet-split") { app.tunray.android.ui.SplitSheet(Triple("tlshello", "100-200", "20-10"), {}) {} }

    @Test fun switching() {
        model.open(Tab.Settings)
        val rules = kotlinx.serialization.json.Json.parseToJsonElement("""{"switching":{"groups":"any","group_list":[],"countries":"only","country_list":["DE","NL","FI"],"avoid":["RU","CN"],"avoid_home":true,"home":null}}""") as JsonObject
        shot("switching") { app.tunray.android.ui.SwitchingContent(model, rules, demo.copy(homeCountry = "IR")) }
    }

    @Test fun sheetServices() = sheet("sheet-services") {
        app.tunray.android.ui.Sheet({}, "Check services") { app.tunray.android.ui.ServicesFound(listOf(ServiceCheck("telegram", "opens", 212), ServiceCheck("youtube", "opens", 340), ServiceCheck("instagram", "fails"), ServiceCheck("chatgpt", "refused")), null) }
    }

    @Test fun sheetCleanIp() = sheet("sheet-clean-ip") {
        app.tunray.android.ui.Sheet({}, "Clean address") { app.tunray.android.ui.CleanFound(listOf(CleanIp("203.0.113.7", 148), CleanIp("203.0.113.90", 171), CleanIp("203.0.113.21", 260)), null, "203.0.113.90") {} }
    }

    @Test fun connection() {
        model.open(Tab.Settings)
        val now = System.currentTimeMillis()
        val conn = Conn(Phase.On, "1", since = now - 4_325_000, traffic = Totals(48_200_000, 1_240_000_000), exit = Exit("203.0.113.24", "DE"))
        val health = listOf(143, 150, 139, null, 210, 160, 148).mapIndexed { i, ms -> Health(now - (7 - i) * 60_000L, ms) }
        shot("connection") { app.tunray.android.ui.ConnectionContent(model, demo.copy(conn = conn, health = health), listOf(Activity("www.example.com", 443, "proxy", 18), Activity("bank.example.ir", 443, "direct", 3))) }
    }

    @Test fun dialogVpn() = sheet("dialog-vpn") { ExplainVpn({}) {} }

    @Test fun connectButtonConnects() {
        var connects = 0
        model.onConnect = { connects++ }
        app.tunray.android.engine.Engine.state.value = demo
        compose.setContent { TunRayTheme(dark) { HomeContent(model, false, HomeState(demo, Status.Off, Link.Wifi)) } }
        compose.onNodeWithText(t("Connect")).performClick()
        assertEquals(1, connects)
    }

    @Test fun everyWayOutOfAFailureIsInSight() {
        model.problem = Message(t("No server answered"), t("Your servers may be blocked on this network. Update the subscription, or try another group or network."))
        app.tunray.android.engine.Engine.state.value = demo
        compose.setContent { TunRayTheme(dark) { Frame(model) { HomeContent(model, it, HomeState(demo, Status.Blocked, Link.Wifi)) } } }
        for (words in listOf("Update your subscriptions", "Choose another server", "Find a WARP connection", "Connect again", "Disconnect and let traffic out")) {
            val said = t(words)
            compose.onNode(androidx.compose.ui.test.hasText(said) or androidx.compose.ui.test.hasContentDescription(said)).assertIsDisplayed()
        }
    }

    @Test fun onlyTheStateIsAnnounced() {
        val conn = Conn(Phase.On, "1", since = System.currentTimeMillis() - 600_000)
        compose.setContent { TunRayTheme(dark) { HomeContent(model, false, HomeState(demo.copy(conn = conn), Status.On, Link.Wifi)) } }
        val live = compose.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.LiveRegion), useUnmergedTree = true).fetchSemanticsNodes()
        val said = live.flatMap { n -> (n.children + n).flatMap { it.config.getOrNull(SemanticsProperties.Text).orEmpty() } }.map { it.text }
        assertEquals(listOf(t("Connected")), said)
    }

    @Test fun waitingNamesTheChosenServer() {
        Prefs.set(Pick("Alpha", "2"))
        compose.setContent { TunRayTheme(dark) { HomeContent(model, false, HomeState(demo.copy(conn = Conn(Phase.Connecting)), Status.Connecting, Link.None)) } }
        compose.onNodeWithText("Amsterdam").assertExists()
        compose.onNodeWithText(t("Fastest server")).assertDoesNotExist()
        Prefs.set(Pick())
    }

    @Test fun chipConnectsThroughItsServer() {
        var connects = 0
        model.onConnect = { connects++ }
        // Without the two fastest, so the map is around Germany.
        val near = demo.copy(servers = demo.servers.filter { it.id != "9" && it.warp == null })
        app.tunray.android.engine.Engine.state.value = near
        compose.setContent { TunRayTheme(dark) { HomeContent(model, false, HomeState(near, Status.Off, Link.Wifi)) } }
        // As a card, or on a phone on its side only as a pin on the map.
        compose.onAllNodes(androidx.compose.ui.test.hasText("Frankfurt 1") or androidx.compose.ui.test.hasContentDescription("Frankfurt 1", substring = true)).onFirst().performClick()
        assertEquals(1, connects)
        assertEquals(Pick("Alpha", "1"), Prefs.pick.value)
        Prefs.set(Pick())
    }

    companion object {
        private const val PHONE = "w360dp-h740dp-port-xhdpi"
        private const val SMALL = "w320dp-h568dp-port-xhdpi"
        private const val TABLET = "w1024dp-h768dp-land-hdpi"

        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun sets() = listOf<Array<Any>>(
            arrayOf<Any>("phone-en-light", PHONE, Lang.En, false),
            arrayOf<Any>("phone-en-dark", PHONE, Lang.En, true),
            arrayOf<Any>("tall-en-dark", "w412dp-h892dp-port-xhdpi", Lang.En, true),
            arrayOf<Any>("tall-fa-light", "w412dp-h892dp-port-xhdpi", Lang.Fa, false),
            arrayOf<Any>("phone-fa-dark", PHONE, Lang.Fa, true),
            arrayOf<Any>("phone-fa-light", PHONE, Lang.Fa, false),
            arrayOf<Any>("small-ru-light", SMALL, Lang.Ru, false),
            arrayOf<Any>("phone-zh-light", PHONE, Lang.Zh, false),
            arrayOf<Any>("large-en-light", PHONE, Lang.En, false),
            arrayOf<Any>("large-fa-dark", PHONE, Lang.Fa, true),
            arrayOf<Any>("land-en-light", "w740dp-h360dp-land-xhdpi", Lang.En, false),
            arrayOf<Any>("land-fa-dark", "w740dp-h360dp-land-xhdpi", Lang.Fa, true),
            arrayOf<Any>("land-large-en-light", "w740dp-h360dp-land-xhdpi", Lang.En, false),
            arrayOf<Any>("mid-en-light", "w800dp-h1280dp-port-xhdpi", Lang.En, false),
            arrayOf<Any>("tablet-en-light", TABLET, Lang.En, false),
            arrayOf<Any>("tablet-fa-dark", TABLET, Lang.Fa, true),
        )

        private fun server(id: String, name: String, group: String, ms: Int?, protocol: String = "VLESS", security: String = "REALITY", transport: String = "TCP") =
            Server(id, name, group, protocol, transport, security, real = if (ms == null) null else if (ms < 0) Outcome("failed", reason = "timeout") else Outcome("ok", ms), testedAt = if (ms == null) null else System.currentTimeMillis())

        private val trail = List(24) { Speeds(120_000L + 9_000 * (it * 5 % 7), 1_900_000L + 260_000 * (it * 3 % 8)) }

        private val demo = Snapshot(
            servers = listOf(
                server("1", "🇩🇪 Frankfurt 1", "Alpha", 143).copy(speed = Outcome("ok", bytesPerSec = 5_300_000), speedAt = System.currentTimeMillis() - 600_000, port = 443), server("2", "🇳🇱 Amsterdam", "Alpha", 212).copy(speed = Outcome("ok", bytesPerSec = 2_100_000)), server("3", "🇫🇮 Helsinki with a name that does not fit on one line", "Alpha", 980, "Trojan", "TLS", "WS").copy(split = "decoy"),
                server("4", "🇹🇷 Istanbul", "Alpha", -1), server("5", "سرور تهران", "Alpha", null),
                server("6", "WARP", "WARP", 96, "WireGuard", "", "").copy(warp = kotlinx.serialization.json.JsonObject(emptyMap()), near = "IR"), server("7", "Home", "", 2400, "VMess", "", "gRPC"), server("8", "Sweden 04", "Alpha", null), server("9", "🇮🇷 Tehran 2", "Alpha", 61),
            ),
            subs = listOf(Sub("s", "Alpha", updatedAt = System.currentTimeMillis() - 2 * 3_600_000, count = 5, info = SubInfo(2_000_000_000, 38_000_000_000, 100_000_000_000, System.currentTimeMillis() / 1000 + 12 * 86_400 + 60))),
            core = Core("26.12.31"),
        )

        private val presets = listOf(
            Preset("iran", "Iranian sites go direct", "Sites ending in .ir, and large Iranian sites on other domains such as Digikala and Aparat, skip the proxy, so local banking, shopping and government sites work.", listOf("geosite:category-ir", "geoip:ir"), "direct"),
            Preset("russia", "Russian sites go direct", "Sites ending in .ru and .рф skip the proxy.", listOf("domain:ru"), "direct"),
            Preset("ads", "Block common ad and tracking hosts", "A short built-in list of the largest ad and tracking networks.", listOf("geosite:category-ads-all"), "block"),
        )
    }
}
