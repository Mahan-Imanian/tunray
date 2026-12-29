// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.content.Context
import android.telephony.TelephonyManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import app.tunray.android.READ_MS
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Snapshot
import app.tunray.android.engine.Speeds
import app.tunray.android.engine.Totals
import app.tunray.android.vpn.Link
import java.util.Locale
import java.util.TimeZone
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.transform

/** How often a screen follows a test. Dozens of answers can come in within a second. */
private const val STEP = 150L

/** The part of the engine's state that a screen shows, at once when something happens and in steps while answers pour in. */
@Composable
fun rememberState(part: (Snapshot) -> Snapshot): State<Snapshot> {
    val now = remember { mutableStateOf(part(Engine.state.value)) }
    LaunchedEffect(Unit) {
        Engine.state.collect {
            now.value = part(it)
            if (it.testing != null) delay(STEP)
        }
    }
    return now
}

/** The numbers that change every second. They are read only where they are written, so nothing else is drawn again. */
@Immutable
data class Flowing(val now: Speeds = Speeds(), val trail: List<Speeds> = emptyList(), val total: Totals? = null, val written: Speeds = now)

@Composable
internal fun rememberFlowing(model: AppModel): State<Flowing> {
    val now = Engine.speeds.collectAsState()
    val (totals, first) = remember { Engine.state.map { it.conn.traffic }.distinctUntilChanged().conflate().transform { emit(it); delay(READ_MS) } to Engine.state.value.conn.traffic }
    val total = totals.collectAsState(first)
    return remember(model) { derivedStateOf { Flowing(model.trail.lastOrNull() ?: now.value, model.trail, total.value, if (model.trail.isEmpty()) now.value else model.written) } }
}

/**
 * The country the phone is in, for the map: of the mobile network, else of the SIM, else of the time zone. None of them
 * needs a permission, and it stays on the phone.
 */
@Composable
internal fun rememberCountry(link: Link): String? {
    val context = LocalContext.current
    return remember(link) { countryOfPhone(context) }
}

private fun countryOfPhone(context: Context): String? {
    val phone = context.getSystemService(TelephonyManager::class.java)
    val zone = runCatching { android.icu.util.TimeZone.getRegion(TimeZone.getDefault().id) }.getOrNull()
    return listOfNotNull(phone?.networkCountryIso, phone?.simCountryIso, zone).firstOrNull { it.length == 2 && it.all(Char::isLetter) }?.uppercase(Locale.ROOT)
}
