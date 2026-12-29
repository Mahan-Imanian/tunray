// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.graphics.Matrix
import android.graphics.Region
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearOutSlowInEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.PathMeasure
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFontFamilyResolver
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.drawText
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import app.tunray.android.I18n
import app.tunray.android.Lang
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Race
import app.tunray.android.Status
import app.tunray.android.byDelay
import app.tunray.android.countryName
import app.tunray.android.engine.Server
import app.tunray.android.flagged
import app.tunray.android.iso
import app.tunray.android.land
import app.tunray.android.ms
import app.tunray.android.t
import app.tunray.android.usable
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.ln
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

data class View(val x: Float, val y: Float, val zoom: Float)

/** A country with servers. [nudge] moves its label off whatever is already there, in dp. */
data class Spot(val country: Country, val server: Server, val nudge: Offset)

private const val NEAR = 660f
private const val NEAR_LOW = 520f
private const val RADIAN = (2 * PI).toFloat() / World.SIZE
private val label = Size(74f, 48f)

private val nudges = listOf(Offset(0f, -29f), Offset(0f, 29f), Offset(-52f, 0f), Offset(52f, 0f), Offset(-46f, -28f), Offset(46f, -28f), Offset(-46f, 28f), Offset(46f, 28f))

private const val LOW = 72f

private const val NAME = 10

fun spotsOf(map: WorldMap, servers: List<Server>, here: Country?): List<Pair<Country, Server>> =
    servers.usable().filter { it.real?.failed != true }.byDelay().mapNotNull { s -> map[s.land]?.let { it to s } }.distinctBy { it.first.code }.filter { it.first !== here }

/** Centres the country in use, then steps back until a few others are in sight. Without one, all of them and [from] are. [clear] is the part nothing covers, in dp. */
fun frame(here: Country?, spots: List<Pair<Country, Server>>, clear: Rect, from: Country? = null): Pair<View, List<Spot>> {
    if (here == null) {
        if (spots.isEmpty()) return View(World.SIZE * .56f, World.SIZE * .42f, clear.width * 1.1f / World.SIZE) to emptyList()
        val all = spots.map { it.first.middle } + listOfNotNull(from?.middle)
        val xs = all.map { it.x }
        val ys = all.map { it.y }
        val zoom = minOf(clear.width * .62f / (xs.max() - xs.min() + 1), clear.height * .6f / (ys.max() - ys.min() + 1), NEAR_LOW * RADIAN).coerceAtLeast(clear.width / World.SIZE)
        val view = View((xs.max() + xs.min()) / 2, (ys.max() + ys.min()) / 2, zoom)
        return view to around(view, null, spots, clear, from)
    }
    val near = if (clear.height > 180) NEAR else NEAR_LOW
    val whole = minOf(clear.width * .6f / here.box.width, clear.height * .66f / here.box.height)
    val start = whole.coerceIn(clear.width * 1.1f / World.SIZE, near * RADIAN)
    val tries = listOf(1f, .8f, .64f, .5f, .38f).map { step ->
        val view = View(here.middle.x, here.middle.y, start * step)
        view to around(view, here, spots, clear, null)
    }
    return tries.firstOrNull { it.second.size >= minOf(2, spots.size) } ?: tries.maxBy { it.second.size }
}

/** The countries that have room for a label in [view]. */
private fun around(view: View, here: Country?, spots: List<Pair<Country, Server>>, clear: Rect, from: Country?): List<Spot> =
    if (here != null) place(view, spots, clear, clear.center, here.box * view.zoom)
    else place(view, spots, clear, from?.let { clear.center + Offset(it.middle.x - view.x, it.middle.y - view.y) * view.zoom }, Size.Zero)

