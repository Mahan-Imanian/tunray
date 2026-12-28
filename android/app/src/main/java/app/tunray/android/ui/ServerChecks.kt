// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.tunray.android.R
import app.tunray.android.engine.CleanIp
import app.tunray.android.engine.Engine
import app.tunray.android.engine.EngineError
import app.tunray.android.engine.Server
import app.tunray.android.engine.ServiceCheck
import app.tunray.android.engine.json
import app.tunray.android.flagged
import app.tunray.android.iso
import app.tunray.android.ms
import app.tunray.android.t
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.put

private val SERVICES = mapOf("telegram" to "Telegram", "youtube" to "YouTube", "instagram" to "Instagram", "chatgpt" to "ChatGPT")

@Composable
private fun Busy(text: String) = Row(Modifier.padding(20.dp, 12.dp, 20.dp, 24.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
    Reaching()
    Prose(text, style = MaterialTheme.typography.bodyMedium)
}

@Composable
private fun Line(text: String, wrong: Boolean = false) =
    Prose(text, Modifier.padding(20.dp, 8.dp, 20.dp, 20.dp), if (wrong) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)

@Composable
internal fun ServicesSheet(server: Server, onClose: () -> Unit) {
    var got by remember { mutableStateOf<List<ServiceCheck>?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(server.id) {
        try {
            got = json.decodeFromJsonElement<List<ServiceCheck>>(Engine.request("check_services") { put("id", server.id) })
        } catch (e: EngineError) {
            error = e.message
        }
    }
    Sheet(onClose, t("Services"), flagged(server.name).second) { ServicesFound(got, error) }
}

@Composable
internal fun ServicesFound(got: List<ServiceCheck>?, error: String?) {
    error?.let { return Line(t(it), wrong = true) }
    if (got == null) return Busy(t("Checking…"))
    Panel(Modifier.padding(16.dp, 0.dp, 16.dp, 16.dp)) {
        for (c in got) SettingRow(SERVICES[c.service] ?: c.service, note = when (c.reach) {
            "opens" -> t("Opens, {ms}", "ms" to iso(ms(c.ms ?: 0)))
            "refused" -> t("Refuses this country")
            else -> t("Doesn't open")
        }, trailing = {
            when (c.reach) {
                "opens" -> Bars(c.ms, width = 28.dp)
                "refused" -> Glyph(R.drawable.ic_exclamation_circle_mini, tint = LocalInk.current.slow)
                else -> Glyph(R.drawable.ic_x_mark, tint = MaterialTheme.colorScheme.error)
            }
        })
    }
}

@Composable
internal fun CleanIpSheet(server: Server, onMoved: (String) -> Unit, onClose: () -> Unit) {
    var found by remember { mutableStateOf<List<CleanIp>?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var moving by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(server.id) {
        try {
            found = json.decodeFromJsonElement<List<CleanIp>>(Engine.request("scan_clean_ips") { put("id", server.id) })
        } catch (e: EngineError) {
            error = e.message
        } finally {
            // Closed before it was done: the search stops, so opening it again doesn't run two.
            if (found == null && error == null) withContext(NonCancellable) { runCatching { Engine.request("cancel_clean_scan") } }
        }
    }
    moving?.let { ip ->
        LaunchedEffect(ip) {
            try {
                onMoved(Engine.request("use_clean_ip") { put("id", server.id); put("ip", ip) }.idOrNull() ?: server.id)
            } catch (e: EngineError) {
                error = e.message
                moving = null
            }
        }
    }
    Sheet(onClose, t("Clean Cloudflare address for {name}", "name" to iso(flagged(server.name).second)), t("Networks slow or block some Cloudflare addresses and not others. TunRay tries this server at about 100 of them, keeping its domain, and lists the ones it works at.")) {
        CleanFound(found, error, moving) { moving = it }
    }
}

@Composable
internal fun CleanFound(found: List<CleanIp>?, error: String?, moving: String?, onUse: (String) -> Unit) = Column {
    error?.let { Line(t(it), wrong = true) }
    if (found == null) {
        if (error == null) Busy(t("Trying addresses. This takes up to a minute."))
        return@Column
    }
    if (found.isEmpty()) return@Column Line(t("It worked at none of them. The server may not be behind Cloudflare, or it's down. Try again later."))
    Panel(Modifier.padding(16.dp, 0.dp, 16.dp, 16.dp)) {
        for (f in found) SettingRow(iso(f.ip), note = iso(ms(f.ms)), trailing = {
            Row(Modifier, Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
                if (moving == f.ip) Reaching(28.dp) else Bars(f.ms, width = 28.dp)
                Text(t("Use"), color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelLarge)
            }
        }, onClick = { if (moving == null) onUse(f.ip) })
    }
}
