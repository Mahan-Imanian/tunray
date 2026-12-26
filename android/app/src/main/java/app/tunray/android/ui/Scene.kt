// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.ColorFilter
import android.content.res.Resources
import android.graphics.BitmapFactory
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Status
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Height of the pictures and the way out of the tunnel, as shares of their width. */
private const val TALL = 1600f / 1080f
private const val EXIT = .62f

/** How many stretches of tunnel light up before the whole of it is lit. */
private const val WHOLE = 9f

/** The pictures of the tunnel, read away from the main thread so they never hold up a frame. */
object Art {
    private val kept = mutableStateMapOf<Int, ImageBitmap>()

    operator fun get(id: Int) = kept[id]

    /** The first picture is there, so the first screen is whole. */
    val ready get() = kept.isNotEmpty()

    /** The pictures for off, on and blocked. */
    fun set(dark: Boolean) =
        if (dark) listOf(R.drawable.tunnel_off_dark, R.drawable.tunnel_on_dark, R.drawable.tunnel_shut_dark)
        else listOf(R.drawable.tunnel_off_light, R.drawable.tunnel_on_light, R.drawable.tunnel_shut_light)

    fun first(status: Status, dark: Boolean) = set(dark)[if (status == Status.On) 1 else if (status == Status.Blocked) 2 else 0]

    fun load(resources: Resources, id: Int) {
        if (id in kept) return
        val options = BitmapFactory.Options().apply {
            inScaled = false
            inSampleSize = if (resources.displayMetrics.run { minOf(widthPixels, heightPixels) } <= 540) 2 else 1
        }
        val image = BitmapFactory.decodeResource(resources, id, options).asImageBitmap()
        image.prepareToDraw()
        kept[id] = image
    }

    /** Lets go of the pictures the other theme used. */
    fun keep(ids: List<Int>) {
        for (id in kept.keys - ids.toSet()) kept.remove(id)
    }
}

/**
 * The tunnel behind Home. Light runs through it from the phone's end to the far one as the connection is made. It
 * moves only when the state changes, so a connection at rest draws one still picture.
 */
@Composable
fun Scene(status: Status, dark: Boolean, exit: Dp, modifier: Modifier = Modifier) {
    val reduce by Prefs.reduceMotion.collectAsState()
    val resources = LocalResources.current
    val (off, on, shut) = Art.set(dark)

    // Coming back to Home finds the tunnel as it is, without playing the way there again.
    val front = remember { Animatable(if (status == Status.On) WHOLE else 0f) }
    val closed = remember { Animatable(if (status == Status.Blocked) 1f else 0f) }
    LaunchedEffect(status, reduce) {
        launch { closed.animateTo(if (status == Status.Blocked) 1f else 0f, tween(420, easing = FastOutSlowInEasing)) }
        when (status) {
            Status.On -> front.animateTo(WHOLE, tween(700, easing = FastOutSlowInEasing))
            Status.Off, Status.Blocked -> front.animateTo(0f, tween(520, easing = FastOutSlowInEasing))
            Status.Connecting, Status.Reconnecting -> {
                front.animateTo(4f, tween(900, easing = LinearOutSlowInEasing))
                // Short steps with rests between them, so waiting costs the phone little.
                while (!reduce) {
                    for (to in listOf(5f, 6f, 7f, 4f)) {
                        delay(750)
                        front.animateTo(to, tween(180, easing = FastOutSlowInEasing))
                    }
                }
            }
        }
    }
    // A connection that broke looks broken: its light turns from teal to amber.
    val amber by animateFloatAsState(if (status == Status.Reconnecting) 1f else 0f, tween(500, easing = FastOutSlowInEasing), label = "amber")
    val shown = remember { Animatable(if (Art[Art.first(status, dark)] != null) 1f else 0f) }
    LaunchedEffect(dark, status) {
        Art.keep(listOf(off, on, shut))
        withContext(Dispatchers.Default) { Art.load(resources, Art.first(status, dark)) }
        shown.animateTo(1f, tween(260))
        // The rest can wait until the screen has settled, unless the light is about to run.
        if (status == Status.Off) delay(1_500)
        withContext(Dispatchers.Default) { for (id in listOf(off, on)) Art.load(resources, id) }
    }

    val ground = MaterialTheme.colorScheme.background
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    Canvas(modifier.clipToBounds()) {
        val wide = maxOf(size.width, exit.toPx() / EXIT)
        val at = Offset((size.width - wide) / 2, exit.toPx() - EXIT * wide)
        // Only the first picture after a cold start can be late, and it fades in.
        val veil = 1f - shown.value
        scale(if (rtl) -1f else 1f, 1f) {
            val f = front.value
            val c = closed.value
            val tone = if (amber > 0f) ColorFilter.colorMatrix(toAmber(amber)) else null
            val offTone = if (dark) null else deepOff
            if (c < 1f) {
                if (f < WHOLE) picture(Art[off], at, wide, tone = offTone)
                if (f >= WHOLE) picture(Art[on], at, wide, tone = tone)
                else if (f > 0f) {
                    val lit = Art[on]
                    // A dimmer band ahead of the light keeps its edge from looking cut out.
                    clipPath(ring(f + .35f, at, wide), ClipOp.Difference) { picture(lit, at, wide, .45f, tone) }
                    clipPath(ring(f, at, wide), ClipOp.Difference) { picture(lit, at, wide, tone = tone) }
                    // The glow at the end reaches back over the last stretches, so it fades in.
                    if (f > WHOLE - 1.5f) picture(lit, at, wide, (f - WHOLE + 1.5f) / 1.5f, tone)
                }
            }
            if (c > 0f) picture(Art[shut], at, wide, c, if (dark) null else deepShut)
        }
        if (veil > 0f) drawRect(ground, alpha = veil)
        // The picture ends above the foot of a tall screen, so its floor runs into the background.
        val foot = at.y + wide * TALL
        if (foot < size.height + 1) drawRect(Brush.verticalGradient(listOf(ground.copy(alpha = 0f), ground), foot - wide * .4f, foot - 1), Offset(0f, foot - wide * .4f), Size(size.width, wide * .4f + 1))
    }
}

