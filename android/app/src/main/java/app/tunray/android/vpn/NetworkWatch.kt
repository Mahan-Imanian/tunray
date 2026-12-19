// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android.vpn

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.telephony.TelephonyManager
import app.tunray.android.engine.Native
import java.net.Inet4Address
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

enum class Link { None, Wifi, Cellular, Ethernet, Other }

/** Tells the engine which network the phone is on. TunRay itself is outside its VPN, so it sees the real one. */
object NetworkWatch {
    val link = MutableStateFlow(Link.None)

    private var caps: NetworkCapabilities? = null
    private var props: LinkProperties? = null
    private var sent = ""

    fun start(context: Context) {
        val manager = context.getSystemService(ConnectivityManager::class.java)
        val phone = context.getSystemService(TelephonyManager::class.java)
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                caps = null
                props = null
            }

            override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) {
                caps = capabilities
                tell(phone)
            }

            override fun onLinkPropertiesChanged(network: Network, properties: LinkProperties) {
                props = properties
                tell(phone)
            }

            override fun onLost(network: Network) {
                caps = null
                props = null
                link.value = Link.None
                send("")
            }
        }
        // From Android 9 the default network is the VPN even for an app outside it, so the one below is asked for. Up to
        // Android 11 only a real request names the best one, and it also keeps Ethernet up, which Android 9 turns off
        // when the VPN is all that's left asking for a network.
        val real = NetworkRequest.Builder().addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET).addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN).build()
        when {
            Build.VERSION.SDK_INT >= 31 -> manager.registerBestMatchingNetworkCallback(real, callback, Handler(Looper.getMainLooper()))
            Build.VERSION.SDK_INT >= 28 -> manager.requestNetwork(real, callback, Handler(Looper.getMainLooper()))
            else -> manager.registerDefaultNetworkCallback(callback)
        }
    }

    private fun tell(phone: TelephonyManager?) {
        val c = caps ?: return
        val p = props ?: return
        val kind = when {
            c.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> Link.Wifi
            c.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> Link.Cellular
            c.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> Link.Ethernet
            else -> Link.Other
        }
        link.value = kind
        val gateway = p.routes.firstOrNull { it.isDefaultRoute && it.gateway is Inet4Address }?.gateway?.hostAddress?.takeIf { it != "0.0.0.0" }
        send(buildJsonObject {
            put("interface", p.interfaceName.orEmpty())
            put("transport", kind.name.lowercase())
            putJsonArray("ipv4") {
                p.linkAddresses.filter { it.address is Inet4Address }.forEach { a ->
                    addJsonArray {
                        add(a.address.hostAddress)
                        add(a.prefixLength)
                    }
                }
            }
            put("gateway", gateway)
            putJsonArray("dns") { p.dnsServers.forEach { add(it.hostAddress) } }
            put("operator", if (kind == Link.Cellular) phone?.networkOperator.orEmpty() else "")
            put("metered", !c.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED))
        }.toString())
    }

    @Synchronized
    private fun send(json: String) {
        if (json == sent) return
        sent = json
        Native.setNetwork(json)
    }
}
