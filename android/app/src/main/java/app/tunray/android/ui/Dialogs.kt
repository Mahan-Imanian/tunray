// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tunray.android.shows
import app.tunray.android.t

/** The messages of the screen below a sheet. */
val LocalMessages = staticCompositionLocalOf<SnackbarHostState?> { null }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Sheet(onClose: () -> Unit, title: String, note: String? = null, footer: (@Composable () -> Unit)? = null, content: @Composable ColumnScope.() -> Unit) = ModalBottomSheet(
    onDismissRequest = onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), containerColor = MaterialTheme.colorScheme.surfaceContainerLow, contentColor = MaterialTheme.colorScheme.onSurface,
) {
    CompositionLocalProvider(LocalOnSheet provides true) {
    // A message sent while the sheet is open shows on it, since the one below can't be seen.
    Box {
    Column(Modifier.fillMaxWidth().navigationBarsPadding()) {
        Column(Modifier.padding(horizontal = 16.dp).padding(bottom = 8.dp), Arrangement.spacedBy(2.dp)) {
            Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (note != null) Text(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        val scroll = rememberScrollState()
        Column(Modifier.fillMaxWidth().weight(1f, fill = false).fadeEnd(scroll, MaterialTheme.colorScheme.surfaceContainerLow).verticalScroll(scroll)) {
            content()
            Spacer(Modifier.height(12.dp))
        }
        // The action that keeps the change stays in sight, however long the rest is.
        if (footer != null) Box(Modifier.fillMaxWidth().padding(16.dp, 8.dp, 16.dp, 12.dp)) { footer() }
    }
    LocalMessages.current?.let { SnackbarHost(it, Modifier.align(Alignment.BottomCenter).navigationBarsPadding()) }
    }
    }
}

/** For links, addresses and patterns, which a keyboard must neither correct nor capitalise. */
val exact = KeyboardOptions(KeyboardCapitalization.None, autoCorrectEnabled = false, KeyboardType.Uri, ImeAction.Done)

/** [link] is for an address or a server link: left to right, over several lines, and typed as it is. */
@Composable
fun AskText(title: String, start: String, onClose: () -> Unit, link: Boolean = false, onSave: (String) -> Unit) {
    var text by remember { mutableStateOf(start) }
    val focus = remember { FocusRequester() }
    val save = { onClose(); onSave(text.trim()) }
    LaunchedEffect(Unit) { focus.requestFocus() }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(title, style = MaterialTheme.typography.titleLarge) },
        text = {
            OutlinedTextField(
                // A link is one line however it's pasted.
                text, { text = if (link) it.replace("\n", "") else it }, Modifier.fillMaxWidth().focusRequester(focus), singleLine = !link, maxLines = if (link) 6 else 1, shape = RoundedCornerShape(12.dp),
                textStyle = if (link) MaterialTheme.typography.bodyMedium.copy(textDirection = TextDirection.Ltr, lineBreak = LineBreak.Simple) else LocalTextStyle.current,
                keyboardOptions = if (link) exact else KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions { if (text.isNotBlank()) save() },
            )
        },
        confirmButton = { TextButton({ save() }, enabled = text.isNotBlank()) { Text(t("Save")) } },
        dismissButton = { TextButton(onClose) { Text(t("Cancel")) } },
        containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
    )
}

@Composable
fun Confirm(title: String, note: String?, yes: String, onClose: () -> Unit, onYes: () -> Unit) = AlertDialog(
    onDismissRequest = onClose,
    title = { Text(title, style = MaterialTheme.typography.titleLarge) },
    text = note?.let { { Text(it) } },
    confirmButton = { TextButton({ onClose(); onYes() }) { Text(yes, color = MaterialTheme.colorScheme.error) } },
    dismissButton = { TextButton(onClose) { Text(t("Cancel")) } },
    containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
)

/** A whole number within [range]. */
@Composable
fun AskNumber(title: String, start: Int, range: IntRange, onClose: () -> Unit, onSave: (Int) -> Unit) {
    var text by remember { mutableStateOf(start.toString()) }
    val number = text.toIntOrNull()?.takeIf { it in range }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(title, style = MaterialTheme.typography.titleLarge) },
        text = {
            OutlinedTextField(
                text, { text = it.filter(Char::isDigit).take(4) }, Modifier.fillMaxWidth(), singleLine = true, isError = number == null, shape = RoundedCornerShape(12.dp),
                supportingText = { Text(t("From {least} to {most}", "least" to range.first, "most" to range.last)) },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions { if (number != null) { onClose(); onSave(number) } },
            )
        },
        confirmButton = { TextButton({ if (number != null) { onClose(); onSave(number) } }, enabled = number != null) { Text(t("Save")) } },
        dismissButton = { TextButton(onClose) { Text(t("Cancel")) } },
        containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
    )
}
