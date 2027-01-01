// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.vpn

import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.VpnService
import android.util.Log
import androidx.compose.runtime.snapshotFlow
import androidx.core.content.ContextCompat
import app.tunray.android.I18n
import app.tunray.android.Pick
import app.tunray.android.Prefs
import app.tunray.android.Status
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Notice
import app.tunray.android.engine.Sub
import app.tunray.android.statusOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

/** Android's always-on VPN setting for TunRay. Strict also blocks apps while TunRay isn't connected. */
enum class Guard { Unknown, Off, On, Strict }

object Tunnel {
    /** The connection is gone and the interface keeps apps off the internet, whether or not TunRay is trying again. */
    val held = MutableStateFlow(false)
    /** A connect was asked for and the engine hasn't begun it: the service is starting, waiting or picking a server. */
    val choosing = MutableStateFlow(false)

    /** Nothing on the internet answers, so the VPN is closed until something does. */
    val waiting = MutableStateFlow(false)
    /** What happened while nobody was looking and no notification could say so. The app says it once it's opened. */
    var missed: Notice? = null

    /** The user disconnected, from anywhere, and hasn't connected since. */
    val left = MutableStateFlow(false)

    /** Android tells this only to the running service, and only from Android 10. */
    val guard = MutableStateFlow(Guard.Unknown)
    var readGuard: (() -> Unit)? = null

    private val current = MutableStateFlow(Status.Off)
    val status: StateFlow<Status> = current

    fun watch(context: Context, scope: CoroutineScope) {
        scope.launch {
            combine(Engine.state, held, choosing, waiting) { s, held, choosing, waiting ->
                statusOf(s.conn, s.health, held, choosing, waiting)
            }.collect { current.value = it }
        }
        scope.launch { status.drop(1).collect { QuickTile.refresh(context) } }
        // A pick whose server or group was removed would point at nothing, and Connect would quietly use another.
        scope.launch {
            var before = emptyList<Sub>()
            Engine.state.collect { s ->
                val old = before
                before = s.subs
                if (s.servers.isEmpty()) return@collect
                val pick = Prefs.pick.value
                val serverGone = pick.server != null && s.servers.none { it.id == pick.server }
                val groupGone = pick.group.isNotEmpty() && s.servers.none { it.group == pick.group }
                // A renamed subscription is still the same one.
                val renamed = if (groupGone) old.firstOrNull { it.name == pick.group }?.let { was -> s.subs.firstOrNull { it.id == was.id }?.name }?.takeIf { name -> s.servers.any { it.group == name } } else null
                if (renamed != null) Prefs.set(pick.copy(group = renamed)) else if (groupGone) Prefs.set(Pick()) else if (serverGone) Prefs.set(Pick(pick.group))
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

    /** Whether another app's VPN is on. Asking for [permission] already ends it, so only a tap on Connect may do that. */
    fun other(context: Context): Boolean {
        if (status.value != Status.Off && status.value != Status.Waiting) return false
        val manager = context.getSystemService(ConnectivityManager::class.java)
        return manager.getNetworkCapabilities(manager.activeNetwork)?.hasTransport(NetworkCapabilities.TRANSPORT_VPN) == true
    }

    fun connect(context: Context) {
        // Shown from the tap on, so the button already offers to cancel while the engine loads.
        choosing.value = true
        try {
            ContextCompat.startForegroundService(context, Intent(context, TunRayVpnService::class.java).setAction(TunRayVpnService.CONNECT))
        } catch (e: RuntimeException) {
            // Android can refuse to start a service from the background.
            Log.w("TunRay", "the VPN service didn't start", e)
            choosing.value = false
            Notify.failed(context)
        }
    }

    fun disconnect(context: Context) {
        Prefs.wanted = false
        if (status.value == Status.Off && !TunRayVpnService.busy) return
        context.startService(Intent(context, TunRayVpnService::class.java).setAction(TunRayVpnService.DISCONNECT))
    }
}