private fun place(view: View, spots: List<Pair<Country, Server>>, clear: Rect, pin: Offset?, raised: Size): List<Spot> {
    val taken = mutableListOf<Rect>()
    if (pin != null) taken += Rect(pin, 18f)
    // Labels stay off the raised country too, unless it fills most of the map.
    if (pin != null && raised.width < 140) taken += Rect(pin - Offset(raised.width, raised.height) / 2f, raised).deflate(8f)
    val placed = mutableListOf<Spot>()
    for ((country, server) in spots) {
        val at = clear.center + Offset(wrapped(country.middle.x - view.x), country.middle.y - view.y) * view.zoom
        // A label moves a little to find room, but never so far that it seems to belong to a neighbour.
        val nudge = nudges.firstOrNull { n ->
            val box = Rect(at + n - Offset(label.width / 2, label.height / 2), label)
            clear.contains(at) && box.left >= clear.left && box.right <= clear.right && box.top >= clear.top && box.bottom <= clear.bottom && taken.none { it.overlaps(box) }
        } ?: continue
        taken += Rect(at + nudge - Offset(label.width / 2, label.height / 2), label)
        placed += Spot(country, server, nudge)
    }
    return placed
}

/** How far apart two places are on the screen, in dp. */
private fun apart(from: View, to: View) = maxOf(abs(wrapped(to.x - from.x)), abs(to.y - from.y)) * minOf(from.zoom, to.zoom)

/** What the map looks at, and where on the screen that is, in dp. */
private data class Aim(val view: View, val at: Offset)

private fun glide(from: Aim, to: Aim, part: Float) = Aim(glide(from.view, to.view, part), from.at + (to.at - from.at) * part)

private fun glide(from: View, to: View, part: Float): View {
    val dx = wrapped(to.x - from.x)
    val dy = to.y - from.y
    val rise = (apart(from, to) / 500f).coerceIn(0f, 1.4f) * 4 * part * (1 - part)
    return View(from.x + dx * part, from.y + dy * part, exp(ln(from.zoom) + (ln(to.zoom) - ln(from.zoom)) * part - rise))
}

private class Name(val text: TextLayoutResult, val at: Offset)

/**
 * Where names go, for the largest countries in sight. A name is whole or left out: nothing cuts it or lies over it, not
 * a label, the ways from [from] to [ends] or the raised country in use, which the panel already names. [size] is in dp.
 */
fun nameSpots(map: WorldMap, view: View, here: Country?, from: Country?, ends: List<Country>, spots: List<Spot>, clear: Rect, size: (Country) -> Size): List<Pair<Country, Rect>> {
    fun at(c: Country) = clear.center + Offset(wrapped(c.middle.x - view.x), c.middle.y - view.y) * view.zoom
    if (clear.height < LOW) return emptyList()
    val taken = mutableListOf<Rect>()
    val raised = Region()
    if (here != null) {
        val pin = at(here)
        taken += Rect(pin, 16f)
        val shape = android.graphics.Path()
        here.path.asAndroidPath().transform(Matrix().apply {
            setTranslate(-here.middle.x, -here.middle.y)
            postScale(view.zoom, view.zoom)
            postTranslate(pin.x, pin.y)
        }, shape)
        raised.setPath(shape, Region(clear.left.toInt(), clear.top.toInt(), clear.right.toInt(), clear.bottom.toInt()))
    }
    if (from != null) for (end in ends) for (step in 0..80) taken += Rect(along(at(from), at(end), step / 80f), 4f)
    for (s in spots) {
        taken += Rect(at(s.country) + s.nudge - Offset(37f, 17f), Size(74f, 34f))
        taken += Rect(at(s.country), 5f)
    }
    fun free(box: Rect) = box.left >= clear.left && box.right <= clear.right && box.top >= clear.top && box.bottom <= clear.bottom - 4 &&
        taken.none { it.overlaps(box.inflate(3f)) } &&
        !Region(raised).op((box.left - 4).toInt(), (box.top - 11).toInt(), (box.right + 4).toInt(), (box.bottom + 4).toInt(), Region.Op.INTERSECT)
    val out = mutableListOf<Pair<Country, Rect>>()
    for (c in map.countries.filter { it.code != "--" && it !== here && it.box.width * view.zoom > 34 && clear.inflate(20f).contains(at(it)) }.sortedByDescending { it.box.width * it.box.height }) {
        if (out.size == 14) break
        val need = size(c)
        val room = c.box * view.zoom
        if (need.width > room.width * .95f || need.height > room.height * .5f) continue
        val box = listOf(0f, 14f, -14f, 27f, -27f, 38f).filter { it == 0f || need.height / 2 + abs(it) < room.height / 2 }
            .map { Rect(at(c) + Offset(-need.width / 2, it - need.height / 2), need) }.firstOrNull(::free) ?: continue
        taken += box
        out += c to box
    }
    return out
}

