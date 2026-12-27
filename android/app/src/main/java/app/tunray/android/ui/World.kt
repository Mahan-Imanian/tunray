// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.content.res.AssetManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import kotlin.math.roundToInt

/** A country on the map. [middle] is a point well inside its largest part, and [box] is how large that part is. */
class Country(val code: String, val middle: Offset, val box: Size, val path: Path, val bounds: Rect)

class Border(val path: Path, val bounds: Rect)

class WorldMap(val countries: List<Country>, val borders: List<Border>) {
    private val byCode = countries.associateBy { it.code }
    operator fun get(code: String?) = byCode[code]
}

/** The world from assets/world.bin, which scripts/android-world.mjs writes. Its units run from 0 to [SIZE] across. */
object World {
    const val SIZE = 65535f
    var map by mutableStateOf<WorldMap?>(null)
        private set

    fun load(assets: AssetManager) {
        if (map == null) map = read(assets.open("world.bin").use { it.readBytes() })
    }

    internal fun read(data: ByteArray): WorldMap {
        var at = 0
        fun number(): Int {
            var n = 0
            var shift = 0
            while (true) {
                val b = data[at++].toInt()
                n = n or (b and 127 shl shift)
                if (b >= 0) return n
                shift += 7
            }
        }
        fun signed() = number().let { if (it and 1 == 1) -(it + 1) / 2 else it / 2 }

        val borders = mutableListOf<Border>()
        val lines = Array(number()) {
            val points = number()
            val shared = number() == 1
            var x = 0
            var y = 0
            val line = FloatArray(points * 2)
            for (i in 0 until points) {
                x += signed()
                y += signed()
                line[2 * i] = x.toFloat()
                line[2 * i + 1] = y.toFloat()
            }
            if (shared) borders += Path().apply { trace(line, false, true, 0f) }.let { Border(it, it.getBounds()) }
            line
        }
        val countries = List(number()) {
            val code = "${Char(data[at++].toInt())}${Char(data[at++].toInt())}"
            val middle = Offset(number().toFloat(), number().toFloat())
            val box = Size(number().toFloat(), number().toFloat())
            val path = Path().apply { fillType = PathFillType.EvenOdd }
            repeat(number()) {
                var end = 0f
                repeat(number()) { n ->
                    val line = number()
                    end = path.trace(lines[line shr 1], line and 1 == 1, n == 0, end)
                }
                path.close()
            }
            Country(code, middle, box, path, path.getBounds())
        }
        return WorldMap(countries, borders)
    }

    /** Adds a line to a ring that has come to [end], on the same side of the date line, and returns where that leads. */
    private fun Path.trace(line: FloatArray, back: Boolean, start: Boolean, end: Float): Float {
        val n = line.size / 2
        val first = line[if (back) 2 * n - 2 else 0]
        val shift = if (start) 0f else ((end - first) / SIZE).roundToInt() * SIZE
        for (i in 0 until n) {
            val p = 2 * if (back) n - 1 - i else i
            if (i > 0) lineTo(line[p] + shift, line[p + 1]) else if (start) moveTo(line[p], line[p + 1])
        }
        return line[if (back) 0 else 2 * n - 2] + shift
    }
}
