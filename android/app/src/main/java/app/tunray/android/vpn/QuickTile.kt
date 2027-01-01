// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.vpn

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Icon
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import app.tunray.android.R
import app.tunray.android.Status
import app.tunray.android.t
import app.tunray.android.ui.MainActivity
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch

class QuickTile : TileService() {
    private var watching: Job? = null

    /** Android shows a new tile as off until it's asked to refresh. */
    override fun onTileAdded() {
        refresh(this)
    }

    // While the shade is open the tile follows every change, not only the one that woke it.
    override fun onStartListening() {
        watching?.cancel()
        watching = MainScope().launch { Tunnel.status.collect { show(it) } }
    }

    override fun onStopListening() {
        watching?.cancel()
        watching = null
    }

    override fun onDestroy() {
        watching?.cancel()
        super.onDestroy()
    }

    override fun onClick() {
        when {
            Tunnel.status.value != Status.Off -> {
                val off = {
                    show(Status.Off)
                    Tunnel.disconnect(this)
                }
                // Whoever holds a locked phone can't take the protection away.
                if (isLocked) unlockAndRun(off) else off()
            }
            Tunnel.permission(this) == null -> {
                // Shown at once, so the tap is answered before the engine is.
                show(Status.Connecting)
                Tunnel.connect(this)
            }
            else -> ask()
        }
    }

    private fun show(status: Status) {
        val tile = qsTile ?: return
        tile.state = if (status == Status.Off) Tile.STATE_INACTIVE else Tile.STATE_ACTIVE
        val name = when (status) {
            Status.Off -> t("Disconnected")
            Status.Connecting -> t("Connecting")
            Status.On -> t("Connected")
            Status.Reconnecting -> t("Reconnecting")
            Status.Blocked -> t("Blocked")
            Status.Waiting -> t("Waiting")
        }
        // Before Android 10 a tile has no second line, so the label itself says it.
        tile.label = if (Build.VERSION.SDK_INT >= 29) "TunRay" else name
        tile.icon = Icon.createWithResource(this, R.drawable.ic_mark)
        if (Build.VERSION.SDK_INT >= 29) tile.subtitle = name
        tile.contentDescription = "TunRay, $name"
        tile.updateTile()
    }

    /** Android's own VPN question can only be shown from an activity. */
    @SuppressLint("StartActivityAndCollapseDeprecated")
    @Suppress("DEPRECATION")
    private fun ask() {
        val open = Intent(this, MainActivity::class.java).setAction(MainActivity.CONNECT).putExtra(MainActivity.KEY, MainActivity.key).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 2, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
        } else {
            startActivityAndCollapse(open)
        }
    }

    companion object {
        fun refresh(context: Context) = runCatching { requestListeningState(context, ComponentName(context, QuickTile::class.java)) }
    }
}
