// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Matrix
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathOperation
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Race
import app.tunray.android.engine.Server
import app.tunray.android.flagged
import app.tunray.android.iso
import app.tunray.android.land
import app.tunray.android.ms
import app.tunray.android.t
import kotlin.math.roundToInt
import kotlinx.coroutines.withContext

/** Which side of its country a pin lies on. Its tip is always on the country itself. */
enum class Side(internal val turn: Float) { Up(0f), Down(180f), Left(-90f), Right(90f) }

/** How many countries get a pin that says how fast they answer. The rest are small coins, so the map stays calm. */
internal const val PILLS = 6

/** The room round the phone, in dp. */
internal const val PHONE = 15f

private val pill = Size(88f, 34f)
private const val TAIL = 6f
private const val COIN = 11f
private const val SMALL = 9f
private const val BODY = 25f
private const val STAND = 8f

/** The room a pin with its tip [at] a place takes, in dp. A coin has no side and lies on the place. */
fun Side?.box(at: Offset): Rect = when (this) {
    null -> Rect(at, SMALL + 3)
    Side.Up -> Rect(at - Offset(pill.width / 2, pill.height + TAIL), Size(pill.width, pill.height + TAIL))
    Side.Down -> Rect(at - Offset(pill.width / 2, 0f), Size(pill.width, pill.height + TAIL))
    Side.Left -> Rect(at - Offset(pill.width + TAIL, pill.height / 2), Size(pill.width + TAIL, pill.height))
    Side.Right -> Rect(at - Offset(0f, pill.height / 2), Size(pill.width + TAIL, pill.height))
}

/** The balloon over the country in use is smaller where the map is low. */
private fun grown(clear: Rect) = ((clear.height / 2 - 2) / (2 * BODY + STAND)).coerceIn(.55f, 1f)

fun balloon(at: Offset, clear: Rect) = grown(clear).let { k -> Rect(at.x - (BODY + 2) * k, at.y - (2 * BODY + STAND + 1) * k, at.x + (BODY + 2) * k, at.y + 4) }

/** A tip that grows out of the edge above it, pointing down at the origin. */
private fun Path.tip(wide: Float, tall: Float) {
    moveTo(-wide, -tall - 1)
    lineTo(-wide, -tall)
    quadraticTo(-wide * .38f, -tall, -wide * .16f, -tall * .2f)
    quadraticTo(0f, tall * .12f, wide * .16f, -tall * .2f)
    quadraticTo(wide * .38f, -tall, wide, -tall)
    lineTo(wide, -tall - 1)
    close()
}

private fun outline(body: Rect, round: Float, side: Side?, at: Offset, wide: Float, tall: Float): Path {
    val shape = Path().apply { addRoundRect(RoundRect(body, CornerRadius(round))) }
    if (side == null) return shape
    val tip = Path().apply {
        tip(wide, tall)
        transform(Matrix().apply { rotateZ(side.turn) })
        translate(at)
    }
    return Path().apply { op(shape, tip, PathOperation.Union) }
}

private fun DrawScope.raise(shape: Path, fill: Color, edge: Color, dark: Boolean) {
    translate(0f, 1.5f.dp.toPx()) { for (i in 3 downTo 1) drawPath(shape, Color.Black.copy(alpha = if (dark) .16f else .055f), style = Stroke(i * 2.dp.toPx())) }
    drawPath(shape, fill)
    drawPath(shape, edge, style = Stroke(1.dp.toPx()))
}

/** A flag as a coin. */
private fun DrawScope.coin(flag: ImageBitmap?, sign: Painter, at: Offset, r: Float, edge: Color, quiet: Color, alpha: Float = 1f) {
    if (flag == null) {
        drawCircle(quiet.copy(alpha = .16f * alpha), r, at)
        val s = r * 1.25f
        translate(at.x - s / 2, at.y - s / 2) { with(sign) { draw(Size(s, s), alpha, ColorFilter.tint(quiet)) } }
        return
    }
    val side = minOf(flag.width, flag.height)
    clipPath(Path().apply { addOval(Rect(at, r)) }) {
        drawImage(
            flag, IntOffset((flag.width - side) / 2, (flag.height - side) / 2), IntSize(side, side),
            IntOffset((at.x - r).roundToInt(), (at.y - r).roundToInt()), IntSize((2 * r).roundToInt(), (2 * r).roundToInt()), alpha, filterQuality = FilterQuality.High,
        )
    }
    drawCircle(edge, r - .5f, at, alpha, Stroke(1.dp.toPx()))
}