private fun along(a: Offset, b: Offset, part: Float): Offset {
    val c = bend(a, b)
    val rest = 1 - part
    return a * (rest * rest) + c * (2 * rest * part) + b * (part * part)
}

private fun bend(a: Offset, b: Offset) = (a + b) / 2f - Offset(0f, (b - a).getDistance() * .16f)

private enum class Track { None, Reaching, Open, Broken, Cut }

/**
 * The countries of the user's servers. The one in use stands out of the land, with a line to it from [home], the country
 * the phone is in. The others show how fast they answer. While a [race] runs without a connection, lines go out to all of
 * them. [coveredTop] and [coveredBottom] lie under something else.
 */
@Composable
fun CountryMap(servers: List<Server>, here: String?, home: String?, race: Race?, status: Status, failed: Boolean, coveredTop: Dp, coveredBottom: Dp, modifier: Modifier, onPick: (Server) -> Unit) {
    val context = LocalContext.current
    LaunchedEffect(Unit) { if (World.map == null) withContext(Dispatchers.Default) { World.load(context.assets) } }
    val ink = LocalInk.current
    val still by Prefs.reduceMotion.collectAsState()
    val live = status == Status.On && !failed
    val way = when {
        failed -> Track.Cut
        status == Status.On -> Track.Open
        status == Status.Connecting -> Track.Reaching
        status == Status.Reconnecting -> Track.Broken
        else -> Track.None
    }
    val tide = animateFloatAsState(if (live) 1f else 0f, tween(if (still) 250 else if (live) 700 else 400, if (live && !still) 300 else 0, FastOutSlowInEasing), label = "tide")
    val rise by animateFloatAsState(if (way == Track.None) .3f else if (live) 1f else .6f, if (still) snap() else spring(.55f, 180f), label = "rise")
    val bad = ink.failed
    val warn = if (way == Track.Broken) .6f else 0f
    // The country takes on colour while TunRay reaches for it.
    val made = if (live) 1f else if (way == Track.Reaching) .55f else 0f
    val top by ease(if (failed) lerp(bad, Color.White, .18f) else lerp(lerp(ink.rest.top, ink.live.top, made), ink.slow, warn))
    val lit by ease(if (failed) bad else lerp(lerp(ink.rest.here, ink.live.here, made), ink.slow, warn))
    val side by ease(if (failed) lerp(bad, Color.Black, .45f) else lerp(lerp(ink.rest.side, ink.live.side, made), lerp(ink.slow, Color.Black, .5f), warn))
    val nameStyle = MaterialTheme.typography.labelSmall.copy(fontSize = NAME.sp, lineHeight = (NAME + 2).sp, letterSpacing = if (I18n.lang == Lang.Fa || I18n.lang == Lang.Zh) 0.sp else .08.em)
    val fonts = LocalFontFamilyResolver.current
    BoxWithConstraints(modifier.clipToBounds().background(ink.rest.sea)) {
        val map = World.map ?: return@BoxWithConstraints
        val country = map[here]
        val from = map[home]?.takeIf { it !== country }
        val clear = Rect(8f, coveredTop.value, maxWidth.value - 8f, (maxHeight - coveredBottom).value)
        // Answers change the order of the servers, so during a test the map keeps to the places it began with.
        val held = remember(race != null) { servers }
        val known = if (race != null) held else servers
        val fan = race != null && country == null
        val others = remember(map, known, country) { spotsOf(map, known, country) }
        // Every test changes the servers. The map only moves for another country, or for more of them while it shows them all.
        val all = if (country == null) others.map { it.first.code }.toSet() else null
        val view = remember(map, country, clear, from, fan, all) { frame(country, others, clear, from.takeIf { fan }).first }
        val spots = remember(view, others, clear, from, fan) { around(view, country, others, clear, from.takeIf { fan }) }
        val density = LocalDensity.current.density
        val shot = Shot(view, clear, IntSize(constraints.maxWidth, constraints.maxHeight), density, ink.dark, country?.code)
        var scene by remember { mutableStateOf(MapArt.kept(shot)) }
        var last by remember { mutableStateOf<Scene?>(null) }
        val shown = remember { Animatable(1f) }
        var worlds by remember(ink.dark) { mutableStateOf<Pair<ImageBitmap, ImageBitmap>?>(null) }
        LaunchedEffect(shot) {
            val made = withContext(MapArt.painter) { MapArt.paint(map, shot, ink, live) }
            if (made !== scene) {
                last = scene
                scene = made
                if (last != null) {
                    shown.snapTo(if (still) 1f else 0f)
                    shown.animateTo(1f, tween(260))
                    last = null
                }
            }
            // The other colours are ready before they are needed.
            withContext(MapArt.painter) { MapArt.paint(map, shot, ink, !live) }
            if (worlds == null) worlds = withContext(MapArt.painter) { MapArt.world(map, ink, false) to MapArt.world(map, ink, true) }
        }
        val ends = if (fan) spots.map { it.country } else listOfNotNull(country)
        var names by remember { mutableStateOf<Pair<View, List<Name>>?>(null) }
        LaunchedEffect(view, spots, clear, from, fan, nameStyle, density, I18n.lang) {
            names = view to withContext(MapArt.painter) {
                val measurer = TextMeasurer(fonts, Density(density, 1f), LayoutDirection.Ltr, 64)
                val write = { code: String -> measurer.measure(countryName(code).uppercase(I18n.locale), nameStyle, maxLines = 1) }
                nameSpots(map, view, country, from, ends, spots, clear) { c -> write(c.code).let { Size(it.size.width / density, it.size.height / density) } }
                    .map { (c, box) -> Name(write(c.code), box.center - clear.center) }
            }
        }
        val aim = Aim(view, clear.center)
        var before by remember { mutableStateOf(aim) }
        var to by remember { mutableStateOf(aim) }
        val part = remember { Animatable(1f) }
        LaunchedEffect(aim) {
            if (aim == to) return@LaunchedEffect
            val moving = part.value < 1f
            val start = glide(before, to, part.value)
            part.snapTo(if (still) 1f else 0f)
            before = start
            to = aim
            // A map that is still on its way keeps its pace and only slows down at the end.
            part.animateTo(1f, tween((550 + apart(start.view, view)).coerceAtMost(1500f).toInt(), easing = if (moving) LinearOutSlowInEasing else FastOutSlowInEasing))
        }
        val now = { if (part.value >= 1f) to else glide(before, to, part.value) }
        val settled = { ((part.value - .6f) / .4f).coerceIn(0f, 1f) }
        fun place(c: Country) = now().let { (v, at) -> at + Offset(wrapped(c.middle.x - v.x), c.middle.y - v.y) * v.zoom }
        val pin = { (country?.let(::place) ?: now().at) * density }
        fun DrawScope.land(live: Boolean) {
            val (v, at) = now()
            val middle = at * density
            val whole = scene?.takeIf { it.shot.view == v && it.of(live) != null && shown.value >= 1f }
            if (whole == null) {
                worlds?.let { drawWorld(if (live) it.second else it.first, v, middle) }
                last?.let { drawScene(it, live, v, middle, 1f) }
            }
            scene?.let { drawScene(it, live, v, middle, shown.value) }
        }
        // Each of the two is one picture on its own layer, so the colour can spread without anything being painted again.
        val dry by remember { derivedStateOf { tide.value >= 1f } }
        val wet by remember { derivedStateOf { tide.value > 0f } }
        if (!dry) Canvas(Modifier.fillMaxSize()) { land(false) }
        if (wet) Canvas(Modifier.fillMaxSize().graphicsLayer {
            if (still) alpha = tide.value
            else if (tide.value < 1f) {
                clip = true
                shape = Reach(pin(), tide.value * size.maxDimension * 1.25f)
            }
        }) {
            drawRect(ink.live.sea)
            land(true)
        }
        Canvas(Modifier.fillMaxSize()) {
            val middle = now().at * density
            drawRect(Brush.radialGradient(.35f to ink.shade.copy(alpha = 0f), 1f to ink.shade, center = middle, radius = size.maxDimension * .72f))
            val tone = lerp(ink.rest.name, ink.live.name, tide.value)
            names?.takeIf { it.first == view }?.second?.forEach { n -> drawText(n.text, tone, middle + n.at * density - Offset(n.text.size.width / 2f, n.text.size.height / 2f), settled()) }
        }
        Canvas(Modifier.fillMaxSize()) {
            val (v, at) = now()
            val middle = at * density
            val shade = if (ink.dark) .34f else .13f
            if (shown.value < 1f) last?.let { drawRaised(it, v, middle, rise, top, lit, side, shade, 1 - shown.value) }
            scene?.let { drawRaised(it, v, middle, rise, top, lit, side, shade, shown.value) }
            // The edge of the colour as it spreads.
            if (live && !still && tide.value in .001f..<1f) drawCircle(ink.live.top.copy(alpha = .5f * (1 - tide.value)), tide.value * size.maxDimension * 1.25f, pin(), style = Stroke(1.5f.dp.toPx()))
            val sea = lerp(ink.rest.sea, ink.live.sea, tide.value)
            val fade = coveredTop.toPx() * 1.15f
            drawRect(Brush.verticalGradient(0f to sea.copy(alpha = .94f), 1f to sea.copy(alpha = 0f), endY = fade), size = Size(size.width, fade))
        }
        val scheme = MaterialTheme.colorScheme
        if (from != null && country != null) Route(way, { place(from) * density }, pin, if (way == Track.Cut) bad else if (way == Track.Broken) ink.slow else if (live || way == Track.Reaching) scheme.primary else scheme.onSurfaceVariant)
        // Large text can leave only a strip of the map, with no room for pins.
        if (clear.height < LOW) return@BoxWithConstraints
        if (from != null && fan) Fan(spots, race, { place(from) }, ::place)
        if (country != null) Here(way, from == null, pin)
        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
            Box(Modifier.fillMaxSize()) {
                val dot = scheme.onSurface
                val ground = scheme.background
                Canvas(Modifier.fillMaxSize()) {
                    for (spot in spots) {
                        val at = place(spot.country) * density
                        drawLine(dot, at, at + spot.nudge * density, 1.dp.toPx(), alpha = settled())
                        drawCircle(ground, 4.5f.dp.toPx(), at, alpha = settled())
                        drawCircle(dot, 3.dp.toPx(), at, alpha = settled())
                    }
                }
                for (spot in spots) key(spot.country.code) {
                    Label(spot, race, Modifier.absoluteOffset {
                        val at = (place(spot.country) + spot.nudge - Offset(label.width / 2, label.height / 2)) * density
                        IntOffset(at.x.roundToInt(), at.y.roundToInt())
                    }.graphicsLayer { alpha = settled() }) { onPick(spot.server) }
                }
            }
        }
    }
}

