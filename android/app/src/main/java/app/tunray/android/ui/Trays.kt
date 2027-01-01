// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.activity.compose.PredictiveBackHandler
import androidx.annotation.DrawableRes
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.MutatePriority
import androidx.compose.foundation.MutatorMutex
import androidx.compose.foundation.background
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.exclude
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalContext
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.currentCompositionLocalContext
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.dismiss
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import app.tunray.android.R
import app.tunray.android.t
import kotlin.coroutines.cancellation.CancellationException
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

/**
 * What is open over the screen. It is drawn in the app's own window: a window of its own takes Android long enough to
 * open that a tap seems to do nothing. There is one panel, and a step that follows another changes what is in it.
 */
@Stable
class Trays {
    internal val open = mutableStateListOf<Tray>()
    internal val leaving = mutableStateListOf<Tray>()
    val any get() = open.isNotEmpty()
}

internal class Tray(start: Asked) {
    var asked by mutableStateOf(start)
}

internal class Asked(
    val title: String, val note: String?, val mark: (@Composable () -> Unit)?, val closes: Boolean, val footer: (@Composable () -> Unit)?,
    val locals: CompositionLocalContext, val onClose: () -> Unit, val content: @Composable ColumnScope.() -> Unit,
)

val LocalTrays = staticCompositionLocalOf<Trays?> { null }

/** Opens a panel with [title] for as long as this is called. Without [closes] the [footer] has the way out. */
@Composable
fun Sheet(
    onClose: () -> Unit, title: String, note: String? = null, footer: (@Composable () -> Unit)? = null, mark: (@Composable () -> Unit)? = null, closes: Boolean = true,
    content: @Composable ColumnScope.() -> Unit = {},
) {
    val trays = LocalTrays.current ?: return
    val asked = Asked(title, note, mark, closes, footer, currentCompositionLocalContext, onClose, content)
    val tray = remember { Tray(asked) }
    SideEffect { tray.asked = asked }
    DisposableEffect(trays) {
        trays.open += tray
        onDispose {
            trays.open -= tray
            trays.leaving += tray
        }
    }
}

/** A question with its two answers side by side. */
@Composable
fun Ask(
    title: String, note: String?, yes: String, onClose: () -> Unit, onYes: () -> Unit, no: String = t("Cancel"), @DrawableRes icon: Int? = null, danger: Boolean = false, enabled: Boolean = true,
    content: @Composable ColumnScope.() -> Unit = {},
) = Sheet(onClose, title, note, footer = {
    val no = @Composable { m: Modifier -> QuietButton(no, m.heightIn(min = 56.dp), onClick = onClose) }
    val yes = @Composable { m: Modifier -> MainButton(yes, m, enabled = enabled, danger = danger, onClick = onYes) }
    if (largeText()) Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        yes(Modifier.fillMaxWidth())
        no(Modifier.fillMaxWidth())
    } else Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        no(Modifier.weight(1f))
        yes(Modifier.weight(1f))
    }
}, mark = icon?.let { { Mark(it, danger) } }, closes = false, content = content)

@Composable
private fun Mark(@DrawableRes icon: Int, danger: Boolean) {
    val scheme = MaterialTheme.colorScheme
    Box(Modifier.size(44.dp).background(if (danger) scheme.errorContainer else scheme.primaryContainer, RoundedCornerShape(14.dp)), Alignment.Center) {
        Glyph(icon, tint = if (danger) scheme.onErrorContainer else scheme.onPrimaryContainer)
    }
}

/** How far the panel is up: 0 below the screen, 1 in place. Only drawing reads it. */
private class Rise {
    var at by mutableFloatStateOf(0f)
    var tall = 1f
    private val turn = MutatorMutex()

    suspend fun to(end: Float, speed: Float, by: AnimationSpec<Float>) = turn.mutate { animate(at, end, speed, by) { v, _ -> at = v } }
    suspend fun hold() = turn.mutate(MutatePriority.UserInput) {}
    fun drag(by: Float): Float {
        val was = at
        at = (at - by / tall).coerceIn(0f, 1f)
        return (was - at) * tall
    }
}

