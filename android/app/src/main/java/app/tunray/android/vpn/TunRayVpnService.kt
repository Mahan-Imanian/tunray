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
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import androidx.compose.runtime.snapshotFlow
import androidx.core.app.ServiceCompat
import app.tunray.android.App
import app.tunray.android.AppMode
import app.tunray.android.Backoff
import app.tunray.android.Choice
import app.tunray.android.I18n
import app.tunray.android.Lang
import app.tunray.android.Patience
import app.tunray.android.Pick
import app.tunray.android.Prefs
import app.tunray.android.Status
import app.tunray.android.choose
import app.tunray.android.engine.Engine
import app.tunray.android.engine.EngineError
import app.tunray.android.engine.Notice
import app.tunray.android.engine.Phase
import app.tunray.android.engine.Server
import app.tunray.android.engine.Snapshot
import app.tunray.android.firstWave
import app.tunray.android.flagged
import app.tunray.android.foundSo
import app.tunray.android.inGroup
import app.tunray.android.iso
import app.tunray.android.joined
import app.tunray.android.likelyFirst
import app.tunray.android.open
import app.tunray.android.t
import app.tunray.android.ui.MainActivity
import app.tunray.android.usable
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/**
 * Opens Android's VPN interface and keeps it for as long as the user wants to be connected. Xray carries the traffic
 * and the engine picks and replaces servers behind the same interface.
 */