@Composable
private fun ease(to: Color) = animateColorAsState(to, tween(450, easing = Ease), label = "map")

/** A circle round [at], which is all a layer shows. */
private class Reach(val at: Offset, val radius: Float) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density) = Outline.Rounded(RoundRect(Rect(at, radius), CornerRadius(radius)))
}

internal class Line {
    private val path = Path()
    private val part = Path()
    private val measure = PathMeasure()
    val length get() = measure.length

    fun set(a: Offset, b: Offset, c: Offset = bend(a, b)) {
        path.rewind()
        path.moveTo(a.x, a.y)
        path.quadraticTo(c.x, c.y, b.x, b.y)
        measure.setPath(path, false)
    }

    fun point(at: Float) = measure.getPosition(at.coerceIn(0f, measure.length))

    fun piece(from: Float, to: Float): Path {
        part.rewind()
        if (to > from) measure.getSegment(from.coerceAtLeast(0f), to.coerceAtMost(measure.length), part, true)
        return part
    }
}

/** A light with a tail, its head at [head] along the line. */
internal fun DrawScope.comet(line: Line, head: Float, first: Float, last: Float, color: Color) {
    val tail = 46.dp.toPx()
    for (i in 0 until 8) {
        val a = head - tail * (8 - i) / 8
        drawPath(line.piece(maxOf(a, first), minOf(a + tail / 8 + 1, last)), color.copy(alpha = (i + 1) / 8f), style = Stroke((1.5f + i * .25f).dp.toPx(), cap = StrokeCap.Round))
    }
    if (head in first..last) {
        drawCircle(color.copy(alpha = .3f), 6.dp.toPx(), line.point(head))
        drawCircle(color, 3.dp.toPx(), line.point(head))
    }
}