/** A server's flag as a coin, as on the map. */
@Composable
internal fun Coin(server: Server, size: Dp, modifier: Modifier = Modifier) {
    val flag = rememberCoin(server.land.orEmpty())
    val sign = painterResource(signOf(server))
    val edge = LocalInk.current.flagEdge
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    Canvas(modifier.size(size)) { coin(flag, sign, center, this.size.minDimension / 2, edge, quiet) }
}

/** The shape of a country standing out of a card, as the one in use does on the map. */
@Composable
internal fun Shape(country: Country, size: Dp, top: Color, side: Color, modifier: Modifier) {
    val px = with(LocalDensity.current) { size.roundToPx() }
    val image by produceState(MapArt.shape(country.code, px), country, px) { if (value == null) value = withContext(MapArt.painter) { MapArt.shape(country, px) } }
    Canvas(modifier.size(size)) {
        val shape = image ?: return@Canvas
        for (i in 3 downTo 1) drawImage(shape, Offset(0f, i.dp.toPx()), colorFilter = ColorFilter.tint(side))
        drawImage(shape, colorFilter = ColorFilter.tint(top))
    }
}

/** Goes round once in [ms]. Null with less motion. */
@Composable
private fun round(ms: Int, on: Boolean): State<Float>? {
    val still by Prefs.reduceMotion.collectAsState()
    return if (still || !on) null else rememberInfiniteTransition(label = "round").animateFloat(0f, 360f, infiniteRepeatable(tween(ms, easing = LinearEasing)), label = "round")
}

@Composable
private fun rememberCoin(code: String): ImageBitmap? {
    val context = LocalContext.current
    return remember(code) { flagOf(context, code) }
}

/**
 * A country that can be connected to. During a [race] it's a coin with a light going round it, which unfolds to show the
 * delay as the answer comes in.
 */