private val up = spring<Float>(.86f, 520f)
private val down = tween<Float>(170, easing = Ease)

@Composable
internal fun BoxScope.TrayHost(trays: Trays, notes: Notes) {
    if (trays.open.isEmpty() && trays.leaving.isEmpty()) return
    val top = trays.open.lastOrNull() ?: trays.leaving.last()
    val any = trays.any
    val rise = remember { Rise() }
    val tall = remember { Animatable(0f) }
    var want by remember { mutableIntStateOf(0) }
    var let by remember { mutableIntStateOf(0) }
    var speed by remember { mutableFloatStateOf(0f) }
    val scope = rememberCoroutineScope()
    val focus = LocalFocusManager.current
    val keys = LocalInputModeManager.current
    val here = remember { FocusRequester() }

    LaunchedEffect(any, let) {
        val v = speed
        speed = 0f
        rise.to(if (any) 1f else 0f, v, if (any) up else down)
        if (!any) trays.leaving.clear()
    }
    LaunchedEffect(Unit) {
        focus.clearFocus()
        if (keys.inputMode == InputMode.Keyboard) runCatching { here.requestFocus() }
    }
    LaunchedEffect(want) {
        if (tall.value == 0f) tall.snapTo(want.toFloat()) else tall.animateTo(want.toFloat(), spring(1f, 620f))
    }
    fun settle(v: Float) {
        if (rise.at < .72f || v > 900) top.asked.onClose()
        scope.launch {
            // Closing takes until the next frame to be known here.
            withFrameNanos {}
            speed = -v / rise.tall
            let++
        }
    }
    if (any) PredictiveBackHandler { going ->
        try {
            going.collect { rise.at = 1 - .1f * it.progress }
            top.asked.onClose()
        } catch (e: CancellationException) {
            let++
            throw e
        }
    }

    val scheme = MaterialTheme.colorScheme
    val panel = rememberBackdrop()
    Box(
        Modifier.fillMaxSize().drawBehind { drawRect(Color.Black, alpha = (.52f * rise.at).coerceIn(0f, 1f)) }
            .pointerInput(any) { detectTapGestures { if (any) top.asked.onClose() } },
    )
    // A thin gesture bar can lie over the panel. The buttons of older phones can't.
    val bars = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val thin = bars <= 32.dp
    val room = WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)
    val below = if (thin) WindowInsets.ime.only(WindowInsetsSides.Bottom) else WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom)
    val gap = with(LocalDensity.current) { (GAP + if (thin) 0.dp else bars).toPx() }
    val scroll = remember(rise) {
        object : NestedScrollConnection {
            override fun onPreScroll(available: Offset, source: NestedScrollSource) =
                if (available.y < 0 && rise.at < 1f && source == NestedScrollSource.UserInput) Offset(0f, rise.drag(available.y)) else Offset.Zero
            override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource) =
                if (available.y > 0 && source == NestedScrollSource.UserInput) Offset(0f, rise.drag(available.y)) else Offset.Zero
            override suspend fun onPreFling(available: Velocity): Velocity {
                if (rise.at >= 1f) return Velocity.Zero
                settle(available.y)
                return available
            }
        }
    }
    Box(
        Modifier.align(Alignment.BottomCenter).windowInsetsPadding(room).windowInsetsPadding(below).padding(start = GAP, top = 12.dp, end = GAP, bottom = GAP)
            .widthIn(max = 560.dp).fillMaxWidth()
            .graphicsLayer {
                rise.tall = size.height + gap
                translationY = (1 - rise.at) * rise.tall
                shape = ROUND
                clip = true
            }
            .background(scheme.surfaceContainerLow)
            .pointerInput(Unit) { detectTapGestures {} }
            .nestedScroll(scroll)
            .draggable(rememberDraggableState { rise.drag(it) }, Orientation.Vertical, any, onDragStarted = { rise.hold() }, onDragStopped = { settle(it) })
            .testTag("tray").focusRequester(here).focusGroup()
            .semantics { paneTitle = top.asked.title; if (any) dismiss { top.asked.onClose(); true } },
    ) {
        val all = trays.leaving + trays.open
        val seen = all.map { tray ->
            key(tray) {
                val seen = remember { Animatable(if (rise.at == 0f) 1f else 0f) }
                LaunchedEffect(tray === top) {
                    if (tray === top) seen.animateTo(1f, tween(190, 40, Ease)) else {
                        seen.animateTo(0f, tween(90))
                        trays.leaving -= tray
                    }
                }
                seen
            }
        }
        Layout({
            for ((i, tray) in all.withIndex()) key(tray) {
                Box(Modifier.graphicsLayer { alpha = seen[i].value }) { Body(tray.asked, trays.open.size > 1 && tray in trays.open, Modifier.trayFoot(thin)) }
            }
        }, Modifier.under(panel).background(scheme.surfaceContainerLow)) { items, c ->
            val placed = items.map { it.measure(c.copy(minWidth = c.maxWidth, minHeight = 0)) }
            val now = all.indexOf(top)
            want = placed[now].height
            val height = (if (tall.value == 0f) want.toFloat() else tall.value).roundToInt().coerceAtMost(c.maxHeight)
            layout(c.maxWidth, height) { placed.forEachIndexed { i, p -> if (i == now || seen[i].value > 0f) p.placeRelative(0, 0) } }
        }
        // A message sent while the panel is open shows on it.
        if (any) NotesHost(notes, false, Modifier.align(Alignment.BottomCenter).trayFoot(thin).padding(start = NOTE_GAP, end = NOTE_GAP, bottom = NOTE_GAP), panel)
    }
}

