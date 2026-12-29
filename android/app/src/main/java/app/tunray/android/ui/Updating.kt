// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import android.content.Intent
import android.os.Build
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import app.tunray.android.BuildConfig
import app.tunray.android.Prefs
import app.tunray.android.R
import app.tunray.android.Update
import app.tunray.android.Updates
import app.tunray.android.bytes
import app.tunray.android.iso
import app.tunray.android.t

private fun comesBack() = t("It takes a few seconds, and your connection comes back by itself.")

/** This version, what the app knows about a newer one, and the one thing to do about it. */
@Composable
fun UpdateRows(model: AppModel, update: Update, auto: Boolean) {
    val context = LocalContext.current
    val app = context.applicationContext
    val note = when (update) {
        Update.Idle -> t("Check for updates")
        Update.Checking -> t("Checking for updates…")
        Update.None -> t("TunRay is up to date")
        is Update.Out -> listOfNotNull(t("TunRay {v} is out", "v" to update.version), update.size?.let { iso(bytes(it)) }).joinToString(" · ")
        is Update.Downloading -> listOfNotNull(t("Downloading TunRay {v}", "v" to update.version), update.total?.let { iso("${bytes(update.done)} / ${bytes(it)}") }).joinToString(" · ")
        is Update.Ready -> t("TunRay {v} is ready", "v" to update.version) + "\n" + comesBack()
        is Update.Installing -> t("Installing TunRay {v}", "v" to update.version)
        is Update.Failed -> update.why
    }
    val (label, act) = when (update) {
        is Update.Out -> t("Download") to { Updates.download(app); Unit }
        is Update.Ready -> t("Install") to { Updates.install(app) }
        is Update.Failed -> t("Try again") to { Updates.check(app); Unit }
        else -> null to {}
    }
    Column(Modifier.fillMaxWidth().cell()) {
        val rests = update == Update.Idle || update == Update.None
        SettingRow(
            "TunRay " + BuildConfig.VERSION_NAME, note = note, icon = R.drawable.ic_information_circle,
            trailing = { if (rests) Glyph(R.drawable.ic_arrow_path, size = 20.dp, tint = MaterialTheme.colorScheme.onSurfaceVariant) },
            onClick = if (rests) ({ Updates.check(app); Unit }) else null,
        )
        if (label != null) QuietButton(label, Modifier.padding(start = 56.dp, end = 16.dp, bottom = 14.dp), onClick = act)
        if (update is Update.Downloading) {
            val total = update.total
            val line = Modifier.fillMaxWidth().padding(start = 56.dp, end = 16.dp, bottom = 14.dp).height(4.dp)
            if (total != null && total > 0) LinearProgressIndicator({ update.done.toFloat() / total }, line, trackColor = MaterialTheme.colorScheme.surfaceContainerHighest, drawStopIndicator = {})
        }
    }
    val new = when (update) {
        is Update.Out -> update.version
        is Update.Ready -> update.version
        else -> null
    }
    if (new != null) SettingRow(t("What’s new in {v}", "v" to new), icon = R.drawable.ic_document_text, trailing = {}) {
        runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, "${BuildConfig.RELEASES}/tag/v$new".toUri())) }.onFailure { model.say(t("This device can't open web pages"), Tone.Bad) }
    }
    SwitchRow(
        t("Automatic updates"), auto,
        if (Build.VERSION.SDK_INT >= 31) t("Downloads new versions on Wi-Fi and installs them while TunRay is disconnected and closed") else t("Downloads new versions on Wi-Fi, then asks you to install them"),
        icon = R.drawable.ic_arrow_down_tray,
    ) { Prefs.setAutoUpdate(it) }
}

/** Says once that a new version is there, and asks right away when the user came for it from a notification. */
@Composable
fun TellUpdates(model: AppModel) {
    val app = LocalContext.current.applicationContext
    LaunchedEffect(model) {
        Updates.phase.collect { now ->
            if (model.installing) return@collect
            when (now) {
                is Update.Ready -> if (model.toldReady != now.version) {
                    model.toldReady = now.version
                    model.notes.show(Note(t("TunRay {v} is ready", "v" to now.version), act = t("Install")) { Updates.install(app) })
                }
                is Update.Out -> if (Prefs.told?.startsWith(now.version) != true) {
                    Prefs.told = now.version
                    model.notes.show(Note(t("TunRay {v} is out", "v" to now.version), now.size?.let { t("The download is {size}.", "size" to iso(bytes(it))) }, act = t("Download")) { Updates.download(app) })
                }
                else -> {}
            }
        }
    }
    if (!model.installing) return
    val now by Updates.phase.collectAsState()
    LaunchedEffect(Unit) { if (now !is Update.Ready) Updates.check(app) }
    when (val it = now) {
        is Update.Ready -> {
            model.toldReady = it.version
            Confirm(t("TunRay {v} is ready", "v" to it.version), comesBack(), t("Install"), { model.installing = false }, danger = false) { Updates.install(app) }
        }
        is Update.Failed -> LaunchedEffect(it) {
            model.installing = false
            model.say(it.why, Tone.Bad)
        }
        Update.None -> LaunchedEffect(Unit) { model.installing = false }
        else -> {}
    }
}
