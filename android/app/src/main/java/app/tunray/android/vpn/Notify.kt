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
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import app.tunray.android.BuildConfig
import app.tunray.android.I18n
import app.tunray.android.R
import app.tunray.android.Status
import app.tunray.android.engine.Snapshot
import app.tunray.android.iso
import app.tunray.android.t
import app.tunray.android.ui.MainActivity
import app.tunray.android.ui.groupName
import java.util.Locale

object Notify {
    const val ID = 1
    private const val FAILED = 2
    private const val UPDATE = 3
    private const val CHANNEL = "connection"
    private const val UPDATES = "updates"
    private const val BACK = "back"

    fun createChannels(context: Context) {
        if (Build.VERSION.SDK_INT < 26) return
        val channel = NotificationChannel(CHANNEL, t("Connection"), NotificationManager.IMPORTANCE_LOW).apply {
            setShowBadge(false)
            description = t("Shows while TunRay is connected.")
        }
        val updates = NotificationChannel(UPDATES, t("New versions"), NotificationManager.IMPORTANCE_LOW)
        val back = NotificationChannel(BACK, t("Reconnected"), NotificationManager.IMPORTANCE_HIGH).apply { description = t("Shows when TunRay got back online while you were away.") }
        context.getSystemService(NotificationManager::class.java).createNotificationChannels(listOf(channel, updates, back))
    }

    fun updateReady(context: Context, version: String) =
        update(context, t("TunRay {v} is ready", "v" to version), t("Tap to install it"), Intent(context, MainActivity::class.java).setAction(MainActivity.UPDATE).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP))

    fun updated(context: Context) = update(context, t("Updated to TunRay {v}", "v" to BuildConfig.VERSION_NAME), null, Intent(context, MainActivity::class.java))

    @SuppressLint("MissingPermission")
    private fun update(context: Context, title: String, text: String?, open: Intent) {
        val notification = NotificationCompat.Builder(context, UPDATES)
            .setSmallIcon(R.drawable.ic_mark)
            .setColor(BRAND)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(PendingIntent.getActivity(context, 4, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
            .setAutoCancel(true)
            .build()
        runCatching { NotificationManagerCompat.from(context).notify(UPDATE, notification) }
    }

    fun clearUpdate(context: Context) = NotificationManagerCompat.from(context).cancel(UPDATE)

    /** A connect that failed while nobody was looking at the app, such as after a restart. */
    @SuppressLint("MissingPermission")
    fun failed(context: Context, why: String = t("Apps use your internet directly"), title: String = t("TunRay couldn't connect"), again: Boolean = false) {
        val open = PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val notification = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_mark)
            .setContentTitle(title)
            .setContentText(why)
            .setStyle(NotificationCompat.BigTextStyle().bigText(why))
            .setContentIntent(open)
            .setAutoCancel(true)
            .apply { if (again) addAction(R.drawable.ic_power_mini, t("Connect"), connect(context)) }
            .build()
        // Without the permission Android drops it.
        runCatching { NotificationManagerCompat.from(context).notify(FAILED, notification) }
    }

    private fun connect(context: Context): PendingIntent {
        val intent = Intent(context, TunRayVpnService::class.java).setAction(TunRayVpnService.CONNECT)
        return if (Build.VERSION.SDK_INT >= 26) PendingIntent.getForegroundService(context, 5, intent, PendingIntent.FLAG_IMMUTABLE) else PendingIntent.getService(context, 5, intent, PendingIntent.FLAG_IMMUTABLE)
    }

    fun clearFailed(context: Context) = NotificationManagerCompat.from(context).cancel(FAILED)

    fun allowed(context: Context) = NotificationManagerCompat.from(context).areNotificationsEnabled()

    /** Pops up once when a connection is back after nothing on the internet answered. */
    @SuppressLint("MissingPermission")
    fun back(context: Context, server: String) {
        val notification = NotificationCompat.Builder(context, BACK)
            .setSmallIcon(R.drawable.ic_mark)
            .setColor(BRAND)
            .setContentTitle(t("TunRay reconnected"))
            .setContentText(server)
            .setContentIntent(PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE))
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setCategory(NotificationCompat.CATEGORY_STATUS)
            .setAutoCancel(true)
            .build()
        runCatching { NotificationManagerCompat.from(context).notify(FAILED, notification) }
    }

    fun connection(context: Context, status: Status, s: Snapshot): Notification {
        val server = s.servers.firstOrNull { it.id == (s.conn.liveId ?: s.conn.targetId) }
        val open = PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val servers = PendingIntent.getActivity(
            context, 3, Intent(context, MainActivity::class.java).setAction(MainActivity.SERVERS).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE,
        )
        fun service(code: Int, action: String) =
            PendingIntent.getService(context, code, Intent(context, TunRayVpnService::class.java).setAction(action), PendingIntent.FLAG_IMMUTABLE)
        val title = when (status) {
            Status.On -> t("Connected")
            Status.Reconnecting -> t("Reconnecting")
            Status.Blocked -> t("Traffic is blocked")
            Status.Waiting -> t("Nothing on the internet answers")
            Status.Connecting, Status.Off -> t("Connecting")
        }
        val where = server?.let { listOf(it.name, groupName(it.group)).filter(String::isNotBlank).joinToString(" · ") }
        val exit = s.conn.exit?.takeIf { status == Status.On }?.let { e ->
            listOfNotNull(e.country?.let { Locale.Builder().setRegion(it).build().getDisplayCountry(I18n.locale) }, iso(e.ip)).joinToString(" · ")
        }
        val text = when {
            status == Status.Blocked -> t("TunRay keeps trying to reconnect. Disconnect to let traffic out.")
            status == Status.Waiting -> if (Tunnel.guard.value == Guard.Strict) t("TunRay connects when something opens. Until then Android keeps apps off the internet.") else t("TunRay connects when something opens. Until then your traffic isn't protected.")
            where != null -> where
            NetworkWatch.link.value == Link.None -> t("Waiting for the internet to come back")
            else -> t("Finding the fastest server")
        }
        return NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_mark)
            .setLargeIcon(logo(context))
            .setContentTitle(title)
            .setContentText(text)
            .setSubText(exit)
            // The exit already shows in the header, so the body keeps to the server.
            .setStyle(NotificationCompat.BigTextStyle().bigText(text))
            .setContentIntent(open)
            // The logo's teal, filled in while connected, so the shade says it at a glance.
            .setColor(BRAND)
            .setColorized(status == Status.On)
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
                if (status == Status.Blocked || status == Status.Waiting) addAction(R.drawable.ic_power_mini, t("Connect again"), service(2, TunRayVpnService.CONNECT))
                addAction(
                    NotificationCompat.Action.Builder(R.drawable.ic_x_mark, if (status == Status.Blocked) t("Let traffic out") else if (status == Status.Waiting) t("Stop") else t("Disconnect"), service(1, TunRayVpnService.DISCONNECT))
                        .setAuthenticationRequired(true).build(),
                )
                if (status != Status.Blocked && status != Status.Waiting) addAction(R.drawable.ic_server_stack, t("Servers"), servers)
            }
            .build()
    }

    private const val BRAND = 0xFF119A90.toInt()
    private var logo: Bitmap? = null

    private fun logo(context: Context): Bitmap? = logo ?: runCatching { BitmapFactory.decodeResource(context.resources, R.drawable.logo) }.getOrNull()?.also { logo = it }
}
