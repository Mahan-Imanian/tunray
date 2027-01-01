// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.annotation.DrawableRes
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.EnterExitState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.material3.Icon
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.res.painterResource
import androidx.compose.animation.core.withInfiniteAnimationFrameMillis
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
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
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.platform.LocalAccessibilityManager
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.dismiss
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.tunray.android.R
import app.tunray.android.t
import kotlin.math.hypot
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

enum class Tone(@DrawableRes val icon: Int) { Good(R.drawable.ic_check_circle), Plain(R.drawable.ic_information_circle), Bad(R.drawable.ic_exclamation_triangle) }

/** A short message over the screen. [undo] gives it a button that takes the change back, or does what [act] says. */
class Note(val title: String, val body: String? = null, val tone: Tone = Tone.Plain, @DrawableRes val icon: Int = tone.icon, val act: String? = null, val undo: (() -> Unit)? = null)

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

/** Closing takes its time to start and to land, so the eye can follow the message home. */
private val Home = CubicBezierEasing(.45f, 0f, .1f, 1f)
private const val HOMEWARD = 440

/**
 * Shows the messages as part of what's already there: at the [top] one unfolds from TunRay's mark and folds back into it,
 * elsewhere one rises out of the edge below it. [inside] keeps its words clear of that edge. A tap or a swipe sends it back.
 */
@Composable
fun NotesHost(notes: Notes, top: Boolean, modifier: Modifier = Modifier, inside: Modifier = Modifier) {
    // Taken a moment later, so a message that is there from the start comes in too.
    var shown by remember { mutableStateOf<Note?>(null) }
    LaunchedEffect(notes.now) { shown = notes.now }
    AnimatedContent(
        shown, modifier, contentAlignment = if (top) Alignment.TopStart else Alignment.BottomCenter, label = "note",
        transitionSpec = { fadeIn(tween(60)) togetherWith fadeOut(if (top) tween(80, HOMEWARD) else tween(90, 110)) using null },
    ) { note ->
        val open = transition.animateFloat({ if (targetState == EnterExitState.Visible) spring(.84f, 420f) else if (top) tween(HOMEWARD, easing = Home) else tween(200, easing = Ease) }, "open") { if (it == EnterExitState.Visible) 1f else 0f }
        if (note != null) NoteCard(note, top, open, inside) { notes.clear(note) }
    }
}

/** A round button at the start when [open] is 0, everything at 1. */
private class Unfold(private val open: Float, private val start: Float) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline {
        val wide = (start + (size.width - start) * open).coerceIn(0f, size.width)
        val left = if (layoutDirection == LayoutDirection.Rtl) size.width - wide else 0f
        val tall = (start + (size.height - start) * open).coerceIn(0f, size.height)
        return Outline.Rounded(RoundRect(left, 0f, left + wide, tall, CornerRadius(start / 2)))
    }
}

