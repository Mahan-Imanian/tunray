// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.tunray.android.R
import app.tunray.android.ago
import app.tunray.android.bytes
import app.tunray.android.engine.Activity
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Health
import app.tunray.android.engine.Outcome
import app.tunray.android.engine.Phase
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.json
import app.tunray.android.flagged
import app.tunray.android.iso
import app.tunray.android.ms
import app.tunray.android.t
import kotlinx.serialization.json.decodeFromJsonElement

@Composable
fun ConnectionScreen(model: AppModel) {
    val s by Engine.state.collectAsState()
    val activity by Engine.activity.collectAsState()
    LaunchedEffect(Unit) { model.run { Engine.activity.value = json.decodeFromJsonElement<List<Activity>>(Engine.request("get_activity")).sortedByDescending { it.last } } }
    ConnectionContent(model, s, activity)
}

@Composable
fun ConnectionContent(model: AppModel, s: Snapshot, activity: List<Activity>) = Column(Modifier.fillMaxSize()) {
    val context = LocalContext.current
    TopBar(t("Connection health"), model::back)
    val live = s.servers.firstOrNull { it.id == s.conn.liveId }
    if (s.conn.phase != Phase.On || live == null) {
        Empty(R.drawable.ic_health, t("Not connected"), t("Connect, and its checks and data use show up here."))
        return@Column
    }
    Column(Modifier.weight(1f).align(Alignment.CenterHorizontally).widthIn(max = 720.dp).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
        Panel {
            Checks(s.health, Modifier.fillMaxWidth().cell())
            SettingRow(flagged(live.name).second, trailing = { ServerFlag(live, 32.dp) })
            s.conn.exit?.let { exit -> SettingRow(t("Your address on the internet"), note = iso(exit.ip), trailing = { Glyph(R.drawable.ic_document_duplicate, tint = MaterialTheme.colorScheme.onSurfaceVariant) }) { copy(context, exit.ip) } }
        }
        s.conn.traffic?.let { total ->
            SectionTitle(t("Data used by this connection"))
            Panel {
                SettingRow(t("Download@traffic"), note = iso(bytes(total.down)), icon = R.drawable.ic_arrow_down_tray)
                SettingRow(t("Upload"), note = iso(bytes(total.up)), icon = R.drawable.ic_arrow_up_tray)
            }
        }
        val top = activity.groupBy { it.host }.map { (host, all) -> host to all.sumOf { it.count } }.sortedByDescending { it.second }.take(5)
        if (top.isNotEmpty()) {
            SectionTitle(t("Sites used most"))
            Panel { for ((host, n) in top) SettingRow(iso(host), note = requests(n)) }
        }
        Spacer(Modifier.height(24.dp + roomBelow()))
    }
}

/** The last check large, every check before it as a bar, and what they come to. */
@Composable
private fun Checks(checks: List<Health>, modifier: Modifier) = Column(modifier.padding(16.dp), Arrangement.spacedBy(16.dp)) {
    val type = MaterialTheme.typography
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    val last = checks.lastOrNull()
    val answers = checks.mapNotNull { it.ms }
    Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}, Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(t("Last check"), color = quiet, style = type.labelMedium)
            FlowRow(Modifier, Arrangement.spacedBy(10.dp)) {
                Text(if (last == null) t("None yet") else last.ms?.let { iso(ms(it)) } ?: t("No answer"), Modifier.alignByBaseline(), delayColor(last?.let { Outcome(if (it.ms == null) "failed" else "ok", it.ms) }), style = type.headlineLarge.tabular)
                if (last != null) Text(ago(last.at, System.currentTimeMillis()), Modifier.alignByBaseline(), quiet, style = type.labelMedium)
            }
        }
        Bars(last?.ms, width = 44.dp)
    }
    if (checks.isEmpty()) return@Column
    Delays(checks.takeLast(SLOTS), Modifier.fillMaxWidth().height(56.dp))
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp)) {
        for ((label, value) in listOf(t("Average delay") to if (answers.isEmpty()) "–" else iso(ms(answers.average().toInt())), t("Missed checks") to t("{n} of {total}", "n" to checks.size - answers.size, "total" to checks.size)))
            Column(Modifier.weight(1f).semantics(mergeDescendants = true) {}) {
                Text(label, color = quiet, style = type.labelMedium)
                Text(value, style = type.titleMedium.tabular)
            }
    }
}

private const val SLOTS = 30

/** Each check as a bar, taller when it took longer. One without an answer is a full bar in red, and a dot waits for each one to come. */
@Composable
private fun Delays(checks: List<Health>, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    val mirrored = LocalLayoutDirection.current == LayoutDirection.Rtl
    Canvas(modifier) {
        val most = (checks.mapNotNull { it.ms }.maxOrNull() ?: 1).coerceAtLeast(1)
        val wide = size.width / (SLOTS * 1.6f - .6f)
        repeat(SLOTS) { i ->
            val c = checks.getOrNull(checks.lastIndex - i)
            val x = if (mirrored) i * wide * 1.6f else size.width - i * wide * 1.6f - wide
            val tall = if (c == null) wide else size.height * (c.ms?.let { .12f + .88f * it / most } ?: 1f)
            drawRoundRect(if (c == null) scheme.outlineVariant else if (c.ms == null) scheme.error else scheme.primary, Offset(x, size.height - tall), Size(wide, tall), CornerRadius(wide / 2))
        }
    }
}
