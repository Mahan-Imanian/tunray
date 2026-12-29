// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.annotation.DrawableRes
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
import androidx.compose.runtime.getValue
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
import app.tunray.android.R
import app.tunray.android.engine.Server

/** What the way from the phone to the internet is doing. */
internal enum class Links { Making, Lost, Offline }

/**
 * The phone, the server and the internet, with the two links between them. A light goes along them while they are being
 * made, and the first one is broken when nothing gets through.
 */
@Composable
internal fun WayOut(way: Links, server: Server?, country: String?) {
    val run = pulse(1400, 300, way == Links.Making)
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
        Stop(R.drawable.ic_device_phone_mobile)
        Link(way, 0) { run?.value }
        Stop(server?.let(::signOf) ?: R.drawable.ic_server_stack, country.takeIf { server != null })
        Link(way, 1) { run?.value }
        Stop(R.drawable.ic_globe_alt)
    }
}

@Composable
private fun Stop(@DrawableRes icon: Int, country: String? = null) {
    val scheme = MaterialTheme.colorScheme
    Box(Modifier.size(grown(30.dp)).clip(CircleShape).background(scheme.surfaceContainerHighest), Alignment.Center) {
        if (country != null) Flag(country, grown(20.dp)) else Glyph(icon, size = 18.dp, tint = scheme.onSurface)
    }
}

@Composable
private fun RowScope.Link(way: Links, index: Int, run: () -> Float?) {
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
    }
}
