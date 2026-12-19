// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.vpn

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import app.tunray.android.Status
import app.tunray.android.t
import app.tunray.android.ui.MainActivity

class QuickTile : TileService() {
    /** Android shows a new tile as off until it's asked to refresh. */
    override fun onTileAdded() {
        refresh(this)
    }

    override fun onStartListening() {
        val status = Tunnel.status.value
        qsTile?.apply {
            state = if (status == Status.Off) Tile.STATE_INACTIVE else Tile.STATE_ACTIVE
            if (Build.VERSION.SDK_INT >= 29) {
                subtitle = when (status) {
                    Status.Off -> t("Disconnected")
                    Status.Connecting -> t("Connecting")
                    Status.On -> t("Connected")
                    Status.Reconnecting -> t("Reconnecting")
                    Status.Blocked -> t("Blocked")
                }
            }
            updateTile()
        }
    }

    override fun onClick() {
        when {
            Tunnel.status.value != Status.Off -> Tunnel.disconnect(this)
            Tunnel.permission(this) == null -> Tunnel.connect(this)
            else -> ask()
        }
    }

    /** Android's own VPN question can only be shown from an activity. */
    @SuppressLint("StartActivityAndCollapseDeprecated")
    @Suppress("DEPRECATION")
    private fun ask() {
        val open = Intent(this, MainActivity::class.java).setAction(MainActivity.CONNECT).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 2, open, PendingIntent.FLAG_IMMUTABLE))
        } else {
            startActivityAndCollapse(open)
        }
    }

    companion object {
        fun refresh(context: Context) = runCatching { requestListeningState(context, ComponentName(context, QuickTile::class.java)) }
    }
}
