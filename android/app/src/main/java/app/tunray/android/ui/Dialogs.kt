// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import app.tunray.android.R
import app.tunray.android.t

val exact = KeyboardOptions(KeyboardCapitalization.None, autoCorrectEnabled = false, KeyboardType.Uri, ImeAction.Done)

/** [link] is for an address or a server link: left to right, over several lines, and typed as it is. */
@Composable
fun AskText(title: String, start: String, onClose: () -> Unit, link: Boolean = false, onSave: (String) -> Unit) {
    var text by remember { mutableStateOf(start) }
    val focus = remember { FocusRequester() }
    val save = { onClose(); onSave(text.trim()) }
    Ask(title, null, t("Save"), onClose, save, enabled = text.isNotBlank()) {
        OutlinedTextField(
            text, { text = if (link) it.replace("\n", "") else it }, Modifier.fillMaxWidth().typed().padding(horizontal = 16.dp).focusRequester(focus), singleLine = !link, maxLines = if (link) 6 else 1, shape = RoundedCornerShape(16.dp),
            textStyle = if (link) MaterialTheme.typography.bodyMedium.copy(textDirection = TextDirection.Ltr, lineBreak = LineBreak.Simple) else LocalTextStyle.current,
            keyboardOptions = if (link) exact else KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions { if (text.isNotBlank()) save() },
        )
        LaunchedEffect(Unit) { focus.requestFocus() }
    }
}

@Composable
fun Confirm(title: String, note: String?, yes: String, onClose: () -> Unit, danger: Boolean = true, onYes: () -> Unit) =
    Ask(title, note, yes, onClose, { onClose(); onYes() }, icon = if (danger) R.drawable.ic_trash else R.drawable.ic_archive_box_arrow_down, danger = danger)

/** A whole number within [range]. */
@Composable
fun AskNumber(title: String, start: Int, range: IntRange, onClose: () -> Unit, onSave: (Int) -> Unit) {
    var text by remember { mutableStateOf(start.toString()) }
    val number = text.toIntOrNull()?.takeIf { it in range }
    val save = { onClose(); onSave(number!!) }
    Ask(title, null, t("Save"), onClose, save, enabled = number != null) {
        OutlinedTextField(
            text, { text = it.filter(Char::isDigit).take(5) }, Modifier.fillMaxWidth().typed().padding(horizontal = 16.dp), singleLine = true, isError = number == null, shape = RoundedCornerShape(16.dp),
            supportingText = { Text(t("From {least} to {most}", "least" to range.first, "most" to range.last)) },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions { if (number != null) save() },
        )
    }
}
