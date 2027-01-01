// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tunray.android.I18n
import app.tunray.android.R
import app.tunray.android.countryName
import app.tunray.android.countryOf
import app.tunray.android.engine.Outcome
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.flagged
import app.tunray.android.iso
import app.tunray.android.ms
import app.tunray.android.t
import java.text.Collator
import kotlinx.serialization.json.put

/** The countries WARP can come out in besides the user's own, each with the server it would go through. None when the picked one has no server left. */
internal fun warpCountries(s: Snapshot, picked: String): List<Pair<String, Server?>> {
    val by = Collator.getInstance(I18n.locale)
    val there = s.servers.filter { it.warp == null && !it.vpnOnly }.groupBy { it.country ?: countryOf(it.name) }
        .mapNotNull { (code, all) -> if (code == null || code == s.homeCountry) null else code to all.minBy { o -> if (o.real == null) Int.MAX_VALUE - 1 else o.real.ms?.takeIf { !o.real.failed } ?: Int.MAX_VALUE } }
    val gone = if (picked.isEmpty() || there.any { it.first == picked }) emptyList() else listOf(picked to null)
    return (there + gone).sortedWith { a, b -> by.compare(countryName(a.first), countryName(b.first)) }
}

@Composable
internal fun WarpCountryRow(picked: String, home: String?, onClick: () -> Unit) {
    val shown = picked.ifEmpty { home }
    SettingRow(t("WARP country"), note = if (picked.isEmpty()) t("Same as mine") else countryName(picked), icon = R.drawable.ic_globe_alt, trailing = shown?.let { { Flag(it, 32.dp) } }, onClick = onClick)
}

/** One choice for every WARP server. */
@Composable
internal fun WarpCountrySheet(model: AppModel, s: Snapshot, picked: String, onClose: () -> Unit) {
    val there = warpCountries(s, picked)
    Sheet(onClose, t("WARP country"), t("Sites see this country. For another than yours, WARP goes through your fastest server there.")) {
        Panel(Modifier.padding(horizontal = 16.dp).selectableGroup()) {
            fun pick(code: String) {
                onClose()
                if (code != picked) model.setting { put("warp_country", code) }
            }
            Country(s.homeCountry, t("Same as mine"), s.homeCountry?.let(::countryName), null, picked.isEmpty()) { pick("") }
            for ((code, server) in there) Country(
                code, countryName(code), if (server == null) t("You have no server there") else t("through {name}", "name" to iso(flagged(server.name).second)), server?.real, code == picked,
            ) { pick(code) }
        }
        if (there.isEmpty()) Prose(t("To choose another country, add a server there first."), Modifier.padding(20.dp, 12.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
    }
}

@Composable
private fun Country(code: String?, name: String, note: String?, last: Outcome?, on: Boolean, onPick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val feel = rememberFeel()
    Row(
        Modifier.fillMaxWidth().cell().selectable(on, role = Role.RadioButton) { if (!on) feel.step(); onPick() }.heightIn(min = 64.dp).padding(horizontal = 16.dp, vertical = 8.dp),
        Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
    ) {
        Flag(code, 32.dp)
        Column(Modifier.weight(1f)) {
            Text(name, color = if (on) scheme.primary else scheme.onSurface, style = MaterialTheme.typography.bodyLarge)
            if (note != null) Text(note, color = scheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (last != null) Text(last.ms?.takeIf { !last.failed }?.let { iso(ms(it)) } ?: t("No answer"), color = if (last.failed) scheme.error else scheme.onSurfaceVariant, style = MaterialTheme.typography.labelLarge.tabular)
        if (on) Glyph(R.drawable.ic_check_micro, tint = scheme.primary)
    }
}
