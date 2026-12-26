// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.ui.unit.sp
import androidx.compose.foundation.text.TextAutoSize
import app.tunray.android.ms
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.material3.RadioButton
import android.os.PersistableBundle
import android.content.Context
import android.content.ClipboardManager
import android.content.ClipData
import androidx.compose.runtime.getValue
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.annotation.DrawableRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.tunray.android.Message
import app.tunray.android.R
import app.tunray.android.engine.Outcome
import app.tunray.android.iso
import app.tunray.android.t
import kotlin.math.ceil

@Composable
fun Glyph(@DrawableRes icon: Int, modifier: Modifier = Modifier, size: Dp = 24.dp, tint: Color = LocalContentColor.current) =
    Icon(painterResource(icon), null, modifier.size(grown(size)), tint)

/** Icons grow with the text beside them, up to half again. */
@Composable
fun grown(size: Dp, most: Float = 1.5f) = size * LocalDensity.current.fontScale.coerceIn(1f, most)

@Composable
fun IconAction(@DrawableRes icon: Int, label: String, modifier: Modifier = Modifier, tint: Color = LocalContentColor.current, enabled: Boolean = true, onClick: () -> Unit) =
    IconButton(onClick, modifier.size(48.dp), enabled) { Icon(painterResource(icon), label, Modifier.size(grown(24.dp, 1.3f)), if (enabled) tint else tint.copy(alpha = .38f)) }

/** Puts text on the clipboard. Links hold passwords, so Android is told not to show them in its preview. */
fun copy(context: Context, text: String, secret: Boolean = false) {
    val clip = ClipData.newPlainText("TunRay", text)
    // The name of ClipDescription.EXTRA_IS_SENSITIVE, which older versions leave alone.
    if (secret) clip.description.extras = PersistableBundle().apply { putBoolean("android.content.extra.IS_SENSITIVE", true) }
    context.getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
}

/** A round button of its own, on the screens the menu leads to. */
@Composable
fun RoundAction(@DrawableRes icon: Int, label: String, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Box(Modifier.squish(press).size(48.dp).glass(CircleShape).clickable(press, null, role = Role.Button, onClick = onClick), Alignment.Center) {
        Icon(painterResource(icon), label, Modifier.size(grown(22.dp, 1.25f)))
    }
}

/** The title row of a screen, with a way back on inner pages. */
@Composable
fun TopBar(title: String, onBack: (() -> Unit)? = null, max: Dp = 720.dp, actions: @Composable RowScope.() -> Unit = {}) {
    // On a wide screen the title lines up with the column below it.
    Row(
        Modifier.fillMaxWidth().wrapContentWidth().widthIn(max = max).fillMaxWidth().heightIn(min = if (onBack == null) 56.dp else 64.dp).padding(start = if (onBack == null) 20.dp else 4.dp, end = if (onBack == null) 16.dp else 8.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        if (onBack != null) IconAction(R.drawable.ic_arrow_left, t("Back"), onClick = onBack)
        Text(title, Modifier.weight(1f).semantics { heading() }, style = if (onBack == null) MaterialTheme.typography.headlineLarge else MaterialTheme.typography.headlineSmall, maxLines = 1, overflow = TextOverflow.Ellipsis, autoSize = TextAutoSize.StepBased(18.sp, if (onBack == null) MaterialTheme.typography.headlineLarge.fontSize else MaterialTheme.typography.headlineSmall.fontSize))
        actions()
    }
}

/** A tonal panel. Rows inside it are told apart by space and thin lines, not by more boxes. */
@Composable
fun Panel(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) =
    Column(modifier.fillMaxWidth().glass(RoundedCornerShape(24.dp)), content = content)

/** What the menu covers at the bottom, for a list to leave free at its end. */
@Composable
fun roomBelow() = LocalRoom.current.calculateBottomPadding()

/** Wide enough for two columns of rows. */
@Composable
fun roomy() = LocalWindowInfo.current.containerDpSize.width >= 960.dp

/** Two columns side by side where there is room, one after the other elsewhere. */
@Composable
fun TwoColumns(first: @Composable ColumnScope.() -> Unit, second: @Composable ColumnScope.(alone: Boolean) -> Unit) {
    if (roomy()) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(24.dp)) {
        Column(Modifier.weight(1f), content = first)
        Column(Modifier.weight(1f)) { second(true) }
    } else Column {
        first()
        second(false)
    }
}