open class TunRayVpnService : VpnService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var tun: ParcelFileDescriptor? = null
    /** Connecting, or staying connected. Null once a disconnect was asked for. */
    private var work: Job? = null
        set(value) {
            field = value
            busy = value != null
        }
    /** The last disconnect, until it's done. */
    private var ending: Job? = null
    private var lastStart = 0

    override fun onCreate() {
        super.onCreate()
        Tunnel.readGuard = ::readGuard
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
        lastStart = startId
        readGuard()
        if (!showNotification()) {
            if (intent?.action != DISCONNECT && (intent != null || Prefs.wanted)) {
                Engine.notices.tryEmit(Notice(level = "error", kind = "vpn_permission"))
                unseen(t("Android didn't let TunRay start the VPN. Open TunRay and connect there."))
            }
            finish()
            return START_NOT_STICKY
        }
        when (intent?.action) {
            DISCONNECT -> {
                Tunnel.left.value = true
                finish()
                if (Tunnel.guard.value == Guard.Strict) Engine.notices.tryEmit(Notice(level = "warning", title = "Android keeps apps off the internet until TunRay connects"))
                return START_NOT_STICKY
            }
            // Android restarted the service after ending the app.
            null -> if (!Prefs.wanted) {
                finish()
                return START_NOT_STICKY
            }
        }
        // Anything else is the app's own Connect, or Android starting an always-on VPN.
        Prefs.wanted = true
        Tunnel.left.value = false
        Notify.clearFailed(this)
        val before = work
        val leaving = ending
        work = scope.launch(start = CoroutineStart.LAZY) {
            // One at a time: a disconnect still under way would close the interface this connect opens.
            before?.cancelAndJoin()
            leaving?.join()
            run()
        }.also { it.start() }
        return START_STICKY
    }

    private fun readGuard() {
        if (Build.VERSION.SDK_INT >= 29) Tunnel.guard.value = if (!isAlwaysOn) Guard.Off else if (isLockdownEnabled) Guard.Strict else Guard.On
    }

    private fun after() = if (Tunnel.guard.value == Guard.Strict) t("Android keeps apps off the internet until TunRay connects") else t("Apps use your internet directly")

    /** From Android 14 this is refused once another VPN app has taken over. */
    private fun showNotification(): Boolean {
        val type = if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SYSTEM_EXEMPTED else 0
        return runCatching {
            ServiceCompat.startForeground(this, Notify.ID, Notify.connection(this, Tunnel.status.value, Engine.state.value), type)
        }.isSuccess
    }

    /** Connects, and connects again when the connection ends without the user asking for it. */
    private suspend fun run() {
        Tunnel.held.value = false
        Tunnel.waiting.value = false
        Tunnel.choosing.value = true
        val broken = combine(Engine.ready, App.broken) { ready, broken -> ready to broken }.first { (ready, broken) -> ready || broken != null }.second
        if (broken != null) {
            unseen(t("The engine behind the connection didn't start."))
            finish()
            return
        }
        if (tun == null && !openInterface()) {
            Engine.notices.tryEmit(Notice(level = "error", kind = "vpn_permission"))
            unseen(t("Android didn't let TunRay start the VPN. Open TunRay and connect there."))
            finish()
            return
        }
        val wait = Backoff()
        val patience = Patience(LOOK_LIMIT_MS, SystemClock::elapsedRealtime)
        // Nothing on the internet answered for a while, so the user hears when a connection is back.
        var away = false
        // The engine can find a way in by itself, such as a new WARP connection, and that one is kept.
        var byItself = false
        // The server of a connection that worked and then ended.
        var last: Server? = null
        while (true) {
            waitForNetwork()
            val network = NetworkWatch.changes.value
            val started = if (byItself) settled() else last?.let { connectAgain(it) } ?: connectOnce(retry = wait.tries > 0)
            if (started == null) {
                unseen(t("Add your servers to start"))
                finish()
                return
            }
            if (started) {
                val since = SystemClock.elapsedRealtime()
                if (away) reconnected()
                away = false
                val end = stay(patience) { last = it }
                // One that keeps ending right after it connects would otherwise go round forever.
                if (SystemClock.elapsedRealtime() - since >= STEADY_MS) wait.reset()
                if (end == End.Tired) {
                    stopped(joined(t("Your server didn't answer for 15 minutes."), after()))
                    return
                }
                if (end == End.Dark) {
                    if (!outlast(patience)) return
                    away = true
                    wait.reset()
                    byItself = false
                    continue
                }
                // Without automatic switching nothing takes the place of a server the user removed.
                if (!switches() && Engine.state.value.servers.none { it.id == last?.id }) {
                    finish()
                    return
                }
            }
            // Off without a disconnect: the connect failed, or the connection broke in a way the engine gave up on.
            // A new network is a new chance, so the tries start again and none is kept waiting.
            if (NetworkWatch.changes.value != network) {
                wait.reset()
                patience.reset()
            }
            patience.begin()
            if (wait.tries >= QUICK_RETRIES) {
                if (!Prefs.holdTraffic.value) {
                    // With the internet working, more tries wouldn't change what the servers say.
                    if (internet() != false) break
                    if (!outlast(patience)) return
                    away = true
                    wait.reset()
                    continue
                }
                Tunnel.held.value = true
            }
            Tunnel.choosing.value = true
            withTimeoutOrNull(wait.next()) {
                combine(NetworkWatch.changes, Engine.state) { now, s -> now != network || s.conn.phase != Phase.Off }.first { it }
            }
            byItself = Engine.state.value.conn.phase != Phase.Off
            if (NetworkWatch.changes.value != network) wait.reset()
        }
        finish()
        unseen(after(), ended = last != null)
    }

    private enum class End { Off, Dark, Tired }

    /**
     * Stays with a connection until it ends. With "Block traffic" off a server that went silent doesn't keep apps
     * waiting for good: it's left once nothing on the internet answers, or when [patience] runs out.
     */
    private suspend fun stay(patience: Patience, live: (Server) -> Unit): End {
        fun silent(s: Snapshot) = s.conn.phase == Phase.Connecting || s.health.lastOrNull()?.let { it.ms == null } == true
        while (true) {
            val fine = SystemClock.elapsedRealtime()
            val over = combine(Engine.state, Prefs.holdTraffic) { s, hold -> s to hold }.first { (s, hold) ->
                s.servers.firstOrNull { it.id == s.conn.liveId }?.let(live)
                s.conn.phase == Phase.Off || !hold && silent(s)
            }.first.conn.phase == Phase.Off
            if (SystemClock.elapsedRealtime() - fine >= STEADY_MS) patience.reset()
            if (over) return End.Off
            patience.begin()
            val began = SystemClock.elapsedRealtime()
            var dark = 0
            while (true) {
                val network = NetworkWatch.changes.value
                val at = SystemClock.elapsedRealtime()
                val now = withTimeoutOrNull(LOOK_EVERY_MS) {
                    combine(Engine.state, Prefs.holdTraffic) { s, hold -> s to hold }.first { (s, hold) -> hold || s.conn.phase == Phase.Off || !silent(s) }
                }
                if (now != null) {
                    if (now.first.conn.phase == Phase.Off) return End.Off
                    break
                }
                if (NetworkWatch.changes.value != network) patience.reset()
                patience.begin()
                if (NetworkWatch.link.value == Link.None) {
                    patience.skip(SystemClock.elapsedRealtime() - at)
                    continue
                }
                if (patience.left == 0L) return End.Tired
                if (SystemClock.elapsedRealtime() - began >= SILENT_MS) dark = if (internet() == false) dark + 1 else 0
                if (dark >= 2) return End.Dark
            }
        }
    }

    /** Whether anything on the internet answers TunRay directly, or null when that isn't known. */
    private suspend fun internet(): Boolean? = try {
        withTimeoutOrNull(CHECK_LIMIT_MS) { ((Engine.request("check_internet") as? JsonObject)?.get("answers") as? JsonPrimitive)?.booleanOrNull }
    } catch (_: EngineError) {
        null
    }

    /**
     * Closes the VPN while nothing on the internet answers, and looks from time to time until something does. False when
     * [patience] ran out or another VPN is on by then, and the service has ended.
     */
    private suspend fun outlast(patience: Patience): Boolean {
        patience.begin()
        if (Engine.state.value.conn.phase != Phase.Off) runCatching { withTimeoutOrNull(STOP_LIMIT_MS) { Engine.request("disconnect") } }
        Tunnel.held.value = false
        Tunnel.waiting.value = true
        closeInterface()
        // The phone would otherwise sleep through most of the looks.
        val awake = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "TunRay:look").apply { setReferenceCounted(false) }
        try {
            var looks = 0
            while (true) {
                awake.acquire(patience.left + CHECK_LIMIT_MS)
                val network = NetworkWatch.changes.value
                val moved = withTimeoutOrNull(minOf(LOOKS_MS.getOrElse(looks++) { LOOK_EVERY_MS * 3 }, patience.left)) { combine(NetworkWatch.changes, Prefs.holdTraffic) { now, hold -> now != network || hold }.first { it } } != null
                // Blocking was turned on meanwhile, so the VPN opens again and holds the apps.
                if (Prefs.holdTraffic.value) break
                if (NetworkWatch.link.value == Link.None) {
                    awake.release()
                    val at = SystemClock.elapsedRealtime()
                    combine(NetworkWatch.link, Prefs.holdTraffic) { link, hold -> hold || link != Link.None }.first { it }
                    patience.skip(SystemClock.elapsedRealtime() - at)
                    awake.acquire(LOOK_LIMIT_MS)
                }
                if (moved || NetworkWatch.changes.value != network) {
                    patience.reset()
                    patience.begin()
                    looks = 0
                }
                if (Prefs.holdTraffic.value || Tunnel.other(this) || internet() != false) break
                if (patience.left == 0L) {
                    stopped(joined(t("Nothing on the internet answered for 15 minutes."), after()))
                    return false
                }
            }
        } finally {
            if (awake.isHeld) awake.release()
        }
        val taken = Tunnel.other(this)
        Tunnel.choosing.value = true
        Tunnel.waiting.value = false
        // Android gives no interface once another VPN app has taken over, and TunRay doesn't take it back.
        if (!taken && openInterface()) return true
        stopped(t("Another VPN app took over, so TunRay disconnected"))
        return false
    }

    private fun stopped(why: String) {
        finish()
        val notice = Notice(level = "error", title = t("TunRay stopped trying"), detail = why)
        if (MainActivity.visible) Engine.notices.tryEmit(notice) else tell(notice) { Notify.failed(this, why, t("TunRay stopped trying"), again = true) }
    }

    private fun reconnected() {
        val s = Engine.state.value
        val name = s.servers.firstOrNull { it.id == s.conn.liveId }?.let { iso(flagged(it.name).second) }.orEmpty()
        val notice = Notice(title = t("TunRay reconnected"), detail = name)
        if (MainActivity.visible) Engine.notices.tryEmit(notice) else tell(notice) { Notify.back(this, name) }
    }

    private fun tell(notice: Notice, show: () -> Unit) {
        if (Notify.allowed(this)) show() else Tunnel.missed = notice
    }

    /** After a restart the phone can take a while to get online, and trying before that only uses up the attempts. */
    private suspend fun waitForNetwork() {
        Tunnel.choosing.value = true
        NetworkWatch.link.first { it != Link.None }
    }

    /** True once connected, false when it failed, and null when there is nothing to connect to. */
    private suspend fun connectOnce(retry: Boolean): Boolean? {
        val s = Engine.state.value
        val pick = Prefs.pick.value
        // After a failure the picked server's whole group is tried, so one dead server doesn't end it.
        val group = if (retry) s.servers.firstOrNull { it.id == pick.server }?.group ?: pick.group else pick.group
        val near = s.servers.usable().inGroup(group)
        // A group that only has UDP servers is no way out where UDP is blocked.
        if (group.isNotEmpty() && (retry || pick.server == null && s.noUdp) && near.isNotEmpty() && near.all { it.needsUdp } && switches()) {
            val other = if (ownGroup()) emptyList() else s.servers.usable().filter { it.group != group && !it.byHand && !it.needsUdp }.map { it.id }
            val lists = listOf(near.open().map { it.id }, other).let { if (s.noUdp) it.reversed() else it }
            lists.firstNotNullOfOrNull { firstToAnswer(it, retry = true) }?.let { return connectTo(it) }
            unanswered(near)
            return false
        }
        val id = when (val choice = choose(s.servers, if (retry) Pick(group) else pick, if (retry) Long.MAX_VALUE else System.currentTimeMillis(), NetworkWatch.since)) {
            Choice.None -> {
                Engine.notices.tryEmit(Notice(level = "error", kind = "no_servers"))
                return null
            }
            is Choice.Go -> choice.id
            is Choice.Test -> firstToAnswer(choice.ids, retry) ?: run {
                unanswered(near)
                return false
            }
        }
        return connectTo(id)
    }

    /** Says that none of [tried] answered. While traffic is held the tries go on and on, so only the ones before that say so. */
    private fun unanswered(tried: List<Server>) {
        if (Tunnel.held.value) return
        val s = Engine.state.value
        val now = tried.map { it.id }.toSet()
        val kind = when {
            !s.noUdp || tried.any { !it.needsUdp } -> "none_answered"
            s.servers.usable().all { it.needsUdp } -> "only_udp"
            else -> "group_udp"
        }
        Engine.notices.tryEmit(Notice(level = "error", kind = kind, amount = s.servers.count { it.id in now && it.byHand && it.real?.ok == true }.toLong()))
    }

    private fun ownGroup() = ((Engine.settings.value["switching"] as? JsonObject)?.get("groups") as? JsonPrimitive)?.contentOrNull == "own"

    private fun switches() = (Engine.settings.value["auto_switch"] as? JsonPrimitive)?.contentOrNull != "false"

    /**
     * One try to bring back a connection that worked: from the group of the [last] server first, then from the other
     * groups, as far as the switching rules allow.
     */
    private suspend fun connectAgain(last: Server): Boolean? {
        val servers = Engine.state.value.servers.usable()
        // The caller then goes on to [connectOnce], which says so.
        if (servers.isEmpty()) return null
        if (!switches()) return servers.any { it.id == last.id } && connectTo(last.id)
        val fits = { s: Server -> !s.byHand || s.id == last.id }
        val (near, away) = servers.filter(fits).partition { it.group == last.group }
        val others = if (ownGroup()) emptyList() else away
        val lists = listOf(near, others).let { if (Engine.state.value.noUdp && near.all { s -> s.needsUdp }) it.reversed() else it }
        val next = (near + others).singleOrNull()?.id ?: lists.firstNotNullOfOrNull { list -> firstToAnswer(list.map { it.id }, retry = true, fits) }
        if (next != null) return connectTo(next)
        unanswered(if (ownGroup()) servers.inGroup(last.group) else servers)
        return false
    }

    private suspend fun connectTo(id: String): Boolean {
        return try {
            Engine.request("connect") { put("id", id); if (id != Prefs.pick.value.server) put("auto", true) }
            // The reply can overtake the state that shows the connect has begun.
            withTimeoutOrNull(2_000) { Engine.state.first { it.conn.phase == Phase.Connecting || it.conn.liveId == id } }
            settled()
        } catch (e: EngineError) {
            if (!Tunnel.held.value) Engine.notices.tryEmit(Notice(level = "error", title = e.message.orEmpty()))
            false
        } finally {
            Tunnel.choosing.value = false
        }
    }

    private suspend fun settled(): Boolean {
        val end = Engine.state.first { it.conn.phase != Phase.Connecting && (it.conn.phase == Phase.On || it.conn.targetId == null) }
        val on = end.conn.phase == Phase.On
        if (on) Tunnel.held.value = false
        return on
    }

    /** Tests [ids], the likely ones first and soon the rest beside them, until one answers. */
    private suspend fun firstToAnswer(ids: List<String>, retry: Boolean, fits: (Server) -> Boolean = { true }): String? {
        if (ids.isEmpty()) return null
        Tunnel.choosing.value = true
        val order = Engine.state.value.let { likelyFirst(it.servers, ids, it.noUdp) }
        val running = Engine.state.value.testing?.takeIf { it.kind == "real" }
        // What a running test found so far counts, and it goes on afterwards. Not when a connect just failed or the
        // phone changed networks since it began: then it says nothing about now.
        val joined = running?.takeIf { !retry && it.startedAt > 0 && it.startedAt >= NetworkWatch.since }
        val since = joined?.startedAt ?: System.currentTimeMillis()
        val theirs = joined?.background == false
        var over = false
        suspend fun ask(wanted: List<String>) {
            if (!theirs) Engine.ask(wanted)
            Engine.request("test") {
                putJsonArray("ids") { wanted.forEach { add(it) } }
                put("kind", "real")
            }
        }
        suspend fun wait(wanted: Set<String>, limit: Long): String? {
            withTimeoutOrNull(limit) {
                var began = false
                val (first, all) = Engine.state.map { s ->
                    val ended = began && s.testing == null
                    if (s.testing != null) began = true
                    foundSo(s.servers, wanted, since, fits).let { (best, all) -> best to (all || ended) }
                }.first { (best, done) -> best != null || done }
                if (first != null && !all) delay(SETTLE_MS)
            }
            return foundSo(Engine.state.value.servers, wanted, since, fits).first?.id
        }
        try {
            if (running != null && joined == null) runCatching { Engine.request("cancel_test") }
            val head = firstWave(Engine.state.value.servers, order, FIRST_WAVE)
            try {
                ask(head)
            } catch (_: EngineError) {
                // Another test, such as a speed test, holds the line. Connecting matters more, so it gives way.
                runCatching { Engine.request("cancel_test") }
                withTimeoutOrNull(3_000) { Engine.state.first { it.testing == null } }
                try {
                    ask(head)
                } catch (_: EngineError) {
                    over = true
                    return order.firstOrNull()
                }
            }
            wait(head.toSet(), HEAD_LIMIT_MS)?.let { return it }
            if (order.size > head.size) runCatching { ask(order) }
            return wait(order.toSet(), TEST_LIMIT_MS)
        } finally {
            // Also when the user cancels: a test left running would hold up the next connect.
            if (!over && !theirs && Engine.state.value.testing != null) withContext(NonCancellable) { runCatching { withTimeoutOrNull(3_000) { Engine.request("cancel_test") } } }
        }
    }

    /** The interface with the current app rules, or null when Android refuses it. */
    internal open fun establish(): ParcelFileDescriptor? {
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
        return runCatching { b.establish() }.onFailure { Log.w("TunRay", "the VPN interface didn't open", it) }.getOrNull()
    }

    private fun openInterface(): Boolean {
        val next = establish() ?: return false
        Engine.bridge.setTun(next.fd, MTU, false)
        tun?.close()
        tun = next
        return true
    }

    /** Changed app rules need a new interface. Android swaps it in without a gap. */
    private fun reopen() {
        if (tun == null) return
        if (openInterface() && Engine.state.value.conn.phase != Phase.Off) Engine.bridge.reopen()
    }

    /** Disconnects for good. A Connect that comes in before it's done keeps the service and the interface. */
    private fun finish() {
        Prefs.wanted = false
        val running = work
        work = null
        running?.cancel()
        Tunnel.held.value = false
        Tunnel.waiting.value = false
        Tunnel.choosing.value = false
        val before = ending
        ending = scope.launch {
            before?.join()
            // Asked for every time: the state can be a moment behind a connect that has only just begun.
            if (Engine.ready.value) runCatching { withTimeoutOrNull(STOP_LIMIT_MS) { Engine.request("disconnect") } }
            if (work != null) return@launch
            closeInterface()
            ServiceCompat.stopForeground(this@TunRayVpnService, ServiceCompat.STOP_FOREGROUND_REMOVE)
            stopSelfResult(lastStart)
        }
    }

    private fun closeInterface() {
        Engine.bridge.setTun(-1, 0, false)
        tun?.close()
        tun = null
    }

    /** Another VPN took over, or the user turned TunRay off in Android's settings. */
    override fun onRevoke() {
        val open = if (Prefs.holdTraffic.value) t("Block traffic is off until you connect again.") else null
        val app = applicationContext
        finish()
        App.scope.launch {
            // Android doesn't say who ended it, and another VPN needs a moment to come up.
            val taken = (1..TAKEN_LOOKS).any { Tunnel.other(app) || delay(TAKEN_LOOK_MS).let { false } }
            if (!taken && Tunnel.status.value != Status.Off) return@launch
            val why = if (taken) t("Another VPN app took over, so TunRay disconnected") else t("The VPN was turned off in Android, so TunRay disconnected")
            Engine.notices.tryEmit(Notice(level = "error", title = why, detail = open))
            if (!MainActivity.visible) Notify.failed(app, if (open == null) why else joined(why + if (I18n.lang == Lang.Zh) "。" else ".", open), t("TunRay disconnected"))
        }
    }

    /** The tile and a restart connect with the app closed, so a reason they failed goes where it can be seen. */
    private fun unseen(why: String, ended: Boolean = false) {
        if (!MainActivity.visible) Notify.failed(this, why, if (ended) t("TunRay disconnected") else t("TunRay couldn't connect"))
    }

    override fun onDestroy() {
        Tunnel.readGuard = null
        Tunnel.guard.value = Guard.Unknown
        // Ended by Android with a connection still up: the engine must not go on without the interface.
        if (tun != null && Engine.ready.value) App.scope.launch { runCatching { Engine.request("disconnect") } }
        if (tun != null) closeInterface()
        work = null
        Tunnel.held.value = false
        Tunnel.waiting.value = false
        Tunnel.choosing.value = false
        scope.cancel()
        super.onDestroy()
    }

    companion object {
        private const val TAKEN_LOOKS = 6
        private const val TAKEN_LOOK_MS = 500L
        const val CONNECT = "app.tunray.android.CONNECT"
        const val DISCONNECT = "app.tunray.android.DISCONNECT"
        private const val MTU = 1500
        private const val TEST_LIMIT_MS = 15_000L
        private const val FIRST_WAVE = 16
        /** How long the likely ones have the test to themselves. */
        private const val HEAD_LIMIT_MS = 2_000L
        /** After the first answer, how long a faster one may still come in. */
        private const val SETTLE_MS = 350L
        /** The interface closes after this long even if the engine doesn't answer. */
        private const val STOP_LIMIT_MS = 5_000L
        /** Tries after the first before TunRay says it failed. With "Block traffic" on it goes on after that. */
        private const val QUICK_RETRIES = 3
        /** How long TunRay looks for a way back with "Block traffic" off, whatever went wrong. */
        private const val LOOK_LIMIT_MS = 15 * 60_000L
        private const val LOOK_EVERY_MS = 20_000L
        /** The first waits between two looks at the internet. After them it's a minute each time. */
        private val LOOKS_MS = listOf(5_000L, 15_000L, 30_000L)
        /** A server is silent for this long before the internet itself is doubted. */
        private const val SILENT_MS = 40_000L
        private const val CHECK_LIMIT_MS = 6_000L
        /** A connection that lasted this long worked, so the tries are counted afresh when it ends. */
        private const val STEADY_MS = 120_000L
        /** A service is connecting or connected, whatever the engine says so far. */
        @Volatile var busy = false
            private set
    }
}