/** Goes from 0 to 1 in [ms], rests at 1 for [rest] and starts again. Null with less motion. */
@Composable
internal fun pulse(ms: Int, rest: Int, on: Boolean = true): State<Float>? {
    val still by Prefs.reduceMotion.collectAsState()
    return if (still || !on) null else rememberInfiniteTransition(label = "pulse").animateFloat(0f, 1f, infiniteRepeatable(keyframes {
        durationMillis = ms + rest
        0f at 0 using FastOutSlowInEasing
        1f at ms
    }), label = "pulse")
}

/**
 * The way from the phone's country to the server's. A light runs along it while it's being made, and it closes once there
 * is a connection. It breaks near the server when that is lost. Without a connection there is none.
 */
@Composable
private fun Route(way: Track, from: () -> Offset, to: () -> Offset, color: Color) {
    val still by Prefs.reduceMotion.collectAsState()
    val open by animateFloatAsState(if (way == Track.Open) 1f else 0f, if (still) snap() else tween(if (way == Track.Open) 500 else 400, easing = FastOutSlowInEasing), label = "route")
    val run = pulse(1500, if (way == Track.Broken) 2000 else 700, way == Track.Reaching || way == Track.Broken)
    val ground = MaterialTheme.colorScheme.background
    val primary = MaterialTheme.colorScheme.primary
    val line = remember { Line() }
    Canvas(Modifier.fillMaxSize()) {
        val a = from()
        val b = to()
        if ((b - a).getDistance() < 40.dp.toPx() || way == Track.None && open == 0f) return@Canvas
        line.set(a, b)
        val end = line.length - 12.dp.toPx()
        // The phone's country is often out of sight, so what moves keeps to the last part of the way.
        val start = (end - 380.dp.toPx()).coerceAtLeast(0f)
        val under = Stroke(5.dp.toPx(), cap = StrokeCap.Round)
        val solid = Stroke(2.5f.dp.toPx(), cap = StrokeCap.Round)
        val dots = Stroke(2.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(5.dp.toPx(), 6.dp.toPx())), cap = StrokeCap.Round)
        fun draw(first: Float, last: Float, tone: Color, stroke: Stroke) {
            drawPath(line.piece(first, last), ground.copy(alpha = .55f * tone.alpha), style = under)
            drawPath(line.piece(first, last), tone, style = stroke)
        }
        val gap = maxOf(end - 74.dp.toPx(), end * .4f)
        when (way) {
            Track.Reaching -> {
                draw(0f, end, color.copy(alpha = .55f), dots)
                if (run != null) comet(line, start + (end - start + 46.dp.toPx()) * run.value, start, end, primary)
            }
            Track.Broken -> {
                val half = 11.dp.toPx()
                draw(0f, gap - half, color, solid)
                draw(gap + half, end, color, solid)
                for (x in listOf(gap - half, gap + half)) drawCircle(color, 3.5f.dp.toPx(), line.point(x))
                if (run != null) {
                    val head = start + (gap - half - start) * run.value
                    if (run.value < 1f) comet(line, head, start, gap - half, color)
                }
            }
            Track.Cut -> {
                draw(0f, gap - 10.dp.toPx(), color, solid)
                draw(gap + 10.dp.toPx(), end, color.copy(alpha = .4f), dots)
                val c = line.point(gap)
                val r = 4.5f.dp.toPx()
                drawCircle(ground, 9.dp.toPx(), c)
                drawLine(color, c - Offset(r, r), c + Offset(r, r), 2.5f.dp.toPx(), StrokeCap.Round)
                drawLine(color, c + Offset(r, -r), c + Offset(-r, r), 2.5f.dp.toPx(), StrokeCap.Round)
            }
            else -> {}
        }
        if (open > 0f) draw(0f, end * open, if (way == Track.Open) color else primary, solid)
        if (way != Track.None) {
            drawCircle(ground, 7.dp.toPx(), a)
            drawCircle(color, 5.dp.toPx(), a)
            drawCircle(ground, 2.dp.toPx(), a)
        }
    }
}