/** One of several, picked from a sheet. */
@Composable
fun <T> PickSheet(title: String, note: String?, options: List<Pair<T, String>>, selected: T, onClose: () -> Unit, onPick: (T) -> Unit) = Sheet(onClose, title, note) {
    for ((value, label) in options) Row(
        Modifier.fillMaxWidth().selectable(value == selected, role = Role.RadioButton) {
            onClose()
            onPick(value)
        }.heightIn(min = 56.dp).padding(horizontal = 12.dp, vertical = 4.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        RadioButton(value == selected, null, Modifier.padding(12.dp))
        Text(label, style = MaterialTheme.typography.bodyLarge)
    }
}

@Composable
fun SectionTitle(text: String, first: Boolean = false) = Text(
    text, Modifier.padding(start = 4.dp, top = if (first) 8.dp else 24.dp, bottom = 8.dp).semantics { heading() },
    style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
)

@Composable
fun Line(inset: Dp = 16.dp) = HorizontalDivider(Modifier.padding(start = inset, end = minOf(inset, 16.dp)), 1.dp, MaterialTheme.colorScheme.outlineVariant.copy(alpha = .7f))

@Composable
fun SettingRow(
    title: String,
    modifier: Modifier = Modifier,
    note: String? = null,
    @DrawableRes icon: Int? = null,
    danger: Boolean = false,
    trailing: (@Composable () -> Unit)? = null,
    onClick: (() -> Unit)? = null,
) {
    val color = if (danger) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface
    Row(
        modifier.fillMaxWidth().then(if (onClick != null) Modifier.clickable(role = Role.Button, onClick = onClick) else Modifier)
            .heightIn(min = 56.dp).padding(horizontal = 16.dp, vertical = 12.dp),
        Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
    ) {
        // The icon sits beside the title, not halfway down a note that wraps.
        if (icon != null) {
            val line = with(LocalDensity.current) { MaterialTheme.typography.bodyLarge.lineHeight.toDp() }
            Box(Modifier.align(if (note == null) Alignment.CenterVertically else Alignment.Top).heightIn(min = line), contentAlignment = Alignment.Center) {
                Glyph(icon, tint = if (danger) color else MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Text(title, style = MaterialTheme.typography.bodyLarge, color = color)
            if (note != null) Text(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        if (trailing != null) trailing() else if (onClick != null && !danger) Glyph(R.drawable.ic_chevron_right_mini, size = 20.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
fun SwitchRow(title: String, checked: Boolean, note: String? = null, enabled: Boolean = true, @DrawableRes icon: Int? = null, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().toggleable(checked, enabled, Role.Switch, onValueChange = onChange).heightIn(min = 56.dp).padding(horizontal = 16.dp, vertical = 12.dp),
        Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
    ) {
        val ink = if (enabled) 1f else .38f
        if (icon != null) {
            val line = with(LocalDensity.current) { MaterialTheme.typography.bodyLarge.lineHeight.toDp() }
            Box(Modifier.align(if (note == null) Alignment.CenterVertically else Alignment.Top).heightIn(min = line), contentAlignment = Alignment.Center) {
                Glyph(icon, Modifier.alpha(ink), tint = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        Column(Modifier.weight(1f).alpha(ink), Arrangement.spacedBy(2.dp)) {
            Text(title, style = MaterialTheme.typography.bodyLarge)
            if (note != null) Text(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Switch(checked, null, enabled = enabled, colors = SwitchDefaults.colors(uncheckedTrackColor = MaterialTheme.colorScheme.surfaceContainerHighest))
    }
}

/** Text set so large that things side by side no longer fit. */
@Composable
fun largeText() = LocalDensity.current.fontScale > 1.4f

/** Two to four choices side by side, or stacked when a word would not fit. Long labels wrap between words. */
@Composable
fun <T> Choices(options: List<Pair<T, String>>, selected: T, modifier: Modifier = Modifier, onPick: (T) -> Unit) {
    val shape = RoundedCornerShape(24.dp)
    val track = modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surfaceContainerHighest, shape).padding(4.dp).selectableGroup()
    val choices: @Composable (Modifier) -> Unit = { slot ->
        for ((value, label) in options) {
            val on = value == selected
            Box(
                slot.clip(RoundedCornerShape(20.dp)).background(if (on) MaterialTheme.colorScheme.onSurface else Color.Transparent)
                    .selectable(on, role = Role.RadioButton) { onPick(value) }.heightIn(min = 44.dp).padding(horizontal = 6.dp, vertical = 8.dp),
                Alignment.Center,
            ) {
                Text(label, style = MaterialTheme.typography.labelMedium, textAlign = TextAlign.Center, color = if (on) MaterialTheme.colorScheme.surface else MaterialTheme.colorScheme.onSurface)
            }
        }
    }
    val style = MaterialTheme.typography.labelMedium
    val measurer = rememberTextMeasurer()
    val longest = remember(options, style, measurer) { options.flatMap { it.second.split(' ') }.maxOf { measurer.measure(it, style).size.width } }
    BoxWithConstraints {
        val room = with(LocalDensity.current) { (maxWidth - 4.dp * (options.size + 1)).roundToPx() / options.size - 12.dp.roundToPx() }
        if (largeText() || longest > room) Column(track, Arrangement.spacedBy(4.dp)) { choices(Modifier.fillMaxWidth()) }
        else Row(track.height(IntrinsicSize.Min), Arrangement.spacedBy(4.dp)) { choices(Modifier.weight(1f).fillMaxHeight()) }
    }
}

@Composable
fun MainButton(text: String, modifier: Modifier = Modifier, @DrawableRes icon: Int? = null, enabled: Boolean = true, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    val colors = ButtonDefaults.buttonColors(MaterialTheme.colorScheme.onSurface, MaterialTheme.colorScheme.surface)
    Button(onClick, modifier.squish(press).heightIn(min = 54.dp), enabled, RoundedCornerShape(50), colors, contentPadding = PaddingValues(20.dp, 12.dp), interactionSource = press) { ButtonLabel(text, icon) }
}

/** A button gives a little under the finger and springs back, and keeps no tint once it's let go. */
@Composable
fun Modifier.squish(source: InteractionSource): Modifier {
    val pressed by source.collectIsPressedAsState()
    val scale by animateFloatAsState(if (pressed) .965f else 1f, spring(Spring.DampingRatioMediumBouncy, Spring.StiffnessMedium), label = "squish")
    val focused by source.collectIsFocusedAsState()
    // Only a keyboard, a remote or a switch shows where it is. A touch leaves nothing behind.
    val ring = if (focused && LocalInputModeManager.current.inputMode == InputMode.Keyboard) MaterialTheme.colorScheme.onSurface else null
    return graphicsLayer { scaleX = scale; scaleY = scale }.then(
        if (ring == null) Modifier else Modifier.drawWithContent {
            drawContent()
            drawRoundRect(ring, cornerRadius = CornerRadius(minOf(size.height / 2, 24.dp.toPx())), style = Stroke(2.dp.toPx()))
        },
    )
}

@Composable
fun QuietButton(text: String, modifier: Modifier = Modifier, @DrawableRes icon: Int? = null, enabled: Boolean = true, danger: Boolean = false, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Button(
        onClick, modifier.squish(press).heightIn(min = 48.dp), enabled, RoundedCornerShape(50),
        ButtonDefaults.buttonColors(MaterialTheme.colorScheme.surfaceContainerHighest, if (danger) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface),
        contentPadding = PaddingValues(16.dp, 10.dp), interactionSource = press,
    ) { ButtonLabel(text, icon) }
}

@Composable
private fun ButtonLabel(text: String, @DrawableRes icon: Int?) {
    if (icon != null) {
        Glyph(icon)
        Spacer(Modifier.width(8.dp))
    }
    val lines = remember { arrayOfNulls<TextLayoutResult>(1) }
    Text(
        text, Modifier.hug(lines),
        style = MaterialTheme.typography.labelLarge, textAlign = TextAlign.Center, onTextLayout = { lines[0] = it },
    )
}

/** A wrapped text takes the whole row, which would push the icon away from it. This keeps only its widest line. */
fun Modifier.hug(lines: Array<TextLayoutResult?>) = layout { item, room ->
    val p = item.measure(room)
    val shown = lines[0]
    val width = if (shown == null || shown.lineCount < 2) p.width else (0 until shown.lineCount).maxOf { ceil(shown.getLineRight(it) - shown.getLineLeft(it)).toInt() }.coerceAtMost(p.width)
    layout(width, p.height) { p.place((width - p.width) / 2, 0) }
}

/** Where lines start on this screen, for names whose own direction may differ from it. */
@Composable
fun readingSide() = if (LocalLayoutDirection.current == LayoutDirection.Rtl) TextAlign.Right else TextAlign.Left

/** Text that is always left to right, such as an address, set at the reading side of the screen. */
@Composable
fun Ltr(text: String, modifier: Modifier = Modifier, style: TextStyle, color: Color = Color.Unspecified, overflow: TextOverflow = TextOverflow.Ellipsis) {
    Text(
        text, modifier, color, maxLines = if (largeText()) 2 else 1, overflow = if (largeText()) TextOverflow.Ellipsis else overflow,
        style = style.copy(textDirection = androidx.compose.ui.text.style.TextDirection.Ltr, textAlign = readingSide()),
    )
}

private const val TABULAR = "tnum"

val TextStyle.tabular get() = copy(fontFeatureSettings = TABULAR)

@Composable
fun delayColor(o: Outcome?): Color = when {
    o == null -> MaterialTheme.colorScheme.onSurfaceVariant
    !o.ok -> MaterialTheme.colorScheme.error
    (o.ms ?: 0) < 800 -> LocalSignal.current.goText
    (o.ms ?: 0) < 2000 -> LocalSignal.current.fair
    else -> LocalSignal.current.warnText
}

/** A test result as bars and a number, so it doesn't rest on colour alone. */
@Composable
fun Delay(o: Outcome?, modifier: Modifier = Modifier, signal: Boolean = true, style: TextStyle = MaterialTheme.typography.labelMedium.tabular, tinted: Boolean = false) {
    // On the coloured row of the server in use the usual ink is too faint.
    val color = delayColor(o).let { if (tinted) onTint(it) else it }
    val rest = LocalSignal.current.bar
    val bars = when {
        o?.ok != true -> 0
        (o.ms ?: 0) < 400 -> 4
        (o.ms ?: 0) < 800 -> 3
        (o.ms ?: 0) < 2000 -> 2
        else -> 1
    }
    val text = when {
        o == null -> t("Not tested")
        o.ok -> iso(ms(o.ms ?: 0))
        o.result == "unsupported" -> t("Can't test")
        else -> t("No answer")
    }
    Row(modifier.semantics(mergeDescendants = true) {}, Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        Text(text, color = color, style = style, maxLines = 1)
        if (signal && o?.ok == true) Canvas(Modifier.size(grown(16.dp), grown(12.dp))) {
            val w = size.width * 3 / 16
            val gap = (size.width - 4 * w) / 3
            repeat(4) { i ->
                val h = size.height * (i + 1.6f) / 4.6f
                drawRoundRect(if (i < bars) color else rest, Offset(i * (w + gap), size.height - h), Size(w, h), CornerRadius(w / 2))
            }
        }
    }
}

/** Fades the bottom of a scrolling column and draws a thin edge there while there is more below it. */
@Composable
fun Modifier.fadeEnd(scroll: ScrollState, color: Color = MaterialTheme.colorScheme.background): Modifier {
    val edge = MaterialTheme.colorScheme.outlineVariant
    return drawWithContent {
        drawContent()
        val h = 24.dp.toPx()
        val left = (scroll.maxValue - scroll.value).coerceIn(0, h.toInt()) / h
        if (left > 0) {
            drawRect(Brush.verticalGradient(listOf(color.copy(alpha = 0f), color), size.height - h, size.height), Offset(0f, size.height - h), alpha = left)
            drawLine(edge, Offset(0f, size.height), Offset(size.width, size.height), 1.dp.toPx(), alpha = left)
        }
    }
}

/** Fades the end of a row that scrolls sideways while there is more of it. */
fun Modifier.fadeSide(scroll: ScrollState) = fadeSide { (scroll.maxValue - scroll.value).toFloat() }

/** [more] is how far the row goes on, in pixels. */
fun Modifier.fadeSide(more: () -> Float) = graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }.drawWithContent {
    drawContent()
    val w = 28.dp.toPx()
    val left = more().coerceIn(0f, w) / w
    if (left <= 0) return@drawWithContent
    val rtl = layoutDirection == LayoutDirection.Rtl
    val clear = Color.Black.copy(alpha = 1 - left)
    val (from, to) = if (rtl) w to 0f else size.width - w to size.width
    drawRect(Brush.horizontalGradient(listOf(Color.Black, clear), from, to), blendMode = BlendMode.DstIn)
}

/** Something that went wrong, and what to do about it. */
@Composable
fun Problem(m: Message, modifier: Modifier = Modifier, onClose: (() -> Unit)? = null) = Surface(
    modifier.fillMaxWidth(), MaterialTheme.shapes.large, MaterialTheme.colorScheme.errorContainer, MaterialTheme.colorScheme.onErrorContainer,
) {
    Row(Modifier.padding(start = 16.dp, top = 12.dp, bottom = 14.dp, end = if (onClose == null) 16.dp else 4.dp), Arrangement.spacedBy(12.dp)) {
        Glyph(R.drawable.ic_exclamation_circle_mini, size = 20.dp)
        Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) {
            Text(m.title, style = MaterialTheme.typography.titleSmall)
            m.body?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
            m.detail?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
        }
        if (onClose != null) IconAction(R.drawable.ic_x_mark, t("Dismiss"), onClick = onClose)
    }
}

/** A colour for words on a tint of itself, dark enough to read in the light theme. */
@Composable
fun onTint(color: Color) = if (LocalGlass.current.dark) color else lerp(color, MaterialTheme.colorScheme.onSurface, .35f)

/** An empty list says why it's empty and offers the next step. */
@Composable
fun Empty(@DrawableRes icon: Int, title: String, note: String, modifier: Modifier = Modifier, action: (@Composable () -> Unit)? = null) {
    // A phone on its side has room for the words and the button only.
    val low = LocalWindowInfo.current.containerDpSize.height < 480.dp
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(24.dp, if (low) 8.dp else 40.dp), Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally) {
        if (!low) Box(Modifier.padding(bottom = 8.dp).size(64.dp).background(MaterialTheme.colorScheme.secondaryContainer, CircleShape), Alignment.Center) {
            Glyph(icon, tint = MaterialTheme.colorScheme.onSecondaryContainer)
        }
        Text(title, style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center)
        Text(note, Modifier.widthIn(max = 360.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, textAlign = TextAlign.Center)
        if (action != null) Box(Modifier.padding(top = 12.dp)) { action() }
    }
}

@Composable
fun Tag(text: String, color: Color, modifier: Modifier = Modifier) =
    Surface(modifier, RoundedCornerShape(6.dp), color.copy(alpha = .14f), onTint(color)) { Text(text, Modifier.padding(7.dp, 2.dp), style = MaterialTheme.typography.labelSmall) }

/** A group's name on screen. The engine puts servers that came without a subscription under "Imported". */
fun groupName(name: String) = if (name.isEmpty() || name == "Imported") t("Added by hand") else name
