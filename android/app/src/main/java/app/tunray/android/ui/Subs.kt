// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import app.tunray.android.R
import app.tunray.android.SANE_TIME
import app.tunray.android.ago
import app.tunray.android.bytes
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Sub
import app.tunray.android.flagged
import app.tunray.android.groupsOf
import app.tunray.android.iso
import app.tunray.android.planOf
import app.tunray.android.t
import app.tunray.android.unbroken

@Composable
fun SubsScreen(model: AppModel) {
    val s by rememberState { Snapshot(it.servers, subs = it.subs) }
    SubsContent(model, s)
}

@Composable
fun SubsContent(model: AppModel, s: Snapshot) {
    var shown by remember { mutableStateOf<String?>(null) }
    Column(Modifier.fillMaxSize()) {
        TopBar(t("Subscriptions"), { model.back() }) { IconAction(R.drawable.ic_plus, t("Add servers")) { model.adding = true } }
        if (s.subs.isEmpty()) return@Column Empty(R.drawable.ic_rectangle_stack, t("No subscriptions yet"), t("Add one by pasting its address, and its servers stay up to date from then on."), Modifier.padding(bottom = roomBelow())) {
            MainButton(t("Add servers"), icon = R.drawable.ic_plus) { model.adding = true }
        }
        LazyColumn(Modifier.weight(1f).align(Alignment.CenterHorizontally).widthIn(max = 720.dp), contentPadding = PaddingValues(16.dp, 8.dp, 16.dp, roomBelow() + 24.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(s.subs, { it.id }) { sub -> SubCard(model, sub, s.servers.firstOrNull { it.id == sub.entry }) { shown = sub.id } }
            if (s.subs.size > 1) item("all") {
                val busy = s.subs.any { it.updating }
                QuietButton(if (busy) t("Updating…") else t("Update all"), Modifier.fillMaxWidth().padding(top = 6.dp), R.drawable.ic_arrow_path) { if (!busy) model.updateSubs(null) }
            }
        }
    }
    val sub = s.subs.firstOrNull { it.id == shown }
    if (sub != null) groupsOf(s).firstOrNull { it.name == sub.name }?.let { g -> GroupSheet(model, g) { shown = null } }
}

@Composable
private fun SubCard(model: AppModel, sub: Sub, entry: Server?, onOpen: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val type = MaterialTheme.typography
    val press = remember { MutableInteractionSource() }
    val now = System.currentTimeMillis()
    val plan = remember(sub) { planOf(sub, now) }
    Column(
        Modifier.fillMaxWidth().squish(press).clip(RoundedCornerShape(24.dp)).background(scheme.surfaceContainer).clickable(press, null, onClickLabel = t("More for {name}", "name" to iso(sub.name)), role = Role.Button, onClick = onOpen)
            .padding(start = 18.dp, top = 8.dp, end = 6.dp, bottom = 16.dp).semantics(mergeDescendants = true) {},
        Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(unbroken(sub.name), textAlign = readingSide(), style = type.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(listOfNotNull(sub.url.toUri().host?.let { iso(it) }, t("{n} servers", "n" to sub.count)).joinToString(" · "), color = scheme.onSurfaceVariant, style = type.labelMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
            if (sub.updating) Box(Modifier.size(48.dp), Alignment.Center) { Reaching() }
            else IconAction(R.drawable.ic_arrow_path, t("Update {name}", "name" to iso(sub.name)), tint = scheme.primary) { model.updateSubs(sub.id) }
        }
        quota(sub)?.let { (used, total) ->
            val left = 1 - used.toFloat() / total
            Column(Modifier.padding(end = 12.dp), Arrangement.spacedBy(6.dp)) {
                Box(Modifier.fillMaxWidth().height(6.dp).clip(CircleShape).background(scheme.surfaceContainerHighest)) {
                    Box(Modifier.fillMaxWidth((1 - left).coerceIn(.02f, 1f)).fillMaxHeight().clip(CircleShape).background(if (left < .1f) LocalInk.current.slow else scheme.primary))
                }
                Text(t("{used} of {total} used", "used" to iso(bytes(used)), "total" to iso(bytes(total))), color = scheme.onSurfaceVariant, style = type.labelMedium.tabular)
            }
        }
        val left = plan?.days?.let { daysWords(it) }
        val updated = sub.updatedAt?.takeIf { it > SANE_TIME }?.let { t("Updated {when}", "when" to ago(it, now)) }
        val notes = listOfNotNull(left, updated, t("Automatic updates are off").takeIf { !sub.auto }, t("filtered").takeIf { !sub.filter.isNullOrEmpty() })
        if (sub.error != null) Text(t(sub.error), Modifier.padding(end = 12.dp), scheme.error, style = type.labelMedium)
        else if (notes.isNotEmpty()) Text(notes.joinToString(" · "), Modifier.padding(end = 12.dp), scheme.onSurfaceVariant, style = type.labelMedium)
        if (!sub.entry.isNullOrEmpty()) Row(Modifier.clip(CircleShape).background(scheme.primaryContainer).padding(start = 10.dp, top = 6.dp, end = 14.dp, bottom = 6.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Glyph(if (entry?.warp != null) R.drawable.ic_cloud else R.drawable.ic_arrow_right_end_on_rectangle, size = 16.dp, tint = scheme.onPrimaryContainer)
            Text(t("through {name}", "name" to iso(entry?.let { flagged(it.name).second } ?: "?")), color = scheme.onPrimaryContainer, style = type.labelMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}