@Composable
private fun Modifier.trayFoot(thin: Boolean) = if (thin) windowInsetsPadding(WindowInsets.navigationBars.exclude(WindowInsets.ime).only(WindowInsetsSides.Bottom)) else this

@Composable
private fun Body(a: Asked, back: Boolean, modifier: Modifier) = CompositionLocalProvider(a.locals) {
    val scheme = MaterialTheme.colorScheme
    CompositionLocalProvider(LocalOnSheet provides true, LocalContentColor provides scheme.onSurface) {
        Column(modifier.fillMaxWidth()) {
            Row(Modifier.fillMaxWidth().padding(start = 20.dp, top = 14.dp, end = if (a.closes) 10.dp else 20.dp, bottom = 12.dp), Arrangement.spacedBy(12.dp), if (a.note == null) Alignment.CenterVertically else Alignment.Top) {
                a.mark?.let { Box(Modifier.padding(top = 6.dp)) { it() } }
                Column(Modifier.weight(1f).padding(top = 8.dp, bottom = if (a.note == null) 8.dp else 0.dp), Arrangement.spacedBy(4.dp)) {
                    Text(a.title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge, maxLines = 3, overflow = TextOverflow.Ellipsis)
                    if (a.note != null) Prose(a.note, style = MaterialTheme.typography.bodyMedium, color = scheme.onSurfaceVariant)
                }
                if (a.closes) Box(Modifier.size(48.dp), Alignment.Center) {
                    Box(Modifier.size(36.dp).raised(CircleShape))
                    IconAction(if (back) R.drawable.ic_arrow_left else R.drawable.ic_x_mark, if (back) t("Back") else t("Close"), glyph = 20.dp, onClick = a.onClose)
                }
            }
            val scroll = rememberScrollState()
            Column(Modifier.fillMaxWidth().weight(1f, fill = false).fadeEnd(scroll, scheme.surfaceContainerLow).verticalScroll(scroll)) {
                a.content(this)
                Spacer(Modifier.height(if (a.footer == null) 14.dp else 6.dp))
            }
            if (a.footer != null) Box(Modifier.fillMaxWidth().padding(16.dp, 8.dp, 16.dp, 16.dp)) { a.footer.invoke() }
        }
    }
}

private val GAP = 8.dp
private val ROUND = RoundedCornerShape(32.dp)
