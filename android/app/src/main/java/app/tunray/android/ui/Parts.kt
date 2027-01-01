// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.PersistableBundle
import androidx.activity.compose.BackHandler
import androidx.annotation.DrawableRes
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.FocusInteraction
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.text.modifiers.TextAutoSizeLayoutScope
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.State
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.node.CompositionLocalConsumerModifierNode
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.LayoutModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.currentValueOf
import androidx.compose.ui.node.invalidateDraw
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.tunray.android.Message
import app.tunray.android.R
import app.tunray.android.engine.Outcome
import app.tunray.android.iso
import app.tunray.android.ms
import app.tunray.android.t
import kotlin.math.ceil
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

@Composable
fun Glyph(@DrawableRes icon: Int, modifier: Modifier = Modifier, size: Dp = 24.dp, tint: Color = LocalContentColor.current) =
    Icon(painterResource(icon), null, modifier.size(grown(size)), tint)

@Composable
fun grown(size: Dp, most: Float = 1.5f) = size * LocalDensity.current.fontScale.coerceIn(1f, most)

@Composable
fun IconAction(@DrawableRes icon: Int, label: String, modifier: Modifier = Modifier, tint: Color = LocalContentColor.current, enabled: Boolean = true, glyph: Dp = 24.dp, onClick: () -> Unit) =
    IconButton(onClick, modifier.size(48.dp), enabled) { Icon(painterResource(icon), label, Modifier.size(grown(glyph, 1.3f)), if (enabled) tint else tint.copy(alpha = .38f)) }

/** Puts text on the clipboard. Links hold passwords, so Android is told not to show them in its preview. */
fun copy(context: Context, text: String, secret: Boolean = false) {
    val clip = ClipData.newPlainText("TunRay", text)
    // The name of ClipDescription.EXTRA_IS_SENSITIVE, which older versions leave alone.
    if (secret) clip.description.extras = PersistableBundle().apply { putBoolean("android.content.extra.IS_SENSITIVE", true) }
    context.getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
}

/** Running text. Its lines are filled, unless that leaves a last line of a word or two: then all of them come out equally long. */
@Composable
fun Prose(text: String, modifier: Modifier = Modifier, color: Color = Color.Unspecified, textAlign: TextAlign? = null, overflow: TextOverflow = TextOverflow.Clip, maxLines: Int = Int.MAX_VALUE, style: TextStyle = MaterialTheme.typography.bodyMedium) {
    var even by remember(text) { mutableStateOf(false) }
    Text(text, modifier, color, textAlign = textAlign, overflow = overflow, maxLines = maxLines, style = if (even) style.copy(lineBreak = balanced) else style, onTextLayout = { l ->
        if (!even && l.lineCount > 1) {
            fun wide(i: Int) = l.getLineRight(i) - l.getLineLeft(i)
            even = wide(l.lineCount - 1) < .5f * (0 until l.lineCount).maxOf(::wide)
        }
    })
}

@Composable
fun TopBar(title: String, onBack: (() -> Unit)? = null, max: Dp = 720.dp, actions: @Composable RowScope.() -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth().wrapContentWidth().widthIn(max = max).fillMaxWidth().heightIn(min = if (onBack == null) 56.dp else 64.dp).padding(start = if (onBack == null) 20.dp else 4.dp, end = if (onBack == null) 16.dp else 8.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        if (onBack != null) IconAction(R.drawable.ic_arrow_left, t("Back"), onClick = onBack)
        val style = if (onBack == null) MaterialTheme.typography.displaySmall else MaterialTheme.typography.headlineSmall
        Text(title, Modifier.weight(1f).semantics { heading() }, style = style, maxLines = if (onBack == null) 1 else 2, overflow = TextOverflow.Ellipsis, autoSize = WholeWords(style.fontSize.value))
        actions()
    }
}

/** The colour of the rows of a [Panel] around this, or null outside one. */
val LocalCell = compositionLocalOf<Color?> { null }

/** Rows that belong together: each has its own ground, with a thin gap to the next, and the corners are round only at the ends. */
@Composable
fun Panel(modifier: Modifier = Modifier, fill: Color = if (LocalOnSheet.current) MaterialTheme.colorScheme.surfaceContainerHigh else MaterialTheme.colorScheme.surfaceContainer, content: @Composable ColumnScope.() -> Unit) =
    CompositionLocalProvider(LocalCell provides fill) { Column(modifier.fillMaxWidth().clip(RoundedCornerShape(26.dp)).clay(RoundedCornerShape(26.dp), false), content = content) }

