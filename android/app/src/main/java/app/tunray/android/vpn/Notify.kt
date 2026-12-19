// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.vpn

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import app.tunray.android.R
import app.tunray.android.Status
import app.tunray.android.engine.Snapshot
import app.tunray.android.t
import app.tunray.android.ui.MainActivity

object Notify {
    const val ID = 1
    private const val FAILED = 2
    private const val CHANNEL = "connection"

    fun createChannels(context: Context) {
        if (Build.VERSION.SDK_INT < 26) return
        val channel = NotificationChannel(CHANNEL, t("Connection"), NotificationManager.IMPORTANCE_LOW).apply {
            setShowBadge(false)
            description = t("Shows while TunRay is connected.")
        }
        context.getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
    }

    /** A connect that failed while nobody was looking at the app, such as after a restart. */
    @SuppressLint("MissingPermission")
    fun failed(context: Context) {
        val open = PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val notification = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_mark)
            .setContentTitle(t("TunRay couldn't connect"))
            .setContentText(t("Apps use your internet directly"))
            .setContentIntent(open)
            .setAutoCancel(true)
            .build()
        // Without the permission Android drops it.
        runCatching { NotificationManagerCompat.from(context).notify(FAILED, notification) }
    }

    fun clearFailed(context: Context) = NotificationManagerCompat.from(context).cancel(FAILED)

    fun connection(context: Context, status: Status, s: Snapshot): Notification {
        val server = s.servers.firstOrNull { it.id == (s.conn.liveId ?: s.conn.targetId) }
        val open = PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val stop = PendingIntent.getService(
            context, 1, Intent(context, TunRayVpnService::class.java).setAction(TunRayVpnService.DISCONNECT), PendingIntent.FLAG_IMMUTABLE,
        )
        val title = when (status) {
            Status.On -> t("Connected")
            Status.Reconnecting -> t("Reconnecting")
            Status.Blocked -> t("Traffic is blocked")
            Status.Connecting, Status.Off -> t("Connecting")
        }
        val text = when {
            status == Status.Blocked -> t("The connection ended. Connect again, or disconnect to let traffic out.")
            server != null -> listOf(server.name, server.group).filter(String::isNotBlank).joinToString(" · ")
            NetworkWatch.link.value == Link.None -> t("Waiting for the internet to come back")
            else -> t("Finding the fastest server")
        }
        return NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_mark)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(open)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setSilent(true)
            .setCategory(Notification.CATEGORY_SERVICE)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .setShowWhen(status == Status.On)
            .apply {
                if (status == Status.On && s.conn.since != null) {
                    setUsesChronometer(true)
                    setWhen(s.conn.since)
                }
            }
            .addAction(0, t("Disconnect"), stop)
            .build()
    }
}
