// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import app.tunray.android.R
import app.tunray.android.engine.Conn
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Phase
import app.tunray.android.iso
import app.tunray.android.t
import java.net.Inet4Address
import java.net.NetworkInterface
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.put

@Composable
fun PortsScreen(model: AppModel) {
    val settings by Engine.settings.collectAsState()
    val s by rememberState { it.copy(conn = it.conn.copy(traffic = null), health = emptyList()) }
    val near = remember(settings, s.conn.since) { nearAddress() }
    PortsContent(model, settings, s.conn, near)
}

@Composable
fun PortsContent(model: AppModel, s: JsonObject, conn: Conn, near: String?) {
    val context = LocalContext.current
    var asking by remember { mutableStateOf<String?>(null) }
    val on = s.flag("fixed_ports")
    val shared = on && s.flag("allow_lan")
    Column(Modifier.fillMaxSize()) {
        TopBar(t("Local ports"), { model.back() })
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).align(Alignment.CenterHorizontally).widthIn(max = 720.dp).padding(horizontal = 16.dp)) {
            Panel(Modifier.padding(top = 8.dp)) {
                SwitchRow(t("Use TunRay as a proxy"), on, t("Opens two ports for other apps and devices. Apps on this device can then tell that TunRay is running.")) { to -> model.setting { put("fixed_ports", to) } }
            }
            if (on) {
                Spacer(Modifier.height(12.dp))
                Panel {
                    SettingRow(t("SOCKS5 port"), note = t("For apps with a SOCKS proxy setting, like Telegram."), trailing = { Now(iso(s.number("socks_port", 10880).toString())) }) { asking = "socks_port" }
                    SettingRow(t("HTTP port"), note = t("For browsers and apps with an HTTP proxy setting."), trailing = { Now(iso(s.number("http_port", 10881).toString())) }) { asking = "http_port" }
                    SwitchRow(t("Ask for a password"), s.flag("local_auth", true), t("Apps need the username and password from the copied address, so nothing uses the connection without you knowing.")) { to -> model.setting { put("local_auth", to) } }
                    SwitchRow(t("Share with other devices"), shared, t("Devices on the same Wi-Fi or on your hotspot can use these ports too.")) { to -> model.setting { put("allow_lan", to) } }
                }
                SectionTitle(t("Addresses to copy"))
                if (conn.phase != Phase.On || conn.socks == null) Prose(t("They are ready once you're connected."), Modifier.padding(horizontal = 4.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                else Panel {
                    val auth = conn.auth?.let { "$it@" }.orEmpty()
                    for (host in listOfNotNull("127.0.0.1", near.takeIf { shared })) for ((kind, address) in listOf("socks5" to conn.socks, "http" to conn.http)) if (address != null) {
                        val place = host + ":" + address.substringAfterLast(':')
                        SettingRow(if (host == near) t("For other devices") else t("For apps on this device"), note = iso("$kind://$place"), icon = R.drawable.ic_document_duplicate, trailing = {}) {
                            copy(context, "$kind://$auth$place", secret = auth.isNotEmpty())
                            if (android.os.Build.VERSION.SDK_INT < 33) model.say(t("Address copied"), Tone.Good)
                        }
                    }
                }
            }
            Spacer(Modifier.height(24.dp + roomBelow()))
        }
    }
    asking?.let { key -> AskNumber(if (key == "socks_port") t("SOCKS5 port") else t("HTTP port"), s.number(key, if (key == "socks_port") 10880 else 10881), 1024..65535, { asking = null }) { model.setting { put(key, it) } } }
}

private fun nearAddress(): String? = runCatching {
    NetworkInterface.getNetworkInterfaces().asSequence().filter { it.isUp && !it.isLoopback && !it.isPointToPoint }
        .flatMap { it.inetAddresses.asSequence() }.firstOrNull { it is Inet4Address && it.isSiteLocalAddress }?.hostAddress
}.getOrNull()

/** What the app does without being asked, in plain words. */
@Composable
fun PrivacyScreen(model: AppModel) = Column(Modifier.fillMaxSize()) {
    TopBar(t("Privacy"), { model.back() })
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).align(Alignment.CenterHorizontally).widthIn(max = 720.dp).padding(horizontal = 16.dp)) {
        Panel(Modifier.padding(top = 8.dp).fillMaxWidth()) {
            for ((icon, text) in listOf(
                R.drawable.ic_lock_closed to t("Your servers, rules and activity stay on this device. There are no accounts and no analytics."),
                R.drawable.ic_signal to t("One small reachability check through your server every 30 seconds, only while connected."),
                R.drawable.ic_wifi to t("When a connection fails, one direct check to the test address and to 1.1.1.1, to tell whether your internet, your network or the server is the problem."),
                R.drawable.ic_funnel to t("A server that your network blocks may be tried with a decoy: your network sees the name chatgpt.com first. Nothing is sent to ChatGPT."),
                R.drawable.ic_globe_alt to t("A server's flag comes from a table inside the app. A test also asks Cloudflare, through the server, which country websites see."),
                R.drawable.ic_speedometer to t("Speed tests download from Cloudflare, or the address you set under Testing, only when you run one."),
                R.drawable.ic_arrow_path to t("Subscriptions are updated over every route at once, so the provider can see your own IP address."),
                R.drawable.ic_arrow_down_tray to t("While automatic updates are on, TunRay asks GitHub for a new version when it opens and every 6 hours, and downloads it on Wi-Fi."),
                R.drawable.ic_document_text to t("A backup file holds your servers' passwords in plain text. TunRay only writes it when you ask, and never sends it anywhere."),
            )) SettingRow(text, icon = icon)
        }
        Spacer(Modifier.height(24.dp + roomBelow()))
    }
}
