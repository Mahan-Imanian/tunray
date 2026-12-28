// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.vpn

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import app.tunray.android.Prefs

/** Connects after the phone starts, when the user turned that on, and after an update that cut a connection. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val due = when (intent.action) {
            Intent.ACTION_BOOT_COMPLETED -> Prefs.onBoot.value
            Intent.ACTION_MY_PACKAGE_REPLACED -> Prefs.wanted
            else -> false
        }
        if (due && Tunnel.permission(context) == null) Tunnel.connect(context)
    }
}