/** The ground of one row in a [Panel], with a thin line above every row but the first. */
@Composable
fun Modifier.cell(): Modifier {
    val fill = LocalCell.current ?: return this
    var first by remember { mutableStateOf(true) }
    val line = MaterialTheme.colorScheme.onSurface.copy(alpha = .08f)
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    return onPlaced { first = it.positionInParent().y < 1f }.background(fill).drawBehind {
        val inset = 18.dp.toPx()
        if (!first) drawRect(line, Offset(if (rtl) 0f else inset, 0f), Size(size.width - inset, 1.dp.toPx()))
    }
}

val LocalOnSheet = staticCompositionLocalOf { false }

/** A text field that is a filled pill, for searching a list. [end] holds what belongs to the list, such as its order. */
@Composable
fun SearchField(query: String, hint: String, label: String, modifier: Modifier = Modifier, end: @Composable () -> Unit = {}, onChange: (String) -> Unit) {
    val focus = LocalFocusManager.current
    val style = MaterialTheme.typography.bodyLarge.copy(color = MaterialTheme.colorScheme.onSurface)
    if (query.isNotEmpty()) BackHandler { onChange(""); focus.clearFocus() }
    Row(modifier.fillMaxWidth().heightIn(min = 56.dp).clip(RoundedCornerShape(28.dp)).background(MaterialTheme.colorScheme.surfaceContainerHigh).clay(RoundedCornerShape(28.dp), false).padding(start = 18.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Glyph(R.drawable.ic_magnifying_glass, size = 22.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
        BasicTextField(
            query, onChange, Modifier.weight(1f).typed().padding(horizontal = 12.dp).semantics { contentDescription = label },
            textStyle = style, singleLine = true, cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions { focus.clearFocus() },
            decorationBox = { field ->
                Box(Modifier.heightIn(min = 56.dp), Alignment.CenterStart) {
                    if (query.isEmpty()) Text(hint, color = MaterialTheme.colorScheme.onSurfaceVariant, style = style, maxLines = 1, autoSize = WholeWords(style.fontSize.value))
                    field()
                }
            },
        )
        if (query.isNotEmpty()) IconAction(R.drawable.ic_x_mark, t("Close search")) { onChange(""); focus.clearFocus() }
        end()
    }
}

/** Words on a button: as large as [style] where they fit, else smaller. A word is never broken. */
@Composable
fun Fit(text: String, style: TextStyle, modifier: Modifier = Modifier, lines: Int = 2) =
    Text(text, modifier, LocalContentColor.current, style = style, textAlign = TextAlign.Center, maxLines = lines, autoSize = WholeWords(style.fontSize.value))

internal data class WholeWords(val most: Float, val least: Float = 9f) : TextAutoSize {
    override fun TextAutoSizeLayoutScope.getFontSize(constraints: Constraints, text: AnnotatedString): TextUnit {
        var size = most
        while (size > least) {
            val l = performLayout(constraints, text, size.sp)
            val broken = (0 until l.lineCount - 1).any { i -> l.getLineEnd(i).let { it in 1 until text.length && text[it - 1].isLetterOrDigit() && text[it].isLetterOrDigit() } }
            val cut = l.hasVisualOverflow || l.multiParagraph.didExceedMaxLines || l.isLineEllipsized(l.lineCount - 1) || l.getLineEnd(l.lineCount - 1) < text.length
            if (!broken && !cut) return size.sp
            size -= .5f
        }
        return size.sp
    }
}

@Composable
fun roomBelow() = LocalRoom.current.calculateBottomPadding()

@Composable
fun roomy() = LocalWindowInfo.current.containerDpSize.width >= 960.dp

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

@Composable
fun <T> PickSheet(title: String, note: String?, options: List<Pair<T, String>>, selected: T, onClose: () -> Unit, onPick: (T) -> Unit) = Sheet(onClose, title, note) { Picks(options, selected, onClose, onPick) }

@Composable
fun <T> Picks(options: List<Pair<T, String>>, selected: T, onClose: () -> Unit, onPick: (T) -> Unit) {
    val feel = rememberFeel()
    Panel(Modifier.padding(horizontal = 16.dp).selectableGroup()) {
        for ((value, label) in options) {
            val on = value == selected
            Row(
                Modifier.fillMaxWidth().cell().selectable(on, role = Role.RadioButton) {
                    if (!on) feel.step()
                    onClose()
                    onPick(value)
                }.heightIn(min = 56.dp).padding(horizontal = 16.dp, vertical = 8.dp),
                Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
            ) {
                Text(label, Modifier.weight(1f), if (on) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface, style = MaterialTheme.typography.bodyLarge)
                if (on) Glyph(R.drawable.ic_check_micro, tint = MaterialTheme.colorScheme.primary)
            }
        }
    }
}

@Composable
fun SectionTitle(text: String, first: Boolean = false) = Text(
    text, Modifier.padding(start = 16.dp, top = if (first) 8.dp else 24.dp, bottom = 8.dp).semantics { heading() },
    style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
)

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
        modifier.fillMaxWidth().cell().then(if (onClick != null) Modifier.clickable(role = Role.Button, onClick = onClick) else Modifier)
            .heightIn(min = 64.dp).padding(horizontal = 16.dp, vertical = 12.dp),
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
            if (note != null) Prose(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        if (trailing != null) trailing() else if (onClick != null && !danger) Glyph(R.drawable.ic_chevron_right_mini, size = 20.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
fun SwitchRow(title: String, checked: Boolean, note: String? = null, enabled: Boolean = true, @DrawableRes icon: Int? = null, onChange: (Boolean) -> Unit) {
    val feel = rememberFeel()
    Row(
        Modifier.fillMaxWidth().cell().toggleable(checked, enabled, Role.Switch) { feel.switch(it); onChange(it) }.heightIn(min = 64.dp).padding(horizontal = 16.dp, vertical = 12.dp),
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
            if (note != null) Prose(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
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
    val feel = rememberFeel()
    val scheme = MaterialTheme.colorScheme
    val choices: @Composable (Modifier) -> Unit = { slot ->
        for ((value, label) in options) {
            val on = value == selected
            val press = remember(value) { MutableInteractionSource() }
            Box(
                slot.focusRing(press).then(if (on) Modifier.chosen(RoundedCornerShape(24.dp)) else Modifier)
                    .selectable(on, press, null, role = Role.RadioButton) { if (!on) feel.step(); onPick(value) }.heightIn(min = 48.dp).padding(horizontal = 6.dp, vertical = 8.dp),
                Alignment.Center,
            ) {
                Text(label, style = MaterialTheme.typography.labelMedium, textAlign = TextAlign.Center, color = if (on) chosenInk() else scheme.onSurfaceVariant)
            }
        }
    }
    val style = MaterialTheme.typography.labelMedium
    val measurer = rememberTextMeasurer()
    val longest = remember(options, style, measurer) { options.flatMap { it.second.split(' ') }.maxOf { measurer.measure(it, style).size.width } }
    BoxWithConstraints(modifier.fillMaxWidth().background(scheme.onSurface.copy(alpha = .07f), RoundedCornerShape(27.dp)).padding(3.dp).selectableGroup()) {
        val room = with(LocalDensity.current) { maxWidth.roundToPx() / options.size - 12.dp.roundToPx() }
        if (largeText() || longest > room) Column { choices(Modifier.fillMaxWidth()) }
        else Row(Modifier.height(IntrinsicSize.Min)) { choices(Modifier.weight(1f).fillMaxHeight()) }
    }
}

@Composable
fun MainButton(text: String, modifier: Modifier = Modifier, @DrawableRes icon: Int? = null, enabled: Boolean = true, danger: Boolean = false, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    val scheme = MaterialTheme.colorScheme
    // Its fill is drawn under the button, so the clay lies on it.
    val fill = if (danger) scheme.error else scheme.primary
    val colors = ButtonDefaults.buttonColors(Color.Transparent, if (danger) scheme.onError else scheme.onPrimary)
    Button(onClick, modifier.squish(press).then(if (enabled) Modifier.background(fill, CircleShape).clay(CircleShape, true) else Modifier).heightIn(min = 56.dp), enabled, RoundedCornerShape(50), colors, contentPadding = PaddingValues(20.dp, 12.dp), interactionSource = press) { ButtonLabel(text, icon) }
}

/** What is pressed gives way a little. A row does this without being composed again. */
@Composable
fun Modifier.squish(source: InteractionSource): Modifier = this then PressElement(source, MaterialTheme.colorScheme.onSurface, .965f)

/** Only a keyboard, a remote or a switch shows where it is. A touch leaves nothing behind. */
@Composable
fun Modifier.focusRing(source: InteractionSource): Modifier = this then PressElement(source, MaterialTheme.colorScheme.onSurface, 1f)

private data class PressElement(val source: InteractionSource, val ring: Color, val least: Float) : ModifierNodeElement<PressNode>() {
    override fun create() = PressNode(source, ring, least)
    override fun update(node: PressNode) = node.update(source, ring, least)
}

private class PressNode(private var source: InteractionSource, private var ring: Color, private var least: Float) : Modifier.Node(), LayoutModifierNode, DrawModifierNode, CompositionLocalConsumerModifierNode {
    private val scale = Animatable(1f)
    private var focused by mutableStateOf(false)
    private var following: Job? = null

    override fun onAttach() = follow()

    fun update(source: InteractionSource, ring: Color, least: Float) {
        this.ring = ring
        this.least = least
        if (source !== this.source) {
            this.source = source
            follow()
        }
        invalidateDraw()
    }

    private fun follow() {
        following?.cancel()
        following = coroutineScope.launch {
            var presses = 0
            source.interactions.collect { i ->
                val before = presses
                when (i) {
                    is PressInteraction.Press -> presses++
                    is PressInteraction.Release, is PressInteraction.Cancel -> presses = (presses - 1).coerceAtLeast(0)
                    is FocusInteraction.Focus -> focused = true
                    is FocusInteraction.Unfocus -> focused = false
                }
                if (least < 1f && (before > 0) != (presses > 0)) launch { scale.animateTo(if (presses > 0) least else 1f, spring(Spring.DampingRatioMediumBouncy, Spring.StiffnessMedium)) }
            }
        }
    }

    override fun onDetach() {
        following = null
        focused = false
    }

    override fun MeasureScope.measure(measurable: Measurable, constraints: Constraints): MeasureResult {
        val item = measurable.measure(constraints)
        return layout(item.width, item.height) {
            val by = scale.value
            // Only something that is moving needs a layer of its own.
            if (by == 1f) item.place(0, 0) else item.placeWithLayer(0, 0) {
                scaleX = by
                scaleY = by
            }
        }
    }

    override fun ContentDrawScope.draw() {
        drawContent()
        if (focused && currentValueOf(LocalInputModeManager).inputMode == InputMode.Keyboard) drawRoundRect(ring, cornerRadius = CornerRadius(minOf(size.height / 2, 24.dp.toPx())), style = Stroke(2.dp.toPx()))
    }
}

@Composable
fun QuietButton(text: String, modifier: Modifier = Modifier, @DrawableRes icon: Int? = null, enabled: Boolean = true, danger: Boolean = false, onClick: () -> Unit) {
    val press = remember { MutableInteractionSource() }
    Button(
        onClick, modifier.squish(press).heightIn(min = 48.dp).clay(CircleShape, false), enabled, CircleShape,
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

@Composable
fun readingSide() = if (LocalLayoutDirection.current == LayoutDirection.Rtl) TextAlign.Right else TextAlign.Left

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
    (o.ms ?: 0) < SLOW -> LocalContentColor.current
    else -> LocalInk.current.slow
}

fun delayText(o: Outcome?) = when {
    o == null -> t("Not tested")
    o.ok -> iso(ms(o.ms ?: 0))
    o.result == "unsupported" -> t("Can't test")
    else -> t("No answer")
}

/** A test result as bars and a number, so it doesn't rest on colour alone. */
@Composable
fun Delay(o: Outcome?, modifier: Modifier = Modifier, bars: Boolean = true, style: TextStyle = MaterialTheme.typography.titleSmall, beat: State<Float>? = null) {
    if (beat != null) return Bars(null, modifier.semantics { contentDescription = t("Testing…") }, beat = beat, width = 28.dp)
    Row(modifier.semantics(mergeDescendants = true) {}, Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        if (bars && o?.ok == true) Bars(o.ms)
        Text(delayText(o), color = delayColor(o), style = if (o?.ok == true) style.tabular else MaterialTheme.typography.labelMedium, maxLines = 1)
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

/** Fades the bottom of a column on glass, where no colour could cover it. */
fun Modifier.fadeFoot(scroll: ScrollState) = graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }.drawWithContent {
    drawContent()
    val h = 24.dp.toPx()
    val left = (scroll.maxValue - scroll.value).coerceIn(0, h.toInt()) / h
    if (left > 0) drawRect(Brush.verticalGradient(listOf(Color.Black, Color.Black.copy(alpha = 1 - left)), size.height - h, size.height), blendMode = BlendMode.DstIn)
}

/** Fades what scrolls away at the top, so it slides under what stands there and isn't cut off. [gone] is how far it went, in pixels. */
@Composable
fun Modifier.fadeStart(color: Color = MaterialTheme.colorScheme.background, gone: () -> Float): Modifier = drawWithContent {
    drawContent()
    val h = 20.dp.toPx()
    val part = (gone() / h).coerceIn(0f, 1f)
    if (part > 0) drawRect(Brush.verticalGradient(listOf(color, color.copy(alpha = 0f)), 0f, h), size = Size(size.width, h), alpha = part)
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

@Composable
fun Problem(m: Message, modifier: Modifier = Modifier, onClose: (() -> Unit)? = null) = Surface(
    modifier.fillMaxWidth(), MaterialTheme.shapes.large, MaterialTheme.colorScheme.errorContainer, MaterialTheme.colorScheme.onErrorContainer,
) {
    Row(Modifier.padding(start = 16.dp, top = 12.dp, bottom = 14.dp, end = if (onClose == null) 16.dp else 4.dp), Arrangement.spacedBy(12.dp)) {
        Glyph(R.drawable.ic_exclamation_circle_mini, size = 20.dp)
        Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) {
            Text(m.title, style = MaterialTheme.typography.titleSmall)
            m.body?.let { Prose(it, style = MaterialTheme.typography.bodySmall) }
            m.detail?.let { Prose(it, style = MaterialTheme.typography.bodySmall) }
        }
        if (onClose != null) IconAction(R.drawable.ic_x_mark, t("Dismiss"), onClick = onClose)
    }
}

@Composable
fun onTint(color: Color) = if (LocalInk.current.dark) color else lerp(color, MaterialTheme.colorScheme.onSurface, .35f)

/** Server rows one behind the other, where a list has nothing to show yet. */
@Composable
private fun Rows(@DrawableRes icon: Int) = Box(Modifier.padding(bottom = 16.dp).size(224.dp, 84.dp)) {
    val scheme = MaterialTheme.colorScheme
    Box(Modifier.align(Alignment.TopCenter).size(168.dp, 44.dp).background(scheme.surfaceContainerLow, RoundedCornerShape(16.dp)))
    Box(Modifier.align(Alignment.TopCenter).padding(top = 12.dp).size(196.dp, 48.dp).background(scheme.surfaceContainer, RoundedCornerShape(18.dp)))
    Row(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(56.dp).background(scheme.surfaceContainerHighest, RoundedCornerShape(20.dp)).padding(horizontal = 18.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
        Glyph(icon, tint = scheme.primary)
        Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) {
            for (part in listOf(.7f, .4f)) Box(Modifier.fillMaxWidth(part).height(6.dp).background(scheme.onSurface.copy(alpha = if (part > .5f) .22f else .12f), CircleShape))
        }
        Bars(null)
    }
}

@Composable
fun Empty(@DrawableRes icon: Int, title: String, note: String, modifier: Modifier = Modifier, action: (@Composable () -> Unit)? = null) {
    // A phone on its side has room for the words and the button only.
    val low = LocalWindowInfo.current.containerDpSize.height < 480.dp
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(24.dp, if (low) 8.dp else 40.dp), Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally) {
        if (!low) Rows(icon)
        Text(title, style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center)
        Prose(note, Modifier.widthIn(max = 360.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, textAlign = TextAlign.Center)
        if (action != null) Box(Modifier.padding(top = 12.dp)) { action() }
    }
}

@Composable
fun Tag(text: String, color: Color, modifier: Modifier = Modifier) =
    Surface(modifier, RoundedCornerShape(8.dp), color.copy(alpha = .14f), onTint(color)) { Text(text, Modifier.padding(7.dp, 2.dp), style = MaterialTheme.typography.labelSmall) }

/** A group's name on screen. The engine puts servers that came without a subscription under "Imported". */
fun groupName(name: String) = if (name.isEmpty() || name == "Imported") t("Added by hand") else name
