// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.annotation.DrawableRes
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.platform.LocalAccessibilityManager
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.dismiss
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tunray.android.R
import app.tunray.android.t
import kotlin.math.hypot
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

enum class Tone(@DrawableRes val icon: Int) { Good(R.drawable.ic_check_circle), Plain(R.drawable.ic_information_circle), Bad(R.drawable.ic_exclamation_triangle) }

/** A short message over the screen. [undo] gives it a button that takes the change back. */
class Note(val title: String, val body: String? = null, val tone: Tone = Tone.Plain, @DrawableRes val icon: Int = tone.icon, val undo: (() -> Unit)? = null)

/** The message that shows now. A new one takes its place at once, so they never queue up. */
class Notes {
    var now by mutableStateOf<Note?>(null)
        private set

    fun show(note: Note) {
        now = note
    }

    fun clear(note: Note) {
        if (now === note) now = null
    }
}

val LocalNotes = staticCompositionLocalOf<Notes?> { null }

/** Shows the messages. They come from the edge they sit at, [top] or bottom, and go with a swipe any way or by themselves. */
@Composable
fun NotesHost(notes: Notes, top: Boolean, modifier: Modifier = Modifier) {
    val sign = if (top) -1 else 1
    AnimatedContent(
        notes.now, modifier, contentAlignment = if (top) Alignment.TopCenter else Alignment.BottomCenter, label = "note",
        transitionSpec = {
            (slideInVertically(spring(.82f, 420f)) { it * sign / 2 } + scaleIn(spring(.82f, 420f), .92f) + fadeIn(tween(140))) togetherWith
                (fadeOut(tween(140)) + scaleOut(tween(160), .94f) + slideOutVertically(tween(180)) { it * sign / 3 }) using null
        },
    ) { note -> if (note != null) NoteCard(note) { notes.clear(note) } }
}

@Composable
private fun NoteCard(note: Note, onGone: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val feel = rememberFeel()
    val scope = rememberCoroutineScope()
    val at = remember { Animatable(Offset.Zero, Offset.VectorConverter) }
    var held by remember { mutableStateOf(false) }
    val stay = (1_900L + 45L * (note.title.length + note.body.orEmpty().length)).coerceIn(2_600, 6_500) + if (note.undo != null) 2_500 else 0
    val access = LocalAccessibilityManager.current
    LaunchedEffect(note, held) {
        if (held) return@LaunchedEffect
        delay(access?.calculateRecommendedTimeoutMillis(stay, containsIcons = true, containsText = true, containsControls = note.undo != null) ?: stay)
        onGone()
    }
    Row(
        Modifier.padding(16.dp, 10.dp).widthIn(max = 440.dp)
            .graphicsLayer {
                translationX = at.value.x
                translationY = at.value.y
                alpha = (1 - hypot(at.value.x, at.value.y) / 260.dp.toPx()).coerceIn(0f, 1f)
            }
            .pointerInput(note) {
                val far = 56.dp.toPx()
                val track = VelocityTracker()
                var past = false
                // Kept here because a snap reaches the animation only at its next frame.
                var moved = Offset.Zero
                fun back() {
                    held = false
                    scope.launch { at.animateTo(Offset.Zero, spring(.7f, Spring.StiffnessMedium)) }
                }
                detectDragGestures(
                    onDragStart = { held = true; past = false; moved = at.value; track.resetTracking() }, onDragCancel = ::back,
                    onDragEnd = {
                        val v = track.calculateVelocity()
                        if (moved.getDistance() > far || hypot(v.x, v.y) > 700.dp.toPx() && v.x * moved.x + v.y * moved.y > 0) scope.launch {
                            val way = if (moved.getDistance() > 1f) moved / moved.getDistance() else Offset(0f, 1f)
                            at.animateTo(moved + way * 240.dp.toPx(), tween(150))
                            onGone()
                        } else back()
                    },
                ) { change, by ->
                    change.consume()
                    moved += by
                    track.addPosition(change.uptimeMillis, moved)
                    scope.launch { at.snapTo(moved) }
                    val now = moved.getDistance() > far
                    if (now != past) {
                        past = now
                        if (now) feel.edge()
                    }
                }
            }
            .shadow(10.dp, RoundedCornerShape(26.dp), ambientColor = scheme.scrim.copy(alpha = .5f), spotColor = scheme.scrim.copy(alpha = .5f))
            .background(scheme.surfaceContainerHighest, RoundedCornerShape(26.dp)).border(1.dp, scheme.onSurface.copy(alpha = .07f), RoundedCornerShape(26.dp))
            .heightIn(min = 52.dp).padding(start = 9.dp, top = 8.dp, end = if (note.undo == null) 20.dp else 8.dp, bottom = 8.dp)
            .semantics { liveRegion = LiveRegionMode.Polite; dismiss { onGone(); true } },
        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
    ) {
        val (back, ink) = when (note.tone) {
            Tone.Good -> scheme.primary to scheme.onPrimary
            Tone.Bad -> scheme.errorContainer to scheme.onErrorContainer
            Tone.Plain -> scheme.onSurface.copy(alpha = .1f) to scheme.onSurface
        }
        Box(Modifier.size(grown(36.dp)).background(back, CircleShape), Alignment.Center) { Glyph(note.icon, size = 20.dp, tint = ink) }
        Column(Modifier.weight(1f, fill = false)) {
            Text(note.title, color = scheme.onSurface, style = MaterialTheme.typography.titleSmall, maxLines = 4)
            if (note.body != null) Prose(note.body, color = scheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, maxLines = 6)
        }
        if (note.undo != null) {
            val press = remember { MutableInteractionSource() }
            Box(
                Modifier.squish(press).clip(CircleShape).background(scheme.onSurface.copy(alpha = .1f)).clickable(press, null, role = Role.Button) { feel.step(); note.undo.invoke(); onGone() }.heightIn(min = 48.dp).padding(horizontal = 16.dp),
                Alignment.Center,
            ) { Text(t("Undo"), color = scheme.primary, style = MaterialTheme.typography.labelLarge, maxLines = 1) }
        }
    }
}
