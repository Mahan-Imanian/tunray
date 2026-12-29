// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.app.Application
import android.util.Log
import app.tunray.android.engine.Engine
import app.tunray.android.vpn.NetworkWatch
import app.tunray.android.vpn.Notify
import app.tunray.android.vpn.Tunnel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class App : Application() {
    override fun onCreate() {
        super.onCreate()
        Prefs.load(this)
        I18n.load(this)
        Notify.createChannels(this)
        scope.launch {
            launch { Engine.moved.collect { (from, to) -> if (Prefs.pick.value.server == from) Prefs.set(Prefs.pick.value.copy(server = to)) } }
            try {
                withContext(Dispatchers.IO) {
                    // Android needs a moment to act on this, and it must know before a VPN opens. See NetworkWatch.
                    NetworkWatch.start(this@App)
                    Engine.start(this@App)
                    NetworkWatch.engineReady()
                }
                Engine.hello()
            } catch (e: Throwable) {
                Log.e("TunRay", "the engine didn't start", e)
                broken.value = e.message ?: e.toString()
            }
        }
        Tunnel.watch(this, scope)
        Places.start(this, scope)
        Updates.start(this, scope)
    }

    companion object {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
        /** Why the engine didn't start, if it didn't. */
        val broken = MutableStateFlow<String?>(null)
    }
}