@Composable
internal fun Pin(spot: Spot, race: Race?, at: () -> Offset, seen: () -> Float, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val ink = LocalInk.current
    val feel = rememberFeel()
    val press = remember { MutableInteractionSource() }
    val fresh = race?.answered?.firstOrNull { it.land == spot.country.code }
    val lost = race != null && fresh == null && spot.server.id in race.failed
    val waiting = race != null && fresh == null && !lost
    val lead = fresh != null && race.answered.first() === fresh
    val delay = if (race == null) spot.server.real.answered else fresh?.real.answered
    val still by Prefs.reduceMotion.collectAsState()
    val open = animateFloatAsState(if (delay != null && spot.side != null) 1f else 0f, if (still) snap() else spring(.72f, 340f), label = "pin")
    val fill by animateColorAsState(if (lead) scheme.primary else if (ink.dark) scheme.surfaceContainerHighest else Color.White, tween(250, easing = Ease), label = "pin fill")
    val words = if (lead) scheme.onPrimary else if (delay != null && delay >= SLOW) ink.slow else scheme.onSurface
    val unit = if (lead) scheme.onPrimary else scheme.onSurfaceVariant
    val turn = round(1100, waiting)
    val flag = rememberCoin(spot.country.code)
    val sign = painterResource(signOf(spot.server))
    val density = LocalDensity.current
    // The places are worked out for one size, so the words keep to it.
    val fixed = Density(density.density, density.fontScale.coerceAtMost(1.1f))
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.labelMedium.tabular
    val text = remember(delay, words, unit, style, fixed) {
        delay?.let { n ->
            measurer.measure(buildAnnotatedString {
                append(n.toString())
                pushStyle(SpanStyle(unit, style.fontSize * .8f))
                append("\u2009ms")
            }, style.copy(color = words), density = fixed, maxLines = 1)
        }
    }
    val name = flagged(spot.server.name).second
    val said = if (delay != null) iso(name) + ", " + iso(ms(delay)) else iso(name)
    val room = spot.side.box(Offset.Zero)
    Canvas(
        Modifier.absoluteOffset { ((at() + room.topLeft) * density.density).let { IntOffset(it.x.roundToInt(), it.y.roundToInt()) } }
            .size(room.width.dp, room.height.dp)
            .graphicsLayer {
                val s = seen()
                alpha = if (lost) s * .55f else s
                scaleX = .6f + .4f * s
                scaleY = scaleX
                transformOrigin = TransformOrigin(-room.left / room.width, -room.top / room.height)
            }
            .squish(press).clickable(press, null, onClickLabel = t("Connect"), role = Role.Button) {
                feel.press()
                onClick()
            }.clearAndSetSemantics { contentDescription = said },
    ) {
        val d = density.density
        val tip = room.topLeft * -d
        val side = spot.side
        if (side == null) {
            val shape = Path().apply { addOval(Rect(tip, (SMALL + 2) * d)) }
            raise(shape, fill, ink.pinEdge, ink.dark)
            coin(flag, sign, tip, SMALL * d, ink.flagEdge, scheme.onSurfaceVariant)
            if (turn != null) drawArc(scheme.primary, turn.value, 100f, false, tip - Offset(1f, 1f) * (SMALL + 2) * d, Size(1f, 1f) * (2 * (SMALL + 2) * d), style = Stroke(2 * d, cap = StrokeCap.Round))
            return@Canvas
        }
        val tall = pill.height * d
        val shut = open.value.coerceIn(0f, 1.1f)
        val wide = tall + ((text?.size?.width ?: 0) + 6 * d) * shut
        val body = when (side) {
            Side.Up -> Rect(Offset(tip.x - wide / 2, tip.y - TAIL * d - tall), Size(wide, tall))
            Side.Down -> Rect(Offset(tip.x - wide / 2, tip.y + TAIL * d), Size(wide, tall))
            Side.Left -> Rect(Offset(tip.x - TAIL * d - wide, tip.y - tall / 2), Size(wide, tall))
            Side.Right -> Rect(Offset(tip.x + TAIL * d, tip.y - tall / 2), Size(wide, tall))
        }
        raise(outline(body, tall / 2, side, tip, 8 * d, TAIL * d), fill, if (lead) scheme.primary else ink.pinEdge, ink.dark)
        val c = Offset(body.left + tall / 2, body.center.y)
        coin(flag, sign, c, COIN * d, ink.flagEdge, scheme.onSurfaceVariant)
        if (turn != null) drawArc(scheme.primary, turn.value, 100f, false, c - Offset(1f, 1f) * (COIN + 3) * d, Size(1f, 1f) * (2 * (COIN + 3) * d), style = Stroke(2 * d, cap = StrokeCap.Round))
        if (text != null && shut > .4f) drawText(text, topLeft = Offset(c.x + (COIN + 6) * d, body.center.y - text.size.height / 2f), alpha = ((shut - .4f) / .6f).coerceIn(0f, 1f))
    }
}

/**
 * The balloon over the country in use. The ring round its flag runs while a connection is being made, closes once there is
 * one, and falls apart when it's lost.
 */
