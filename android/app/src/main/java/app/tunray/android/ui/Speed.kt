// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
package app.tunray.android.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.tunray.android.R
import app.tunray.android.Status
import app.tunray.android.ago
import app.tunray.android.mbps
import app.tunray.android.t
import kotlin.math.log10

/** Where a speed sits on the dial: 1 to 1000 Mbps, spread evenly by tens. */
private fun dial(bytesPerSec: Long): Float {
    val m = bytesPerSec * 8 / 1_000_000.0
    return (log10(m.coerceAtLeast(1.0)) / 3).toFloat().coerceIn(0f, 1f)
}

/** A speed test of the live connection: one tap, a dial that follows the download, and the result it reached. */
@Composable
fun SpeedPanel(model: AppModel, h: HomeState, modifier: Modifier = Modifier) {
    val live = h.s.conn.liveId
    val result = model.speedNow?.takeIf { it.server == live }
    val testing = model.speedTesting
    // While it runs, the tunnel's own download rate is the test's traffic, so the dial moves with it.
    val shown = if (testing) h.speeds.down else result?.bytesPerSec ?: 0
    val needle = remember { Animatable(0f) }
    LaunchedEffect(shown, testing) { needle.animateTo(dial(shown), tween(if (testing) 450 else 900, easing = FastOutSlowInEasing)) }
    Panel(modifier) {
        Row(Modifier.padding(16.dp, 14.dp, 16.dp, 10.dp), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
            Box(Modifier.size(grown(104.dp), grown(84.dp)), Alignment.BottomCenter) {
                Dial(needle.value, testing, Modifier.size(grown(104.dp)))
                Column(Modifier.padding(bottom = 2.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(
                        if (testing || result != null) mbps(shown) else "–",
                        Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                        style = MaterialTheme.typography.titleLarge.tabular, fontWeight = FontWeight.SemiBold,
                    )
                    Text("Mbps", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            Column(Modifier.weight(1f)) {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(t("Speed test"), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
                    AnimatedContent(testing to result, transitionSpec = { fadeIn(tween(180)) togetherWith fadeOut(tween(90)) }, label = "speed note") { (run, r) ->
                        Text(
                            when {
                                run -> t("Downloading through this connection…")
                                r != null -> t("Tested {when}", "when" to ago(r.at, System.currentTimeMillis()))
                                else -> t("How fast this connection downloads")
                            },
                            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
        // Full width under the dial, so long labels in any language stay on one line. It's the main thing to do once connected.
        MainButton(
            if (testing) t("Testing…") else if (result != null) t("Test again") else t("Test speed"),
            Modifier.fillMaxWidth().padding(16.dp, 0.dp, 16.dp, 14.dp).semantics { if (testing) contentDescription = t("Testing…") },
            R.drawable.ic_bolt, enabled = !testing && h.status == Status.On,
        ) { model.testConnection() }
    }
}

@Composable
private fun Dial(value: Float, testing: Boolean, modifier: Modifier) {
    val track = MaterialTheme.colorScheme.surfaceContainerHighest
    val brand = MaterialTheme.colorScheme.primary
    val glow = if (testing) rememberInfiniteTransition(label = "dial").animateFloat(.35f, 1f, infiniteRepeatable(tween(700, easing = LinearEasing), RepeatMode.Reverse), label = "glow").value else 1f
    Canvas(modifier) {
        val stroke = 9.dp.toPx()
        val inset = stroke / 2
        val arc = Size(size.width - stroke, size.width - stroke)
        val start = 150f
        val sweep = 240f
        drawArc(track, start, sweep, false, Offset(inset, inset), arc, style = Stroke(stroke, cap = StrokeCap.Round))
        if (value > 0f) {
            // The canvas is cut short at the bottom, so the dial's centre is set by its width, not the canvas middle.
            val centre = Offset(size.width / 2, size.width / 2)
            rotate(start, pivot = centre) {
                drawArc(
                    Brush.sweepGradient(0f to brand.copy(alpha = .45f), sweep / 360f * value to brand, 1f to brand, center = centre),
                    0f, sweep * value, false, Offset(inset, inset), arc, style = Stroke(stroke, cap = StrokeCap.Round), alpha = glow,
                )
            }
        }
    }
}