@Composable
private fun Fan(spots: List<Spot>, race: Race, from: () -> Offset, place: (Country) -> Offset) {
    val run = pulse(1500, 700)
    val scheme = MaterialTheme.colorScheme
    val line = remember { Line() }
    val lead = race.answered.firstOrNull()?.let { it.land }
    val back = remember(race.answered) { race.answered.mapNotNull { it.land }.toSet() }
    Canvas(Modifier.fillMaxSize()) {
        val a = from() * density
        val dots = Stroke(1.5f.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 6.dp.toPx())), cap = StrokeCap.Round)
        for (spot in spots.sortedBy { it.country.code == lead }) {
            line.set(a, place(spot.country) * density)
            val end = line.length
            val start = (end - 380.dp.toPx()).coerceAtLeast(0f)
            when {
                spot.country.code == lead -> {
                    drawPath(line.piece(0f, end), scheme.background.copy(alpha = .55f), style = Stroke(6.dp.toPx(), cap = StrokeCap.Round))
                    drawPath(line.piece(0f, end), scheme.primary, style = Stroke(3.dp.toPx(), cap = StrokeCap.Round))
                }
                spot.country.code in back -> drawPath(line.piece(0f, end), scheme.onSurfaceVariant.copy(alpha = .8f), style = Stroke(1.5f.dp.toPx(), cap = StrokeCap.Round))
                spot.server.id in race.failed -> drawPath(line.piece(0f, end), scheme.onSurfaceVariant.copy(alpha = .2f), style = dots)
                else -> {
                    drawPath(line.piece(0f, end), scheme.onSurfaceVariant.copy(alpha = .5f), style = dots)
                    if (run != null) comet(line, start + (end - start + 46.dp.toPx()) * run.value, start, end, scheme.primary)
                }
            }
        }
        drawCircle(scheme.background, 8.dp.toPx(), a)
        drawCircle(scheme.primary, 6.dp.toPx(), a)
        drawCircle(scheme.background, 2.5f.dp.toPx(), a)
    }
}

