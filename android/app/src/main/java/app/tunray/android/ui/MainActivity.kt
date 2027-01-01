// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.ReportDrawnWhen
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.compositionContext
import androidx.compose.ui.platform.createLifecycleAwareWindowRecomposer
import androidx.core.content.ContextCompat
import androidx.core.content.IntentCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import app.tunray.android.App
import app.tunray.android.BuildConfig
import app.tunray.android.I18n
import app.tunray.android.OnOpen
import app.tunray.android.Pick
import app.tunray.android.Prefs
import app.tunray.android.Status
import app.tunray.android.Updates
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Notice
import app.tunray.android.t
import app.tunray.android.vpn.Notify
import app.tunray.android.vpn.Tunnel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.put

class MainActivity : ComponentActivity() {
    internal val model by viewModels<AppModel>()

    private val vpnAnswer = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        if (it.resultCode == Activity.RESULT_OK) start() else refused()
    }
    private val notifyAnswer = registerForActivityResult(ActivityResultContracts.RequestPermission()) {}

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        I18n.load(this)
        model.restore(savedInstanceState)
        model.scope = lifecycleScope
        model.onConnect = ::connect
        model.onDisconnect = { Tunnel.disconnect(this) }
        // Read while the first screen is put together, so the map is there with it or just after.
        App.scope.launch(Dispatchers.Default) { World.load(assets) }
        // Compose would follow Android's animation settings otherwise. TunRay has its own switch.
        window.decorView.compositionContext = window.decorView.createLifecycleAwareWindowRecomposer(Motion, lifecycle)
        setContent {
            val theme by Prefs.theme.collectAsState()
            val dark = isDark(theme)
            LaunchedEffect(dark) {
                val bars = if (dark) SystemBarStyle.dark(0) else SystemBarStyle.light(0, 0x66000000)
                enableEdgeToEdge(bars, bars)
            }
            ReportDrawnWhen { World.map != null }
            TunRayTheme(dark) { Root(model) }
        }
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                Engine.ready.first { it }
                // Speeds are only counted while someone can see them.
                watchTraffic(true)
                try {
                    awaitCancellation()
                } finally {
                    withContext(NonCancellable) { watchTraffic(false) }
                }
            }
        }
        lifecycleScope.launch {
            Tunnel.status.first { it == Status.On }
            askForNotifications()
        }
        if (savedInstanceState == null) {
            handle(intent)
            val before = Prefs.seen
            Prefs.seen = BuildConfig.VERSION_NAME
            if (before != null && before != BuildConfig.VERSION_NAME) model.say(t("Updated to TunRay {v}", "v" to BuildConfig.VERSION_NAME), Tone.Good)
            if (intent.action == Intent.ACTION_MAIN) lifecycleScope.launch { connectOnOpen() }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handle(intent)
    }

    // The language can change in Android's settings while TunRay is open, and the activity isn't recreated for it.
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        I18n.load(this)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        model.save(outState)
    }

    private suspend fun watchTraffic(on: Boolean) {
        runCatching { Engine.request("watch_traffic") { put("on", on) } }
    }

    private fun handle(intent: Intent) {
        // Opened again from the recent apps, the activity gets what first opened it, which was dealt with then.
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        when (intent.action) {
            // The activity is open to other apps, but only TunRay's own tile may connect.
            CONNECT -> if (intent.getStringExtra(KEY) == key) connect()
            SERVERS -> model.open(Tab.Servers)
            UPDATE -> model.installing = true
            // Another app can send these, so the user confirms them first.
            Intent.ACTION_VIEW -> intent.dataString?.let { model.offer = it }
            Intent.ACTION_SEND, Intent.ACTION_SEND_MULTIPLE -> {
                val text = intent.getStringExtra(Intent.EXTRA_TEXT)
                val files = shared(intent)
                if (text != null) model.offer = text
                else if (files.isNotEmpty()) model.run {
                    val read = withContext(Dispatchers.IO) { readShared(this@MainActivity, files) }
                    if (read.isBlank()) model.say(t("No server links found there")) else model.offer = read
                }
            }
        }
    }

    /** Only when the phone has already allowed TunRay as its VPN, since a question right at the start would come out of nowhere. */
    private suspend fun connectOnOpen() {
        val how = Prefs.onOpen.value
        if (how == OnOpen.Nothing || Tunnel.other(this) || Tunnel.permission(this) != null) return
        Engine.ready.first { it }
        if (Engine.state.value.servers.isEmpty() || Tunnel.status.value != Status.Off) return
        if (how == OnOpen.Fastest) model.use(Pick()) else model.connect()
    }

    private fun shared(intent: Intent): List<Uri> =
        if (intent.action == Intent.ACTION_SEND_MULTIPLE) IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
        else listOfNotNull(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))

    private fun connect() {
        when {
            Tunnel.permission(this) == null -> start()
            !Prefs.welcomed.value -> model.explainVpn = ::ask
            else -> ask()
        }
    }

    private fun ask() {
        val question = Tunnel.permission(this) ?: return start()
        runCatching { vpnAnswer.launch(question) }.onFailure { refused() }
    }

    private fun refused() {
        Engine.notices.tryEmit(Notice(level = "error", kind = "vpn_permission"))
    }

    private fun start() = Tunnel.connect(this)

    private fun askForNotifications() {
        if (Build.VERSION.SDK_INT < 33) return
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED) return
        notifyAnswer.launch(Manifest.permission.POST_NOTIFICATIONS)
    }

    override fun onStart() {
        super.onStart()
        shown.value = true
        Notify.clearFailed(this)
        Tunnel.missed?.let(model::hear)
        Tunnel.missed = null
        Notify.clearUpdate(this)
        Updates.opened(applicationContext)
    }

    override fun onStop() {
        shown.value = false
        super.onStop()
    }

    companion object {
        const val CONNECT = "app.tunray.android.ui.CONNECT"
        const val SERVERS = "app.tunray.android.ui.SERVERS"
        const val UPDATE = "app.tunray.android.ui.UPDATE"
        const val KEY = "key"
        /** Known only inside this process, so another app can't send it. */
        val key = java.util.UUID.randomUUID().toString()
        /** Someone is looking at the app, so it shows problems itself. */
        val visible get() = shown.value
        val shown = MutableStateFlow(false)
    }
}
