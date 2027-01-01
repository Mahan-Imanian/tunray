// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.vpn

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import app.tunray.android.BuildConfig
import app.tunray.android.Prefs
import app.tunray.android.t
import java.io.File

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_MY_PACKAGE_REPLACED) {
            File(context.filesDir, "engine/update").deleteRecursively()
            if (Prefs.seen != null && Prefs.seen != BuildConfig.VERSION_NAME) Notify.updated(context)
        }
        val due = when (intent.action) {
            Intent.ACTION_BOOT_COMPLETED -> Prefs.onBoot.value
            Intent.ACTION_MY_PACKAGE_REPLACED -> Prefs.wanted
            else -> false
        }
        if (!due) return
        if (Tunnel.other(context)) Notify.failed(context, t("Another VPN is on. Open TunRay and connect there to switch."), t("TunRay stays off"))
        else if (Tunnel.permission(context) == null) Tunnel.connect(context)
    }
}