/** The pin of the country in use: open without a connection, filled with one, and ringed while one is being made. The ring moves only [alone], when no way is drawn. */
@Composable
private fun Here(way: Track, alone: Boolean, at: () -> Offset) {
    val wave = pulse(1500, 700, alone && (way == Track.Reaching || way == Track.Broken))
    val ink = LocalInk.current
    val scheme = MaterialTheme.colorScheme
    val ring = if (ink.dark) Color.White else scheme.onSurfaceVariant
    val core = when (way) {
        Track.Cut -> ink.failed
        Track.Open -> Color(0xFF00594E)
        Track.Broken -> Color(0xFF8A5200)
        else -> Color(0xFF3B4A49)
    }
    Canvas(Modifier.fillMaxSize()) {
        val c = at()
        if (way == Track.Reaching || way == Track.Broken) {
            val w = wave?.value ?: .35f
            drawCircle((if (way == Track.Broken) ink.slow else if (way == Track.Reaching) scheme.primary else ring).copy(alpha = .7f * (1 - w)), 9.dp.toPx() + 26.dp.toPx() * w, c, style = Stroke(1.5f.dp.toPx()))
        }
        for (i in 3 downTo 1) drawCircle(Color.Black.copy(alpha = .12f), (9 + i * 1.5f).dp.toPx(), c + Offset(0f, 2.dp.toPx()))
        drawCircle(Color.White, 9.dp.toPx(), c)
        if (way == Track.None) drawCircle(core, 5.5f.dp.toPx(), c, style = Stroke(2.dp.toPx())) else drawCircle(core, 5.dp.toPx(), c)
    }
}

