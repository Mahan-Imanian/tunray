// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.vpn

import android.app.PendingIntent
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import android.util.Log
import androidx.compose.runtime.snapshotFlow
import androidx.core.app.ServiceCompat
import app.tunray.android.AppMode
import app.tunray.android.Choice
import app.tunray.android.Pick
import app.tunray.android.I18n
import app.tunray.android.Prefs
import app.tunray.android.choose
import app.tunray.android.engine.Engine
import app.tunray.android.engine.EngineError
import app.tunray.android.engine.Native
import app.tunray.android.engine.Notice
import app.tunray.android.engine.Phase
import app.tunray.android.engine.Snapshot
import app.tunray.android.fastest
import app.tunray.android.t
import app.tunray.android.ui.MainActivity
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/**
 * Opens Android's VPN interface and keeps it for as long as the user wants to be connected. Xray carries the traffic
 * and the engine picks and replaces servers behind the same interface.
 */
class TunRayVpnService : VpnService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var tun: ParcelFileDescriptor? = null
    private var work: Job? = null

    override fun onCreate() {
        super.onCreate()
        scope.launch {
            combine(Tunnel.status, Engine.state, snapshotFlow { I18n.lang }) { status, s, lang ->
                listOf(status, s.conn.liveId ?: s.conn.targetId, s.conn.since, s.conn.exit, lang)
            }
                .distinctUntilChanged()
                .collect { if (work != null) showNotification() }
        }
        scope.launch {
            combine(Prefs.appMode, Prefs.apps) { mode, apps -> mode to apps }.distinctUntilChanged().drop(1).collect { reopen() }
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (!showNotification()) {
            scope.launch { finish() }
            return START_NOT_STICKY
        }
        when (intent?.action) {
            DISCONNECT -> {
                scope.launch { finish() }
                return START_NOT_STICKY
            }
            // Android restarted the service after ending the app.
            null -> if (!Prefs.wanted) {
                scope.launch { finish() }
                return START_NOT_STICKY
            }
        }
        // Anything else is the app's own Connect, or Android starting an always-on VPN.
        Prefs.wanted = true
        Notify.clearFailed(this)
        work?.cancel()
        work = scope.launch { run() }
        return START_STICKY
    }

    /** From Android 14 this is refused once another VPN app has taken over. */
    private fun showNotification(): Boolean {
        val type = if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SYSTEM_EXEMPTED else 0
        return runCatching {
            ServiceCompat.startForeground(this, Notify.ID, Notify.connection(this, Tunnel.status.value, Engine.state.value), type)
        }.isSuccess
    }

    /** Connects, and connects again when the connection ends without the user asking for it. */
    private suspend fun run() {
        Engine.ready.first { it }
        if (tun == null && !openInterface()) {
            Engine.notices.tryEmit(Notice(level = "error", kind = "vpn_permission"))
            unseen(t("Android didn't let TunRay start the VPN. Open TunRay and connect there."))
            finish()
            return
        }
        var failures = 0
        while (true) {
            waitForNetwork()
            val started = connectOnce(retry = failures > 0)
            if (started == null) {
                unseen(t("Add your servers to start"))
                finish()
                return
            }
            if (started) {
                failures = 0
                Engine.state.first { it.conn.phase == Phase.Off }
            }
            // Off without a disconnect: the connect failed, or the connection broke in a way the engine gave up on.
            if (failures >= RETRY_AFTER_MS.size) break
            Tunnel.held.value = true
            delay(RETRY_AFTER_MS[failures])
            failures++
        }
        if (Prefs.holdTraffic.value) {
            Tunnel.held.value = true
            return
        }
        finish()
        if (!MainActivity.visible) Notify.failed(this)
    }

    /** After a restart the phone can take a while to get online, and trying before that only uses up the attempts. */
    private suspend fun waitForNetwork() {
        if (NetworkWatch.link.value != Link.None) return
        Tunnel.choosing.value = true
        try {
            NetworkWatch.link.first { it != Link.None }
        } finally {
            Tunnel.choosing.value = false
        }
    }

    /** True once connected, false when it failed, and null when there is nothing to connect to. */
    private suspend fun connectOnce(retry: Boolean): Boolean? {
        val s = Engine.state.value
        val pick = Prefs.pick.value
        // After a failure the picked server's whole group is tried, so one dead server doesn't end it.
        val group = if (retry) s.servers.firstOrNull { it.id == pick.server }?.group ?: pick.group else pick.group
        val id = when (val choice = choose(s.servers, if (retry) Pick(group) else pick, if (retry) Long.MAX_VALUE else System.currentTimeMillis())) {
            Choice.None -> {
                Engine.notices.tryEmit(Notice(level = "error", kind = "no_servers"))
                return null
            }
            is Choice.Go -> choice.id
            is Choice.Test -> firstToAnswer(choice.ids) ?: run {
                Engine.notices.tryEmit(Notice(level = "error", kind = "none_answered"))
                return false
            }
        }
        return try {
            Engine.request("connect") { put("id", id) }
            // The reply can overtake the state that shows the connect has begun.
            withTimeoutOrNull(2_000) { Engine.state.first { it.conn.phase == Phase.Connecting || it.conn.liveId == id } }
            val end = Engine.state.first { it.conn.phase != Phase.Connecting && (it.conn.phase == Phase.On || it.conn.targetId == null) }
            end.conn.phase == Phase.On
        } catch (e: EngineError) {
            Engine.notices.tryEmit(Notice(level = "error", title = e.message.orEmpty()))
            false
        } finally {
            Tunnel.held.value = false
        }
    }

    /** Tests these servers at once and takes the fastest of those that answer first. */
    private suspend fun firstToAnswer(ids: List<String>): String? {
        Tunnel.choosing.value = true
        try {
            val since = System.currentTimeMillis()
            val ask: suspend () -> Unit = {
                Engine.request("test") {
                    putJsonArray("ids") { ids.forEach { add(it) } }
                    put("kind", "real")
                }
            }
            try {
                ask()
            } catch (_: EngineError) {
                // Another test, such as a speed test, holds the line. Connecting matters more, so it gives way.
                runCatching { Engine.request("cancel_test") }
                withTimeoutOrNull(3_000) { Engine.state.first { it.testing == null } }
                try {
                    ask()
                } catch (_: EngineError) {
                    return ids.firstOrNull()
                }
            }
            fun answered(s: Snapshot) = s.servers.filter { (it.testedAt ?: 0) >= since }
            withTimeoutOrNull(TEST_LIMIT_MS) {
                Engine.state.first { s -> fastest(answered(s), ids) != null || (s.testing == null && answered(s).count { it.id in ids } >= ids.size) }
                delay(SETTLE_MS)
            }
            val best = fastest(answered(Engine.state.value), ids)
            if (best != null && Engine.state.value.testing != null) Engine.request("cancel_test")
            return best?.id
        } finally {
            Tunnel.choosing.value = false
        }
    }

    private fun openInterface(): Boolean {
        val b = Builder()
            .setSession("TunRay")
            .setMtu(MTU)
            .addAddress("172.19.0.1", 30)
            .addRoute("0.0.0.0", 0)
            // IPv6 goes into the tunnel too, so it can't leak around it.
            .addAddress("fd00:7475:6e72::1", 126)
            .addRoute("::", 0)
            .addDnsServer("172.19.0.2")
            .setConfigureIntent(PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE))
        if (Build.VERSION.SDK_INT >= 29) b.setMetered(false)
        // An app uninstalled since it was picked can't be unticked in the list, so it leaves the list here.
        val gone = Prefs.apps.value.filter { runCatching { packageManager.getApplicationInfo(it, 0) }.isFailure }.toSet()
        if (gone.isNotEmpty()) Prefs.setApps(Prefs.apps.value - gone)
        val apps = Prefs.apps.value - packageName
        if (Prefs.appMode.value == AppMode.Only && apps.any { runCatching { b.addAllowedApplication(it) }.isSuccess }) {
            apps.forEach { runCatching { b.addAllowedApplication(it) } }
        } else {
            // TunRay stays outside, so its own connections to servers don't loop back in.
            b.addDisallowedApplication(packageName)
            if (Prefs.appMode.value == AppMode.Except) {
                for (app in apps) try {
                    b.addDisallowedApplication(app)
                } catch (_: PackageManager.NameNotFoundException) {
                    // Uninstalled since it was picked.
                }
            }
        }
        val next = runCatching { b.establish() }.onFailure { Log.w("TunRay", "the VPN interface didn't open", it) }.getOrNull() ?: return false
        Native.setTun(next.fd, MTU, false)
        tun?.close()
        tun = next
        return true
    }

    /** Changed app rules need a new interface. Android swaps it in without a gap. */
    private fun reopen() {
        if (tun == null) return
        if (openInterface() && Engine.state.value.conn.phase != Phase.Off) Native.reopen()
    }

    private suspend fun finish() {
        Prefs.wanted = false
        val running = work
        work = null
        if (running != currentCoroutineContext()[Job]) running?.cancel()
        if (Engine.ready.value && Engine.state.value.conn.phase != Phase.Off) runCatching { Engine.request("disconnect") }
        closeInterface()
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun closeInterface() {
        Native.setTun(-1, 0, false)
        tun?.close()
        tun = null
        Tunnel.held.value = false
        Tunnel.choosing.value = false
    }

    /** Another VPN took over, or the user turned TunRay off in Android's settings. */
    override fun onRevoke() {
        val why = t("Another VPN app took over, so TunRay disconnected")
        Engine.notices.tryEmit(Notice(level = "error", title = why))
        unseen(why)
        scope.launch { finish() }
    }

    /** The tile and a restart connect with the app closed, so a reason they failed goes where it can be seen. */
    private fun unseen(why: String) {
        if (!MainActivity.visible) Notify.failed(this, why)
    }

    override fun onDestroy() {
        if (tun != null) closeInterface()
        scope.cancel()
        super.onDestroy()
    }

    companion object {
        const val CONNECT = "app.tunray.android.CONNECT"
        const val DISCONNECT = "app.tunray.android.DISCONNECT"
        private const val MTU = 1500
        private const val TEST_LIMIT_MS = 12_000L
        /** After the first answer, how long a faster one may still come in. */
        private const val SETTLE_MS = 700L
        private val RETRY_AFTER_MS = longArrayOf(500, 2_000, 5_000)
    }
}
