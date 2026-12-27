// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.core.withInfiniteAnimationFrameNanos
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.Matrix
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Race
import app.tunray.android.countryOf
import app.tunray.android.engine.Server
import app.tunray.android.flagged
import app.tunray.android.ms
import app.tunray.android.t
import app.tunray.android.unbroken
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.delay

/** How long the wheel rests on the fastest server before what comes next takes its place. */
private const val REST = 1500L

/** The test that runs, and once it's over its result for a moment. */
@Composable
internal fun rememberRace(now: Race?): Race? {
    var last by remember { mutableStateOf<Race?>(null) }
    LaunchedEffect(now) {
        if (now != null) last = now
        else if (last != null) {
            last = last?.takeIf { it.answered.isNotEmpty() }?.let { it.copy(done = it.total, waiting = emptyList()) }
            delay(REST)
            last = null
        }
    }
    return now ?: last
}

/** How far the test is, and its fastest answer so far. */
@Composable
internal fun RaceHead(race: Race, title: String) = Row(Modifier.height(grown(22.dp)), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
    val lead = race.answered.firstOrNull()
    val type = MaterialTheme.typography
    Text(if (race.over && lead != null) t("Fastest") else title, if (lead == null) Modifier.weight(1f) else Modifier, style = type.titleSmall.tabular, maxLines = 1, softWrap = false)
    if (lead == null) return@Row
    if (largeText()) Spacer(Modifier.weight(1f))
    else Text(unbroken(flagged(lead.name).second), Modifier.weight(1f), MaterialTheme.colorScheme.primary, style = type.titleSmall, textAlign = TextAlign.End, maxLines = 1, overflow = TextOverflow.Ellipsis)
    Text(ms(lead.real.answered ?: 0), color = MaterialTheme.colorScheme.primary, style = type.titleSmall.tabular, maxLines = 1, softWrap = false)
}

/** The servers of a test in the order the wheel shows them: the results as they came in, then those still to come. */
internal class Reel {
    var cards by mutableStateOf<List<Server>>(emptyList())
        private set
    var landed by mutableIntStateOf(0)
        private set

    /** The time of the last frame, in seconds. */
    var clock = 0f
    /** Cards that turn over to another server, with what they showed and when it began. */
    val turned = HashMap<Int, Pair<Server, Float>>()

    fun take(race: Race) {
        val before = cards
        val new = race.arrived.associateByTo(LinkedHashMap()) { it.id }
        val old = cards.take(landed).filter { new.containsKey(it.id) || race.over }.map { new.remove(it.id) ?: it }
        // A result for a card that is already in sight stays on that card.
        val next = cards.drop(landed)
        val line = ArrayList(old)
        val near = next.take(4).map { it.id }
        for (card in next) line += new.remove(card.id) ?: new.keys.firstOrNull { it !in near }?.let(new::remove) ?: break
        line += new.values
        landed = line.size
        val seen = line.mapTo(HashSet()) { it.id }
        cards = line + race.waiting.filter { it.id !in seen }
        if (race.done == 0) turned.clear()
        for (i in cards.indices) if (i in before.indices && i >= landed - 3 && i <= landed + 3 && before[i].id != cards[i].id) turned[i] = before[i] to clock
    }
}

/**
 * The servers of a test as flags on a wheel. Each one gets its delay as it comes past, and in the end the wheel turns
 * back and stops on the fastest.
 */
