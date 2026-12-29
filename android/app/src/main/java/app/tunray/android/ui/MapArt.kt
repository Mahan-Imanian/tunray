// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.ImageBitmapConfig
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import kotlin.coroutines.CoroutineContext
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers

/** What a picture of the map depends on. [size] is in pixels, [clear] in dp. */
internal data class Shot(val view: View, val clear: Rect, val size: IntSize, val density: Float, val dark: Boolean, val country: String?) {
    val middle get() = clear.center * density
    val zoom get() = view.zoom * density
}

/**
 * The map at one place, painted ahead on another thread. The outlines have tens of thousands of points, far too many to
 * draw in every frame, so frames only move, scale and tint these pictures.
 */
internal class Scene(val shot: Shot, val raised: Raised?) {
    /** Without a connection and with one. The one in use is painted first. */
    var rest by mutableStateOf<ImageBitmap?>(null)
    var live by mutableStateOf<ImageBitmap?>(null)

    fun of(live: Boolean) = if (live) this.live else rest
}

/** The country in use, as shapes that take their colour when they are drawn. [at] is their corner on the screen. */
internal class Raised(val at: Offset, val face: ImageBitmap, val light: ImageBitmap, val edge: ImageBitmap, val shadow: ImageBitmap)

internal object MapArt {
    var painter: CoroutineContext = Dispatchers.Default

    private val scenes = ArrayDeque<Scene>()
    private val worlds = HashMap<Pair<Boolean, Boolean>, ImageBitmap>()

    /** Painted already, so coming back to Home shows it in the first frame. */
    @Synchronized
    fun kept(shot: Shot): Scene? = scenes.firstOrNull { it.shot == shot }

    @Synchronized
    private fun keep(scene: Scene): Scene {
        kept(scene.shot)?.let { return it }
        scenes.addFirst(scene)
        while (scenes.size > 3) scenes.removeLast()
        return scene
    }

    fun paint(map: WorldMap, shot: Shot, ink: Ink, live: Boolean): Scene {
        val scene = kept(shot) ?: keep(Scene(shot, shot.country?.let { map[it] }?.let { raise(it, shot) }))
        if (scene.of(live) == null) {
            val look = if (live) ink.live else ink.rest
            val image = picture(shot.size, look.sea) { land(map, look, shot.view.zoom, shot.density, Offset(shot.view.x, shot.view.y), shot.middle) }
            if (live) scene.live = image else scene.rest = image
        }
        return scene
    }

    /** The whole world, small. It fills what a picture doesn't cover while the map travels. */
    fun world(map: WorldMap, ink: Ink, live: Boolean): ImageBitmap {
        synchronized(this) { worlds[ink.dark to live] }?.let { return it }
        val look = if (live) ink.live else ink.rest
        val zoom = WORLD / World.SIZE
        val image = picture(IntSize(WORLD, (WORLD * LOWEST).toInt()), look.sea) { land(map, look, zoom, 1f, Offset(World.SIZE / 2, 0f), Offset(WORLD / 2f, 0f), .12f) }
        synchronized(this) { worlds[ink.dark to live] = image }
        return image
    }

    private fun picture(size: IntSize, ground: Color?, draw: DrawScope.() -> Unit): ImageBitmap {
        val image = ImageBitmap(size.width.coerceAtLeast(1), size.height.coerceAtLeast(1), if (ground == null) ImageBitmapConfig.Alpha8 else ImageBitmapConfig.Argb8888, hasAlpha = ground == null)
        CanvasDrawScope().draw(Density(1f), LayoutDirection.Ltr, Canvas(image), Size(size.width.toFloat(), size.height.toFloat())) {
            if (ground != null) drawRect(ground)
            draw()
        }
        // The first frame that shows it doesn't have to send it to the graphics chip then.
        image.prepareToDraw()
        return image
    }

    /** Land and water around [centre], which lies at [middle]. */
    private fun DrawScope.land(map: WorldMap, look: MapInk, zoom: Float, density: Float, centre: Offset, middle: Offset, thin: Float = 1f) {
        val scale = zoom * density
        val px = thin / zoom
        val left = centre.x - middle.x / scale
        val upper = centre.y - middle.y / scale
        for (turn in -1..1) {
            val shift = turn * World.SIZE
            val seen = Rect(left, upper, left + size.width / scale, upper + size.height / scale).inflate(30 * px).translate(-shift, 0f)
            val countries = map.countries.filter { it.bounds.overlaps(seen) }
            if (countries.isEmpty()) continue
            withTransform({
                scale(scale, scale, Offset.Zero)
                translate(shift - left, -upper)
            }) {
                for ((wide, tone) in listOf(34f to .3f, 19f to .6f, 8f to 1f)) {
                    val line = Stroke(wide * px, join = StrokeJoin.Round)
                    for (c in countries) drawPath(c.path, lerp(look.sea, look.shallow, tone), style = line)
                }
                val shore = Stroke(1.6f * px, join = StrokeJoin.Round)
                for (c in countries) drawPath(c.path, look.coast, style = shore)
                for (c in countries) drawPath(c.path, look.land)
                val line = Stroke(.7f * px, join = StrokeJoin.Round)
                for (b in map.borders) if (b.bounds.overlaps(seen)) drawPath(b.path, look.border, style = line)
            }
        }
    }