@Composable
internal fun Balloon(country: Country, way: Track, clear: Rect, at: () -> Offset) {
    val scheme = MaterialTheme.colorScheme
    val ink = LocalInk.current
    val still by Prefs.reduceMotion.collectAsState()
    val turn = round(1200, way == Track.Reaching || way == Track.Broken)
    val closed by animateFloatAsState(if (way == Track.Open) 1f else 0f, if (still) snap() else tween(600, easing = FastOutSlowInEasing), label = "ring")
    val badge by animateFloatAsState(if (way == Track.Open || way == Track.Cut) 1f else 0f, if (still) snap() else spring(.55f, 420f), label = "badge")
    val tone = when (way) {
        Track.Cut -> ink.failed
        Track.Broken -> ink.slow
        else -> scheme.primary
    }
    val flag = rememberCoin(country.code)
    val sign = painterResource(R.drawable.ic_globe_alt)
    val check = painterResource(R.drawable.ic_check_micro)
    val cross = painterResource(R.drawable.ic_x_mark)
    val land = remember { Animatable(1f) }
    val was = remember { arrayOf(country.code) }
    LaunchedEffect(country.code) {
        if (was[0] == country.code || still) return@LaunchedEffect
        was[0] = country.code
        land.snapTo(0f)
        land.animateTo(1f, spring(.58f, 210f, .001f))
    }
    val fill = if (ink.dark) scheme.surfaceContainerHighest else Color.White
    val k = grown(clear)
    val density = LocalDensity.current.density
    val box = Size(2 * BODY + 12, 2 * BODY + STAND + 12)
    Canvas(
        Modifier.absoluteOffset { (at() - Offset(box.width / 2, box.height - 6) * density).let { IntOffset(it.x.roundToInt(), it.y.roundToInt()) } }.size(box.width.dp, box.height.dp)
            .graphicsLayer {
                transformOrigin = TransformOrigin(.5f, (box.height - 6) / box.height)
                scaleX = k * (.4f + .6f * land.value)
                scaleY = scaleX
                alpha = (land.value * 3).coerceIn(0f, 1f)
            },
    ) {
        val d = density
        val tip = Offset(size.width / 2, size.height - 6 * d)
        val c = tip - Offset(0f, (STAND + BODY) * d)
        drawOval(Color.Black.copy(alpha = .28f), tip - Offset(7 * d, 1.5f * d), Size(14 * d, 5 * d))
        raise(outline(Rect(c, BODY * d), BODY * d, Side.Up, tip, 11 * d, (STAND + 1.5f) * d), fill, ink.pinEdge, ink.dark)
        coin(flag, sign, c, 17.5f * d, ink.flagEdge, scheme.onSurfaceVariant)
        val r = 21.25f * d
        val ring = Stroke(3 * d, cap = StrokeCap.Round)
        fun arc(from: Float, sweep: Float, color: Color) = drawArc(color, from, sweep, false, c - Offset(r, r), Size(2 * r, 2 * r), style = ring)
        drawCircle(scheme.onSurface.copy(alpha = .1f), r, c, style = ring)
        when (way) {
            Track.Reaching -> arc((turn?.value ?: 0f) - 90, 110f, tone)
            Track.Broken -> for (i in 0..2) arc((turn?.value ?: 0f) / 3 + i * 120, 62f, tone)
            Track.Cut -> arc(0f, 360f, tone)
            else -> {}
        }
        if (closed > 0f) arc(-90f, 360 * closed, scheme.primary)
        if (badge > .01f) {
            val b = c + Offset(16.5f * d, 16.5f * d)
            val s = badge
            drawCircle(fill, 10 * d * s, b)
            drawCircle(tone, 8 * d * s, b)
            val g = 11 * d * s
            translate(b.x - g / 2, b.y - g / 2) { with(if (way == Track.Cut) cross else check) { draw(Size(g, g), 1f, ColorFilter.tint(if (way == Track.Cut) scheme.onError else scheme.onPrimary)) } }
        }
    }
}

/** Where the phone is: the other end of the way. */
@Composable
internal fun Phone(tone: Color, at: () -> Offset) {
    val scheme = MaterialTheme.colorScheme
    val ink = LocalInk.current
    val sign = painterResource(R.drawable.ic_device_phone_mobile)
    val density = LocalDensity.current.density
    val fill = if (ink.dark) scheme.surfaceContainerHighest else Color.White
    Canvas(Modifier.absoluteOffset { (at() - Offset(18f, 18f) * density).let { IntOffset(it.x.roundToInt(), it.y.roundToInt()) } }.size(36.dp)) {
        raise(Path().apply { addOval(Rect(center, 13 * density)) }, fill, ink.pinEdge, ink.dark)
        drawCircle(tone, 11.5f * density, style = Stroke(1.5f * density))
        val s = 14 * density
        translate(center.x - s / 2, center.y - s / 2) { with(sign) { draw(Size(s, s), 1f, ColorFilter.tint(scheme.onSurface)) } }
    }
}
