// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import app.tunray.android.engine.Engine
import app.tunray.android.engine.Server
import app.tunray.android.iso
import app.tunray.android.t
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put

/** The ports WARP answers on, the usual one first. HTTP/2 is only known to answer on 443. */
private val wireguardPorts = listOf(
    2408, 500, 1701, 4500, 854, 859, 864, 878, 880, 890, 891, 894, 903, 908, 928, 934, 939, 942, 943, 945, 946, 955, 968, 987, 988, 1002, 1010, 1014, 1018, 1070, 1074, 1180, 1387, 1843, 2371, 2506, 3138, 3476, 3581, 3854, 4177, 4198, 4233,
    5279, 5956, 7103, 7152, 7156, 7281, 7559, 8319, 8742, 8854, 8886,
)
private val masquePorts = listOf(443, 8095, 1701, 4500, 4443, 8443, 500)

private enum class Family { V4, V6, Own }

/** What the engine accepts as a site name: a host name with a dot, not an address. Empty means Cloudflare's own. */
internal fun siteNameOk(text: String): Boolean {
    val s = text.trim().removeSuffix(".")
    if (s.isEmpty()) return true
    if (s.length > 253 || '.' !in s || s.all { it.isDigit() || it == '.' }) return false
    return s.split('.').all { Regex("[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?").matches(it) }
}

internal fun ipOk(text: String): Boolean {
    val s = text.trim()
    if (':' in s) return Regex("[0-9a-fA-F:]{3,39}").matches(s) && s.split(':').size <= 8
    val parts = s.split('.')
    return parts.size == 4 && parts.all { it.length in 1..3 && it.all(Char::isDigit) && it.toInt() <= 255 }
}

/** A WARP server set up without looking for what works, or [server] changed. It stays on WireGuard or on MASQUE, since each has its own keys. */
@Composable
internal fun WarpByHand(model: AppModel, server: Server?, onClose: () -> Unit) {
    val old = server?.warp
    fun JsonObject.on(key: String) = (this[key] as? JsonPrimitive)?.booleanOrNull == true
    fun JsonObject.word(key: String) = (this[key] as? JsonPrimitive)?.contentOrNull.orEmpty()
    var name by remember { mutableStateOf("") }
    var way by remember { mutableStateOf(if (old == null || old.on("http2") && !old.on("wireguard")) "h2" else if (old.on("wireguard")) "wg" else "h3") }
    val saved = old?.let { it.word("address").ifEmpty { if (it.on("second")) "188.114.96.1" else "" } }.orEmpty()
    var family by remember { mutableStateOf(if (saved.isNotEmpty()) Family.Own else if (old?.on("ipv6") == true) Family.V6 else Family.V4) }
    var address by remember { mutableStateOf(saved) }
    var site by remember { mutableStateOf(old?.word("sni") ?: "chatgpt.com") }
    var opener by remember { mutableStateOf(old == null || old.on("http2") || old.on("opener")) }
    var port by remember { mutableStateOf(old?.number("port")?.takeIf { it > 0 } ?: if (way == "wg") wireguardPorts[0] else masquePorts[0]) }
    var decoy by remember { mutableStateOf(old?.on("decoy") == true) }
    var ports by remember { mutableStateOf(false) }
    val wireguard = way == "wg"
    val stun = old?.on("stun") == true
    val badAddress = family == Family.Own && !ipOk(address)
    val badSite = !wireguard && !siteNameOk(site)
    if (ports) {
        PickSheet(t("Port"), null, (if (wireguard) wireguardPorts else masquePorts).map { it to iso(it.toString()) }, port, { ports = false }) { port = it }
        return
    }
    Sheet(onClose, if (server == null) t("Set up WARP by hand") else t("WARP options"), footer = {
        MainButton(if (server == null) t("Add") else t("Save"), Modifier.fillMaxWidth(), enabled = !badAddress && !badSite) {
            onClose()
            model.run {
                val own = if (family == Family.Own) address.trim() else ""
                Engine.request(if (server == null) "add_warp" else "edit_warp") {
                    if (server == null) put("name", name.trim()) else put("id", server.id)
                    put("wireguard", wireguard)
                    put("http2", way == "h2")
                    put("sni", if (wireguard) "" else site.trim())
                    put("ipv6", if (own.isNotEmpty()) ':' in own else family == Family.V6)
                    put("opener", opener)
                    put("stun", wireguard && stun)
                    put("decoy", way == "h2" && decoy)
                    put("port", if (way == "h2") masquePorts[0] else port)
                    put("address", own)
                }
                if (server == null) model.open(Tab.Servers)
            }
        }
    }) {
        Column(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(14.dp)) {
            if (server == null) Field(name, t("Name"), "WARP", null) { name = it }
            if (server == null || !wireguard) {
                Label(t("Transport"))
                Choices(listOf("h2" to "HTTP/2", "h3" to "HTTP/3") + if (server == null) listOf("wg" to "WireGuard") else emptyList(), way) {
                    if ((it == "wg") != wireguard) port = if (it == "wg") wireguardPorts[0] else masquePorts[0]
                    way = it
                }
            }
            Label(t("WARP address"))
            Choices(listOf(Family.V4 to "IPv4", Family.V6 to "IPv6", Family.Own to t("Other")), family) { family = it }
            if (family == Family.Own) Field(address, t("IP address"), if (wireguard) "188.114.97.7" else "162.159.198.40", if (badAddress && address.isNotEmpty()) t("The address must be an IP address, such as 188.114.97.7") else null, plain = true) { address = it }
            if (!wireguard) Field(site, t("Site name the network sees (SNI)"), t("Cloudflare's own"), if (badSite) t("The SNI must be a domain name, such as chatgpt.com") else null, plain = true) { site = it }
            if (way == "h2") Panel { SwitchRow(t("Show an allowed site first (decoy)"), decoy, t("It helps on networks that block connections by site name.")) { decoy = it } }
            else Panel {
                SettingRow(t("Port"), note = iso(port.toString())) { ports = true }
                SwitchRow(
                    if (wireguard && !stun) t("Send random packets first") else t("Start like a call (STUN)"), opener,
                    if (wireguard && !stun) t("It helps on networks that recognise how a WireGuard connection starts.") else t("It helps on networks that cut UDP they don't recognise."),
                ) { opener = it }
            }
        }
    }
}

@Composable
private fun Label(text: String) = Text(text, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

/** A line of text to fill in. [wrong] says what is wrong with it. */
@Composable
internal fun Field(value: String, label: String, hint: String, wrong: String?, plain: Boolean = false, modifier: Modifier = Modifier, onChange: (String) -> Unit) = OutlinedTextField(
    value, onChange, modifier.fillMaxWidth().typed(), label = { Text(label) }, placeholder = { Text(hint) }, singleLine = true, isError = wrong != null,
    supportingText = wrong?.let { { Prose(it, style = LocalTextStyle.current) } }, keyboardOptions = if (plain) exact else androidx.compose.foundation.text.KeyboardOptions.Default,
    textStyle = MaterialTheme.typography.bodyLarge.let { if (plain) it.copy(textDirection = TextDirection.Ltr) else it }, shape = RoundedCornerShape(12.dp),
)