@Composable
private fun Label(spot: Spot, race: Race?, modifier: Modifier, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    val fresh = race?.answered?.firstOrNull { it.land == spot.country.code }
    val lost = race != null && fresh == null && spot.server.id in race.failed
    val waiting = race != null && fresh == null && !lost
    val lead = fresh != null && race.answered.first() === fresh
    val delay = if (race == null) spot.server.real.answered else fresh?.real.answered
    val scheme = MaterialTheme.colorScheme
    val fill by animateColorAsState(if (lead) scheme.primary else scheme.background, tween(250, easing = Ease), label = "label")
    val ink by animateColorAsState(if (lead) scheme.onPrimary else if (delay != null && delay >= SLOW) LocalInk.current.slow else scheme.onSurface, tween(250, easing = Ease), label = "ink")
    val name = flagged(spot.server.name).second
    val said = if (delay != null) iso(name) + ", " + iso(ms(delay)) else iso(name)
    val still by Prefs.reduceMotion.collectAsState()
    val pop = remember { Animatable(1f) }
    LaunchedEffect(fresh != null) {
        if (fresh == null || still) return@LaunchedEffect
        pop.snapTo(0f)
        pop.animateTo(1f, spring(.42f, 260f))
    }
    val ring = scheme.primary
    val density = LocalDensity.current
    // The places are worked out for one size, so the label keeps to it.
    CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(1.15f))) {
        Box(
            modifier.size(label.width.dp, label.height.dp).graphicsLayer {
                if (lost) alpha = .5f
                scaleX = .7f + .3f * pop.value
                scaleY = scaleX
            }.drawBehind {
                val p = pop.value
                if (p < 1f) drawCircle(ring.copy(alpha = (1 - p).coerceIn(0f, 1f)), size.height * (.3f + .5f * p), style = Stroke(2.dp.toPx()))
            }.squish(press).clickable(press, null, onClickLabel = t("Connect"), role = Role.Button, onClick = onClick).clearAndSetSemantics { contentDescription = said },
            Alignment.Center,
        ) {
            Row(
                Modifier.shadow(3.dp, CircleShape).background(fill).border(1.dp, if (lead) scheme.primary else LocalInk.current.pinEdge, CircleShape).height(30.dp).widthIn(min = 44.dp).padding(horizontal = 10.dp),
                Arrangement.spacedBy(7.dp, Alignment.CenterHorizontally), Alignment.CenterVertically,
            ) {
                Flag(spot.country.code, 18.dp)
                if (delay != null) Text(delay.toString(), color = ink, style = MaterialTheme.typography.labelMedium.tabular, maxLines = 1, softWrap = false)
                else if (lost) Glyph(R.drawable.ic_x_mark, size = 14.dp, tint = scheme.onSurfaceVariant)
                else if (waiting) Canvas(Modifier.size(16.dp, 12.dp)) { for (i in 0..2) drawCircle(scheme.onSurfaceVariant, 1.5f.dp.toPx(), Offset(size.width * (i * 2 + 1) / 6, center.y)) }
            }
        }
    }
}