    private fun raise(country: Country, shot: Shot): Raised? {
        val zoom = shot.zoom
        val pin = shot.middle
        // Its middle lies at the pin, whichever side of the date line the view is on.
        fun x(at: Float) = pin.x + (at - country.middle.x) * zoom
        fun y(at: Float) = pin.y + (at - country.middle.y) * zoom
        val edge = 14 * shot.density
        val left = floor(maxOf(x(country.bounds.left) - edge, -edge))
        val top = floor(maxOf(y(country.bounds.top) - edge, -edge))
        val size = IntSize(ceil(minOf(x(country.bounds.right) + edge, shot.size.width + edge) - left).toInt(), ceil(minOf(y(country.bounds.bottom) + edge, shot.size.height + edge) - top).toInt())
        if (size.width <= 0 || size.height <= 0) return null
        val px = shot.density / zoom
        fun shape(draw: DrawScope.() -> Unit) = picture(size, null) {
            withTransform({
                translate(x(0f) - left, y(0f) - top)
                scale(zoom, zoom, Offset.Zero)
            }, draw)
        }
        val box = Rect(country.middle - Offset(country.box.width, country.box.height) / 2f, country.box)
        return Raised(
            Offset(left, top),
            shape { drawPath(country.path, Color.White) },
            shape { drawPath(country.path, Brush.linearGradient(listOf(Color.White, Color.Transparent), box.topLeft, box.bottomRight)) },
            shape { drawPath(country.path, Color.White, style = Stroke(.8f * px, join = StrokeJoin.Round)) },
            shape { for (i in 3 downTo 1) drawPath(country.path, Color.White.copy(alpha = .33f), style = Stroke(i * 3 * px, join = StrokeJoin.Round)) },
        )
    }

    private val shapes = LinkedHashMap<Pair<String, Int>, ImageBitmap>()

    @Synchronized
    fun shape(code: String, px: Int): ImageBitmap? = shapes[code to px]

    /** One country alone, [px] wide and high, as a shape that takes its colour when it's drawn. */
    fun shape(country: Country, px: Int): ImageBitmap {
        shape(country.code, px)?.let { return it }
        val zoom = px * .94f / maxOf(country.box.width, country.box.height)
        val image = picture(IntSize(px, px), null) {
            withTransform({
                translate(px / 2f - country.middle.x * zoom, px / 2f - country.middle.y * zoom)
                scale(zoom, zoom, Offset.Zero)
            }) { drawPath(country.path, Color.White) }
        }
        synchronized(this) {
            shapes[country.code to px] = image
            if (shapes.size > 24) shapes.remove(shapes.keys.first())
        }
        return image
    }

    private const val WORLD = 1024
    private const val LOWEST = .72f
}

internal fun wrapped(x: Float) = if (x > World.SIZE / 2) x - World.SIZE else if (x < -World.SIZE / 2) x + World.SIZE else x

/** Places a picture taken from [shot] where it belongs while the map is at [now]. */
private inline fun DrawScope.placed(shot: Shot, now: View, middle: Offset, draw: DrawScope.() -> Unit) {
    val zoom = now.zoom * density
    val at = middle + Offset(wrapped((shot.view.x - now.x) % World.SIZE), shot.view.y - now.y) * zoom
    val by = now.zoom / shot.view.zoom
    withTransform({
        translate(at.x - shot.middle.x * by, at.y - shot.middle.y * by)
        scale(by, by, Offset.Zero)
    }) { draw() }
}

internal fun DrawScope.drawWorld(image: ImageBitmap, now: View, middle: Offset) {
    val by = now.zoom * density * World.SIZE / image.width
    val x = middle.x - now.x * now.zoom * density
    val y = middle.y - now.y * now.zoom * density
    val wide = image.width * by
    for (turn in -1..1) if (x + (turn + 1) * wide > 0 && x + turn * wide < size.width) withTransform({
        translate(x + turn * wide, y)
        scale(by, by, Offset.Zero)
    }) { drawImage(image) }
}

internal fun DrawScope.drawScene(scene: Scene, live: Boolean, now: View, middle: Offset, alpha: Float) {
    val image = scene.of(live) ?: return
    if (now == scene.shot.view && middle == scene.shot.middle) drawImage(image, alpha = alpha) else placed(scene.shot, now, middle) { drawImage(image, alpha = alpha) }
}

/** The country in use: its shadow, its side, then its top. [rise] is how far it stands out. */
internal fun DrawScope.drawRaised(scene: Scene, now: View, middle: Offset, rise: Float, top: Color, lit: Color, side: Color, shade: Float, alpha: Float) {
    val r = scene.raised ?: return
    placed(scene.shot, now, middle) {
        val high = 5 * density * rise
        fun put(image: ImageBitmap, down: Float, color: Color, part: Float = 1f) {
            drawImage(image, IntOffset.Zero, IntSize(image.width, image.height), IntOffset(r.at.x.roundToInt(), (r.at.y + down).roundToInt()), alpha = alpha * part, colorFilter = ColorFilter.tint(color))
        }
        put(r.shadow, high + 3 * density * rise, Color.Black, shade)
        for (i in 5 downTo 1) put(r.face, high * i / 5, side)
        put(r.face, 0f, lit)
        put(r.light, 0f, top)
        put(r.edge, 0f, lerp(top, Color.White, .35f))
    }
}