private fun DrawScope.picture(image: ImageBitmap?, at: Offset, wide: Float, alpha: Float = 1f, tone: ColorFilter? = null) = if (image == null) Unit else drawImage(
    image, dstOffset = IntOffset(at.x.roundToInt(), at.y.roundToInt()), dstSize = IntSize(wide.roundToInt(), (wide * TALL).roundToInt()),
    alpha = alpha.coerceIn(0f, 1f), filterQuality = FilterQuality.Low, colorFilter = tone,
)

/** Turns teal into amber by trading its channels. Each row adds up to one, so greys stay grey. */
private fun toAmber(by: Float): ColorMatrix {
    val rest = 1 - by
    return ColorMatrix(floatArrayOf(rest, by, 0f, 0f, 0f, .30f * by, rest + .45f * by, .25f * by, 0f, 0f, by, 0f, rest, 0f, 0f, 0f, 0f, 0f, 1f, 0f))
}

/** Pulls the light theme's pictures away from the white around them: more contrast, and more colour. */
private fun deeper(contrast: Float, colour: Float): ColorFilter {
    val base = 243f * (1 - contrast)
    val (r, g, b) = listOf(.213f, .715f, .072f).map { it * (1 - colour) * contrast }
    val own = colour * contrast
    return ColorFilter.colorMatrix(ColorMatrix(floatArrayOf(r + own, g, b, 0f, base, r, g + own, b, 0f, base, r, g, b + own, 0f, base, 0f, 0f, 0f, 1f, 0f)))
}

private val deepOff = deeper(1.7f, 1.2f)
private val deepShut = deeper(1.6f, 1.5f)

/** The outline of the tunnel this many stretches in, from the same camera and bend the pictures were drawn with. */
private fun ring(n: Float, at: Offset, wide: Float): Path {
    val z = (n + .5f) * 1.7f
    val d = z - .55f
    val x = .5f + .8f * 1.15f * (1 - cos(z * .075f)) / d
    val y = EXIT - .8f * (.75f * (1 - cos(z * .066f)) - .10f) / d
    val half = .8f / d
    val rect = Rect(at.x + (x - half) * wide, at.y + (y - half * 1.18f) * wide, at.x + (x + half) * wide, at.y + (y + half * 1.18f) * wide)
    return Path().apply { addRoundRect(RoundRect(rect, CornerRadius(half * .52f * wide))) }
}