@Composable
private fun NoteCard(note: Note, top: Boolean, open: State<Float>, inside: Modifier, onGone: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val feel = rememberFeel()
    val scope = rememberCoroutineScope()
    val at = remember { Animatable(Offset.Zero, Offset.VectorConverter) }
    var held by remember { mutableStateOf(false) }
    var high by remember { mutableIntStateOf(0) }
    val words = Modifier.graphicsLayer { if (top) alpha = (open.value * 2 - 1).coerceIn(0f, 1f) }
    val access = LocalAccessibilityManager.current
    val stay = ((1_900L + 45L * (note.title.length + note.body.orEmpty().length)).coerceIn(2_600, 6_500) + if (note.undo != null) 2_500 else 0)
        .let { access?.calculateRecommendedTimeoutMillis(it, containsIcons = true, containsText = true, containsControls = note.undo != null) ?: it }
    LaunchedEffect(note, held) {
        if (held) return@LaunchedEffect
        delay(stay)
        onGone()
    }
    val fill = if (top) scheme.background else if (LocalOnSheet.current) scheme.surfaceContainerHighest else scheme.surfaceContainer
    val dark = LocalInk.current.dark
    val bad = note.tone == Tone.Bad
    Row(
        (if (top) Modifier.widthIn(max = 460.dp) else Modifier.widthIn(max = 640.dp).fillMaxWidth())
            .onSizeChanged { high = it.height }
            .graphicsLayer {
                // From wherever a finger left it, the message lands on the mark.
                val away = if (top) open.value.coerceIn(0f, 1f) else 1f
                translationX = at.value.x * away
                translationY = at.value.y * away + if (top) 0f else (1 - open.value) * size.height
                if (!top) alpha = (1 - hypot(at.value.x, at.value.y) / 260.dp.toPx()).coerceIn(0f, 1f)
                shape = if (top) Unfold(open.value, 48.dp.toPx()) else RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp)
                if (dark) shadowElevation = 10.dp.toPx() * if (top) open.value.coerceIn(0f, 1f) else 1f
                ambientShadowColor = Color.Black.copy(alpha = .5f)
                spotShadowColor = Color.Black.copy(alpha = .5f)
                clip = true
            }
            .drawBehind {
                if (dark) return@drawBehind drawRect(fill)
                // Without a shadow around it, its own light and shade set it apart from the page.
                val shown = if (top) open.value.coerceIn(0f, 1f) else 1f
                drawRect(Brush.verticalGradient(listOf(lerp(fill, Color.White, shown), lerp(fill, Color(0xFFD3E8E3), shown))))
            }
            .pointerInput(note) { detectTapGestures { onGone() } }
            .pointerInput(note) {
                // The top edge is close, so a swipe up has little room.
                val far = 16.dp.toPx()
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
                        if (moved.getDistance() > far || hypot(v.x, v.y) > 300.dp.toPx() && v.x * moved.x + v.y * moved.y > 0) if (top) onGone() else scope.launch {
                            val way = if (moved.getDistance() > 1f) moved / moved.getDistance() else Offset(0f, 1f)
                            at.animateTo(moved + way * 240.dp.toPx(), tween(150))
                            onGone()
                        } else back()
                    },
                ) { change, by ->
                    change.consume()
                    // It never leaves the edge it belongs to.
                    moved = (moved + by).let { if (top) it else Offset(it.x, it.y.coerceAtLeast(0f)) }
                    track.addPosition(change.uptimeMillis, moved)
                    scope.launch { at.snapTo(moved) }
                    val now = moved.getDistance() > far
                    if (now != past) {
                        past = now
                        if (now) feel.edge()
                    }
                }
            }
            .then(inside).heightIn(min = if (top) 48.dp else 60.dp)
            .padding(start = if (top) 10.dp else 20.dp, top = 8.dp, end = if (note.undo == null) 20.dp else 10.dp, bottom = 8.dp)
            .semantics { liveRegion = LiveRegionMode.Polite; dismiss { onGone(); true } },
        Arrangement.spacedBy(if (top) 12.dp else 14.dp), Alignment.CenterVertically,
    ) {
        val ink = if (bad) scheme.error else if (note.tone == Tone.Good) scheme.primary else scheme.onSurface
        if (top) Icon(
            painterResource(R.drawable.ic_mark), null,
            Modifier.graphicsLayer { translationY = -(high / 2f - 24.dp.toPx()) * (1 - open.value) }.size(grown(28.dp, 1.3f)),
            if (bad) lerp(scheme.onSurface, scheme.error, open.value.coerceIn(0f, 1f)) else scheme.onSurface,
        )
        else if (note.icon == Tone.Good.icon) Tick(ink, open) else Glyph(note.icon, size = 24.dp, tint = ink)
        Column(Modifier.weight(1f, fill = !top).then(words)) {
            Text(note.title, color = scheme.onSurface, style = MaterialTheme.typography.titleMedium, maxLines = 4)
            if (note.body != null) Prose(note.body, color = scheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, maxLines = 6)
        }
        if (note.undo != null) {
            val press = remember { MutableInteractionSource() }
            val left = remember(note) { mutableFloatStateOf(1f) }
            LaunchedEffect(note, held) {
                var from = 0L
                while (!held && left.floatValue > 0) withInfiniteAnimationFrameMillis {
                    if (from == 0L) from = it
                    left.floatValue = 1 - (it - from).toFloat() / stay
                }
            }
            val drain = scheme.primary.copy(alpha = .12f)
            Box(
                words.squish(press).clip(CircleShape).background(scheme.primary.copy(alpha = .06f)).drawBehind {
                    val wide = size.width * left.floatValue.coerceIn(0f, 1f)
                    drawRect(drain, Offset(if (layoutDirection == LayoutDirection.Rtl) size.width - wide else 0f, 0f), Size(wide, size.height))
                }.clickable(press, null, role = Role.Button) { feel.step(); note.undo.invoke(); onGone() }.heightIn(min = 44.dp).padding(horizontal = 20.dp),
                Alignment.Center,
            ) { Text(note.act ?: t("Undo"), color = scheme.primary, style = MaterialTheme.typography.labelLarge, maxLines = 1) }
        }
    }
}

/** A check mark drawn in one stroke as the message comes in. */
@Composable
private fun Tick(color: Color, open: State<Float>) = Canvas(Modifier.size(grown(24.dp))) {
    val unit = size.width / 24
    val a = Offset(4.5f, 12.75f) * unit
    val b = Offset(10.5f, 18.75f) * unit
    val c = Offset(19.5f, 5.25f) * unit
    val done = ((open.value - .3f) / .7f).coerceIn(0f, 1f)
    val short = (done / .35f).coerceAtMost(1f)
    if (done > 0) drawLine(color, a, a + (b - a) * short, 2.25f * unit, StrokeCap.Round)
    if (done > .35f) drawLine(color, b, b + (c - b) * ((done - .35f) / .65f), 2.25f * unit, StrokeCap.Round)
}
