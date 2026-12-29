// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.tunray.android.Prefs
import app.tunray.android.Race
import app.tunray.android.engine.Server
import app.tunray.android.flagged
import app.tunray.android.iso
import app.tunray.android.mbps
import app.tunray.android.ms
import app.tunray.android.t
import app.tunray.android.unbroken
import app.tunray.android.unit
import kotlinx.coroutines.delay

/** How long the winner of a test stays before the buttons come back. */
internal const val REST = 2200L

@Composable
internal fun rememberRace(now: Race?): Race? {
    var last by remember { mutableStateOf<Race?>(null) }
    val feel = rememberFeel()
    LaunchedEffect(now) {
        if (now != null) last = now
        else if (last != null) {
            last = last?.takeIf { it.best != null }?.let { it.copy(done = it.total) }
            if (last != null) feel.found()
            delay(REST)
            last = null
        }
    }
    return now ?: last
}

/** The beat the bars of every server under test move to. It lies still with less motion. */
@Composable
internal fun rememberBeat(on: Boolean): State<Float>? {
    val still by Prefs.reduceMotion.collectAsState()
    if (!on) return null
    if (still) return remember { mutableStateOf(.5f) }
    return rememberInfiniteTransition(label = "beat").animateFloat(0f, 1f, infiniteRepeatable(tween(1000, easing = LinearEasing), RepeatMode.Restart), label = "beat")
}

internal fun Race.title() = if (total > 0) t("Testing {done} of {total}", "done" to done, "total" to total) else t("Testing…")

/** A server's result in the test that runs. */
internal fun Race.result(s: Server) = if (speed) iso("${mbps(s.speed?.bytesPerSec ?: 0)}\u00a0${unit("Mbps")}") else ms(s.real.answered ?: 0)

/** A test while it runs: bars that reach up until it's over, how far it is, and the fastest server so far. A faster one pushes it out. */
@Composable
internal fun RowScope.Testing(race: Race, reach: Dp) {
    val type = MaterialTheme.typography
    val scheme = MaterialTheme.colorScheme
    val won = race.over && race.best != null
    val large = largeText()
    val width = if (large) 22.dp else reach
    if (race.speed && !large) Gauge(race.best?.speed?.bytesPerSec ?: 0, reach + 4.dp) else if (won) Bars(0, width = width) else Reaching(width)
    Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
        Text(if (won) t("Fastest") else race.title(), color = if (race.best == null) scheme.onSurface else scheme.onSurfaceVariant, style = (if (race.best == null) type.titleMedium else type.labelMedium).tabular, maxLines = if (large) 2 else 1, overflow = TextOverflow.Ellipsis)
        AnimatedContent(race.best, Modifier.fillMaxWidth(), {
            (slideInVertically(tween(220, easing = Ease)) { it / 2 } + fadeIn(tween(160))) togetherWith (slideOutVertically(tween(160, easing = Ease)) { -it / 2 } + fadeOut(tween(100)))
        }, contentKey = { it?.id }, label = "leader") { best ->
            if (best == null) return@AnimatedContent
            val name = @Composable { modifier: Modifier -> Text(unbroken(flagged(best.name).second), modifier, textAlign = readingSide(), style = type.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis, autoSize = WholeWords(type.titleMedium.fontSize.value, 12f)) }
            val result = @Composable { Text(race.result(best), color = scheme.primary, style = type.titleMedium.tabular, maxLines = 1, softWrap = false) }
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                ServerFlag(best, grown(26.dp, 1.25f))
                if (large || race.speed && LocalWindowInfo.current.containerDpSize.width < 360.dp) Column(Modifier.weight(1f)) { name(Modifier); result() }
                else {
                    name(Modifier.weight(1f))
                    result()
                }
            }
        }
    }
}
