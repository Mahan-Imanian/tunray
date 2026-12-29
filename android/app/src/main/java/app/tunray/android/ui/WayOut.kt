// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.annotation.DrawableRes
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.engine.Server

/** What the way from the phone to the internet is doing. */
internal enum class Links { Making, Made, Lost, Offline }

/**
 * The phone, the server and the internet, with the two links between them. A light goes along them while they are being
 * made, they fill up once traffic gets through, and the first one is broken when it doesn't.
 */
@Composable
internal fun WayOut(way: Links, server: Server?, country: String?) {
    val still by Prefs.reduceMotion.collectAsState()
    val filled = remember { Animatable(0f) }
    LaunchedEffect(way) { filled.animateTo(if (way == Links.Made) 1f else 0f, if (still) snap() else tween(750, easing = FastOutSlowInEasing)) }
    val full = filled.value
    val run = pulse(1400, 300, way == Links.Making)
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
        Stop(R.drawable.ic_device_phone_mobile, full > .02f)
        Link(way, 0, { run?.value }) { full }
        Stop(server?.let(::signOf) ?: R.drawable.ic_server_stack, full >= .5f, country.takeIf { server != null })
        Link(way, 1, { run?.value }) { full }
        Stop(R.drawable.ic_globe_alt, full >= .98f)
    }
}

@Composable
private fun Stop(@DrawableRes icon: Int, reached: Boolean, country: String? = null) {
    val scheme = MaterialTheme.colorScheme
    val ground by animateColorAsState(if (reached) scheme.primary else scheme.surfaceContainerHighest, tween(220), label = "stop")
    val ink by animateColorAsState(if (reached) scheme.onPrimary else scheme.onSurface, tween(220), label = "stop ink")
    Box(Modifier.size(grown(30.dp)).clip(CircleShape).background(ground), Alignment.Center) {
        if (country != null) Flag(country, grown(20.dp)) else Glyph(icon, size = 18.dp, tint = ink)
    }
}

@Composable
private fun RowScope.Link(way: Links, index: Int, run: () -> Float?, full: () -> Float) {
    val scheme = MaterialTheme.colorScheme
    val slow = LocalInk.current.slow
    Canvas(Modifier.weight(1f).height(16.dp)) {
        val y = size.height / 2
        val wide = 3.dp.toPx()
        fun at(part: Float) = Offset(if (layoutDirection == LayoutDirection.Rtl) size.width * (1 - part) else size.width * part, y)
        fun line(from: Float, to: Float, color: Color) = drawLine(color, at(from), at(to), wide, StrokeCap.Round)
        val broken = index == 0 && (way == Links.Lost || way == Links.Offline)
        if (broken) {
            line(.02f, .4f, slow)
            line(.6f, .98f, slow.copy(alpha = .4f))
            val r = 4.dp.toPx()
            val c = at(.5f)
            drawLine(slow, c - Offset(r, r), c + Offset(r, r), 2.dp.toPx(), StrokeCap.Round)
            drawLine(slow, c + Offset(r, -r), c + Offset(-r, r), 2.dp.toPx(), StrokeCap.Round)
        } else {
            val gap = 7.dp.toPx()
            drawLine(scheme.onSurfaceVariant.copy(alpha = .4f), at(.03f), at(.97f), wide, StrokeCap.Round, PathEffect.dashPathEffect(floatArrayOf(.1f, gap)))
        }
        val head = run()?.let { it * 2.5f - index }
        if (head != null && head > 0f && head < 1.5f) {
            val from = at((head - .5f).coerceIn(0f, 1f))
            val to = at(head.coerceIn(0f, 1f))
            drawLine(Brush.linearGradient(listOf(scheme.primary.copy(alpha = 0f), scheme.primary), at(head - .5f), at(head)), from, to, wide, StrokeCap.Round)
        }
        val filled = (full() * 2 - index).coerceIn(0f, 1f)
        if (filled > 0f) line(0f, filled, scheme.primary)
    }
}
