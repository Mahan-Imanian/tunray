// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.vpn

import android.content.Context
import android.content.Intent
import android.net.VpnService
import androidx.compose.runtime.snapshotFlow
import androidx.core.content.ContextCompat
import app.tunray.android.I18n
import app.tunray.android.Prefs
import app.tunray.android.Status
import app.tunray.android.Pick
import app.tunray.android.engine.Engine
import app.tunray.android.statusOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

/** The VPN as the rest of the app sees it: its status, and starting and stopping it. */
object Tunnel {
    /** The interface is open without a connection behind it, so apps have no internet. */
    val held = MutableStateFlow(false)
    /** The service is looking for a server to connect to. */
    val choosing = MutableStateFlow(false)

    private val current = MutableStateFlow(Status.Off)
    val status: StateFlow<Status> = current

    fun watch(context: Context, scope: CoroutineScope) {
        scope.launch {
            combine(Engine.state, held, choosing) { s, held, choosing ->
                val now = statusOf(s.conn, s.health, held)
                if (choosing && (now == Status.Off || now == Status.Blocked)) Status.Connecting else now
            }.collect { current.value = it }
        }
        scope.launch { status.drop(1).collect { QuickTile.refresh(context) } }
        // A pick whose server or group was removed would point at nothing, and Connect would quietly use another.
        scope.launch {
            Engine.state.collect { s ->
                if (s.servers.isEmpty()) return@collect
                val pick = Prefs.pick.value
                val serverGone = pick.server != null && s.servers.none { it.id == pick.server }
                val groupGone = pick.group.isNotEmpty() && s.servers.none { it.group == pick.group }
                if (groupGone) Prefs.set(Pick()) else if (serverGone) Prefs.set(Pick(pick.group))
            }
        }
        scope.launch {
            snapshotFlow { I18n.lang }.drop(1).collect {
                Notify.createChannels(context)
                QuickTile.refresh(context)
            }
        }
    }

    /** Null when Android already lets TunRay run a VPN, otherwise the screen that asks. */
    fun permission(context: Context): Intent? = VpnService.prepare(context)

    fun connect(context: Context) {
        ContextCompat.startForegroundService(context, Intent(context, TunRayVpnService::class.java).setAction(TunRayVpnService.CONNECT))
    }

    fun disconnect(context: Context) {
        Prefs.wanted = false
        if (status.value == Status.Off) return
        context.startService(Intent(context, TunRayVpnService::class.java).setAction(TunRayVpnService.DISCONNECT))
    }
}