@Composable
internal fun Wheel(race: Race, modifier: Modifier) {
    val still by Prefs.reduceMotion.collectAsState()
    val context = LocalContext.current
    val scheme = MaterialTheme.colorScheme
    val mirrored = LocalLayoutDirection.current == LayoutDirection.Rtl
    val reel = remember { Reel() }
    remember(race) { reel.take(race) }
    val lead = race.answered.firstOrNull()?.id
    val goal = (if (race.over && lead != null) reel.cards.indexOfFirst { it.id == lead } else reel.landed.coerceAtMost(reel.cards.lastIndex)).coerceAtLeast(0).toFloat()
    val goalNow by rememberUpdatedState(goal)
    val over by rememberUpdatedState(race.over)
    val at = remember { mutableFloatStateOf(goal) }
    val frame = remember { mutableIntStateOf(0) }
    LaunchedEffect(still, goal) { if (still) at.floatValue = goal }
    LaunchedEffect(still) {
        if (still) return@LaunchedEffect
        var before = 0L
        while (true) withInfiniteAnimationFrameNanos { now ->
            val dt = if (before == 0L) 0f else ((now - before) / 1e9f).coerceAtMost(.06f)
            before = now
            reel.clock += dt
            if (reel.turned.isNotEmpty()) {
                reel.turned.values.removeAll { reel.clock - it.second > FLIP }
                frame.intValue++
            }
            val gap = goalNow - at.floatValue
            // Hundreds of answers at once would only be a blur.
            if (gap > LONGEST) at.floatValue = goalNow - LONGEST
            else if (abs(gap) > .001f) at.floatValue += gap * (1 - exp(-dt / if (over) .33f else .11f))
        }
    }
    val measurer = rememberTextMeasurer(24)
    val small = MaterialTheme.typography.labelMedium.tabular.copy(textDirection = TextDirection.Ltr, fontWeight = FontWeight.Bold)
    val plain = painterResource(R.drawable.ic_server_stack)
    val edge = LocalInk.current.flagEdge
    val shape = remember { Path() }
    val lens = remember { Matrix() }
    Canvas(modifier) {
        frame.intValue
        val cards = reel.cards
        val near = at.floatValue
        val steady = Density(density, 1f)
        val span = ceil(REACH / TURN).toInt()
        for (i in (near.toInt() - span..near.toInt() + span + 1).filter { it in cards.indices }.sortedByDescending { abs(it - near) }) {
            val turn = (i - near) * TURN
            if (abs(turn) >= REACH) continue
            val flip = reel.turned[i]?.let { (old, since) -> old to ((reel.clock - since) / FLIP).coerceIn(0f, 1f) }
            val server = if (flip != null && flip.second < .5f) flip.first else cards[i]
            val done = i < reel.landed && server === cards[i]
            val delay = server.real.answered.takeIf { done }
            val scale = cos(turn) * .86f + (1 - abs(i - near)).coerceAtLeast(0f) * .2f
            val side = (if (mirrored) -turn else turn)
            val clear = ((REACH - abs(turn)) * 2).coerceAtMost(1f) * if (done && delay == null) .3f else 1f
            val x = size.width / 2 + sin(side) * (size.width / 2 - 6.dp.toPx())
            val y = 20.dp.toPx()
            withTransform({
                translate(x, y)
                scale(scale, scale, Offset.Zero)
            }) {
                val said = if (delay != null) delay.toString() else if (done) "×" else null
                if (said != null) {
                    val text = measurer.measure(said, small, density = steady)
                    drawText(text, if (server.id == lead) scheme.primary else scheme.onSurfaceVariant, Offset(-text.size.width / 2f, 26.dp.toPx() - text.size.height / 2f), clear)
                }
                // The card stands on the wheel, so the far edge is smaller.
                val angle = side * .8f
                lens.reset()
                lens[0, 0] = cos(angle) * (flip?.let { abs(1 - 2 * it.second) } ?: 1f).coerceAtLeast(.02f)
                lens[0, 3] = sin(angle) / 300.dp.toPx()
                withTransform({ transform(lens) }) {
                    val box = Rect(Offset(-23.dp.toPx(), -17.dp.toPx()), Size(46.dp.toPx(), 34.dp.toPx()))
                    val round = CornerRadius(7.dp.toPx())
                    val flag = flagOf(context, countryOf(server.name))
                    if (flag == null) {
                        drawRoundRect(scheme.surfaceContainerHighest, box.topLeft, box.size, round, alpha = clear)
                        val icon = 22.dp.toPx()
                        translate(-icon / 2, -icon / 2) { with(plain) { draw(Size(icon, icon), clear, ColorFilter.tint(scheme.onSurfaceVariant)) } }
                    } else {
                        shape.rewind()
                        shape.addRoundRect(RoundRect(box, round))
                        clipPath(shape) { drawImage(flag, dstOffset = IntOffset(box.left.roundToInt(), box.top.roundToInt()), dstSize = IntSize(box.width.roundToInt() + 1, box.height.roundToInt() + 1), alpha = clear) }
                        drawRoundRect(edge, box.topLeft, box.size, round, Stroke(1.dp.toPx()), clear)
                    }
                }
            }
        }
    }
}

/** How far apart two cards are on the wheel, and how far round it is still seen, in radians. */
private const val TURN = .46f
private const val REACH = 1.5f
private const val LONGEST = 14f

/** How long a card takes to turn over, in seconds. */
private const val FLIP = .22f
