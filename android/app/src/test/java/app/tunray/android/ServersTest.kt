// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.content.ClipboardManager
import android.content.Context
import android.os.Bundle
import androidx.compose.material3.SnackbarHost
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ApplicationProvider
import app.tunray.android.engine.Outcome
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Testing
import app.tunray.android.ui.AppModel
import app.tunray.android.ui.Page
import app.tunray.android.ui.ServersContent
import app.tunray.android.ui.Sheet
import app.tunray.android.ui.Tab
import app.tunray.android.ui.TunRayTheme
import app.tunray.android.ui.LocalMessages
import app.tunray.android.ui.copy
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.CompositionLocalProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** What the server list does, apart from how it looks. */
@RunWith(RobolectricTestRunner::class)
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
    }

    private fun server(id: String, ms: Int?, group: String = "A") =
        Server(id, id, group, "VLESS", real = if (ms == null) null else if (ms < 0) Outcome("failed") else Outcome("ok", ms), testedAt = 1)

    private fun top(name: String) = compose.onNodeWithText(name).getUnclippedBoundsInRoot().top

    @Test fun `rows stay where they are until the test is over`() {
        var s by mutableStateOf(Snapshot(listOf(server("one", 100), server("two", 200)), testing = Testing("real", 0, 2)))
        compose.setContent { TunRayTheme(false) { ServersContent(model, s, Status.Off, Pick()) } }
        assertTrue(top("one") < top("two"))
        s = s.copy(servers = listOf(server("one", 900), server("two", 50)), testing = Testing("real", 2, 2))
        compose.waitForIdle()
        assertTrue("moved during the test", top("one") < top("two"))
        s = s.copy(testing = null)
        compose.waitForIdle()
        assertTrue("not sorted after it", top("two") < top("one"))
    }

    @Test fun `a pick while off offers to connect`() {
        var connects = 0
        model.onConnect = { connects++ }
        val s = Snapshot(listOf(server("one", 100), server("two", 200)))
        app.tunray.android.engine.Engine.state.value = s
        compose.setContent { TunRayTheme(false) { Column { SnackbarHost(model.snackbar); ServersContent(model, s, Status.Off, Pick()) } } }
        compose.onNodeWithText("two").performClick()
        assertEquals(Pick("A", "two"), Prefs.pick.value)
        assertEquals(0, connects)
        compose.onNodeWithText("Connect").performClick()
        compose.waitForIdle()
        assertEquals(1, connects)
    }

    @Test fun `filters count and show their servers`() {
        val s = Snapshot(listOf(server("one", 100), server("two", -1), server("three", null)))
        compose.setContent { TunRayTheme(false) { ServersContent(model, s, Status.Off, Pick()) } }
        compose.onNodeWithText("Failed").performClick()
        compose.onNodeWithText("two").assertExists()
        compose.onNodeWithText("one").assertDoesNotExist()
        compose.onNodeWithText("Remove", substring = true).assertIsDisplayed()
    }

    @Test fun `another order starts at the top`() {
        val s = Snapshot((1..60).map { server("s%02d".format(it), it * 10) })
        compose.setContent { TunRayTheme(false) { ServersContent(model, s, Status.Off, Pick()) } }
        compose.onNode(hasScrollToIndexAction()).performScrollToIndex(50)
        compose.onNodeWithText("s01").assertDoesNotExist()
        compose.onNodeWithContentDescription("Sort", substring = true).performClick()
        compose.onNodeWithText("Name").performClick()
        compose.onNodeWithText("s01").assertIsDisplayed()
    }

    @Test fun `search finds by group and closes`() {
        val s = Snapshot(listOf(server("one", 100), server("two", 200, "Beta")))
        compose.setContent { TunRayTheme(false) { ServersContent(model, s, Status.Off, Pick()) } }
        compose.onNodeWithContentDescription("Search servers").performClick()
        compose.onNodeWithContentDescription("Search servers").performTextInput("bet")
        compose.onNodeWithText("two").assertExists()
        compose.onNodeWithText("one").assertDoesNotExist()
        compose.onNodeWithContentDescription("Close search").performClick()
        compose.onNodeWithText("one").assertExists()
    }

    @Test fun `a message shows on the open sheet`() {
        compose.setContent { TunRayTheme(false) { CompositionLocalProvider(LocalMessages provides model.snackbar) { Sheet({}, "Menu") {} } } }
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
