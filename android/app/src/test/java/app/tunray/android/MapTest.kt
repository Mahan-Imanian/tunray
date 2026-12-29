// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.content.Context
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.test.core.app.ApplicationProvider
import app.tunray.android.engine.Outcome
import app.tunray.android.engine.Server
import app.tunray.android.engine.Sub
import app.tunray.android.engine.SubInfo
import app.tunray.android.ui.World
import app.tunray.android.ui.PILLS
import app.tunray.android.ui.box
import app.tunray.android.ui.frame
import app.tunray.android.ui.nameSpots
import app.tunray.android.ui.spotsOf
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = android.app.Application::class)
class MapTest {
    private val assets = ApplicationProvider.getApplicationContext<Context>().assets
    private val map by lazy { World.read(assets.open("world.bin").use { it.readBytes() }) }
    private val phone = Rect(8f, 56f, 352f, 220f)

    private fun at(id: String, flag: String, ms: Int?) = Server(id, "$flag Server $id", "a", "VLESS", "TCP", "REALITY", real = ms?.let { if (it < 0) Outcome("failed") else Outcome("ok", it) })

    @Test
    fun `every large country is on the map with a flag`() {
        for (code in listOf("DE", "NL", "FI", "SE", "FR", "GB", "TR", "IR", "RU", "CN", "US", "CA", "SG", "HK", "JP", "AE", "AU", "BR", "IN", "ZA")) {
            assertNotNull(code, map[code])
            assets.open("flags/${code.lowercase()}.webp").close()
            assets.open("coins/${code.lowercase()}.webp").close()
        }
    }

    @Test
    fun `no country is drawn right across the world`() {
        // The date line cuts Russia and Fiji, whose shapes go on past the edge instead.
        for (c in map.countries.filter { it.code != "US" && it.code != "FR" }) assertTrue(c.code, c.box.width < World.SIZE * .55f)
        assertTrue(map.countries.all { it.middle.x in 0f..World.SIZE })
    }

    @Test
    fun `the map shows the fastest server of each country and leaves out failed ones`() {
        val spots = spotsOf(map, listOf(at("1", "🇩🇪", 200), at("2", "🇩🇪", 90), at("3", "🇳🇱", -1), at("4", "🇫🇮", 300), at("5", "🇸🇪", 50)), map["SE"])
        assertEquals(listOf("DE" to "2", "FI" to "4"), spots.map { it.first.code to it.second.id })
    }

    @Test
    fun `labels never cover each other or leave the clear part`() {
        val flags = listOf("🇳🇱", "🇧🇪", "🇫🇷", "🇨🇭", "🇦🇹", "🇵🇱", "🇨🇿", "🇩🇰", "🇬🇧", "🇺🇸", "🇯🇵")
        for (here in listOf("DE", "RU", "US", "SG", null)) {
            val country = map[here]
            val (view, placed) = frame(country, spotsOf(map, flags.mapIndexed { i, f -> at("$i", f, 100 + i) }, country), phone)
            val boxes = placed.map { s ->
                var dx = s.country.middle.x - view.x
                if (dx > World.SIZE / 2) dx -= World.SIZE else if (dx < -World.SIZE / 2) dx += World.SIZE
                val x = phone.center.x + dx * view.zoom
                val y = phone.center.y + (s.country.middle.y - view.y) * view.zoom
                s.side.box(Offset(x, y))
            }
            assertTrue(boxes.all { it.left >= phone.left && it.right <= phone.right && it.top >= phone.top && it.bottom <= phone.bottom })
            assertTrue(placed.count { it.side != null } <= PILLS)
            for (i in boxes.indices) for (j in 0 until i) assertTrue("$here", !boxes[i].overlaps(boxes[j]))
        }
    }

    @Test
    fun `country names are whole and nothing covers them`() {
        val flags = listOf("🇩🇪", "🇳🇱", "🇫🇮", "🇬🇧", "🇺🇸", "🇯🇵", "🇸🇬", "🇹🇷")
        var seen = 0
        for (clear in listOf(phone, Rect(8f, 56f, 312f, 140f), Rect(8f, 60f, 404f, 330f), Rect(8f, 64f, 620f, 480f))) for (here in map.countries.filter { it.code != "--" } + null) {
            val (view, placed) = frame(here, spotsOf(map, flags.mapIndexed { i, f -> at("$i", f, 100 + i) }, here), clear)
            val names = nameSpots(map, view, here, map["IR"].takeIf { it !== here }, listOfNotNull(here), placed, clear) { Size(Locale("en", it.code).displayCountry.length * 7.5f, 12f) }
            seen += names.size
            val labels = placed.map { s ->
                val dx = (s.country.middle.x - view.x + World.SIZE * 1.5f) % World.SIZE - World.SIZE / 2
                s.side.box(clear.center + Offset(dx, s.country.middle.y - view.y) * view.zoom)
            }
            for ((i, name) in names.withIndex()) {
                val (country, box) = name
                val what = "${country.code} from ${here?.code} on $clear"
                assertTrue(what, box.left >= clear.left && box.right <= clear.right && box.top >= clear.top && box.bottom <= clear.bottom)
                assertTrue(what, country !== here && labels.none { it.overlaps(box) } && names.take(i).none { it.second.overlaps(box) })
            }
        }
        assertTrue("$seen", seen > 1000)
    }

    @Test
    fun `a flag names its country`() {
        assertEquals("DE", countryOf("🇩🇪 Frankfurt"))
        assertEquals("DE", countryOf("Frankfurt"))
        assertNull(countryOf("Home"))
    }

    @Test
    fun `a plan says what is left of it`() {
        val now = 1_800_000_000_000
        assertNull(planOf(Sub("s", "a"), now))
        val plan = planOf(Sub("s", "a", info = SubInfo(10, 30, 100, now / 1000 + 3 * 86_400 + 5)), now)
        assertEquals(Plan(60, .6f, 3), plan)
        assertEquals(Plan(0, 0f, -1), planOf(Sub("s", "a", info = SubInfo(90, 30, 100, now / 1000 - 5)), now))
    }
}
