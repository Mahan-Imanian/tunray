// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.tunray.android.R
import app.tunray.android.ago
import app.tunray.android.bytes
import app.tunray.android.engine.Activity
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Health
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

/** How the connection is doing: its checks, what went through it, and the sites used most. */
@Composable
fun ConnectionContent(model: AppModel, s: Snapshot, activity: List<Activity>) = Column(Modifier.fillMaxSize()) {
    val context = LocalContext.current
    TopBar(t("Connection health"), model::back)
    val live = s.servers.firstOrNull { it.id == s.conn.liveId }
    if (s.conn.phase != Phase.On || live == null) {
        Empty(R.drawable.ic_signal, t("Not connected"), t("Connect, and its checks and data use show up here."))
        return@Column
    }
    Column(Modifier.weight(1f).align(Alignment.CenterHorizontally).widthIn(max = 720.dp).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
        SectionTitle(t("Server"), first = true)
        Panel {
            SettingRow(flagged(live.name).second, trailing = { ServerFlag(live.name, 32.dp) })
            s.conn.exit?.let { exit -> SettingRow(t("Your address on the internet"), note = iso(exit.ip), trailing = { Glyph(R.drawable.ic_document_duplicate, tint = MaterialTheme.colorScheme.onSurfaceVariant) }) { copy(context, exit.ip) } }
        }
        val answers = s.health.mapNotNull { it.ms }
        SectionTitle(t("Checks"))
        Panel {
            val last = s.health.lastOrNull()
            SettingRow(t("Last check"), note = if (last == null) t("None yet") else listOf(last.ms?.let { iso(ms(it)) } ?: t("No answer"), ago(last.at, System.currentTimeMillis())).joinToString(" · "))
            if (answers.isNotEmpty()) SettingRow(t("Average delay"), note = iso(ms(answers.average().toInt())))
            if (s.health.isNotEmpty()) SettingRow(t("Missed checks"), note = t("{n} of {total}", "n" to s.health.size - answers.size, "total" to s.health.size))
            if (answers.size > 2) Delays(s.health.takeLast(40), Modifier.fillMaxWidth().cell().padding(16.dp).height(64.dp))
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

/** Each check as a bar, taller when it took longer. One without an answer is a full bar in red. */
@Composable
private fun Delays(checks: List<Health>, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    val mirrored = LocalLayoutDirection.current == LayoutDirection.Rtl
    Canvas(modifier) {
        val most = checks.mapNotNull { it.ms }.max().coerceAtLeast(1)
        val step = size.width / checks.size.coerceAtLeast(12)
        val wide = (step * .62f).coerceAtMost(14.dp.toPx())
        checks.asReversed().forEachIndexed { i, c ->
            // The newest is at the end of the line.
            val x = if (mirrored) i * step else size.width - i * step - wide
            val tall = size.height * (c.ms?.let { .12f + .88f * it / most } ?: 1f)
            drawRoundRect(if (c.ms == null) scheme.error else scheme.primary, Offset(x, size.height - tall), Size(wide, tall), CornerRadius(wide / 2))
        }
    }
}
