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
import app.tunray.android.engine.Engine
import java.net.Inet4Address
import java.net.Inet6Address
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

enum class Link { None, Wifi, Cellular, Ethernet, Other }

/** Tells the engine which network the phone is on. TunRay itself is outside its VPN, so it sees the real one. */
object NetworkWatch {
    val link = MutableStateFlow(Link.None)
    val changes = MutableStateFlow(0)

    /** The VPNs that are up, TunRay's own included. */
    val vpns = MutableStateFlow(emptySet<Network>())

    /** When the phone moved to the network it's on, or 0 if it hasn't moved since TunRay started. */
    @Volatile var since = 0L
        internal set

    private lateinit var manager: ConnectivityManager
    private var phone: TelephonyManager? = null
    private val main = Handler(Looper.getMainLooper())
    private var now: Network? = null
    private var last: Network? = null
    private var caps: NetworkCapabilities? = null
    private var props: LinkProperties? = null
    private var sent = ""
    private var engine = false

    private val callback: ConnectivityManager.NetworkCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            main.removeCallbacks(askAgain)
            if (network != now) {
                if (network != last && last != null) since = System.currentTimeMillis()
                changes.value++
            }
            last = network
            now = network
            caps = null
            props = null
            // From Android 8 both follow by themselves. Before that they may not come at all.
            if (Build.VERSION.SDK_INT < 26) {
                caps = manager.getNetworkCapabilities(network)
                props = manager.getLinkProperties(network)
                tell()
            }
        }

        override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) {
            if (network != now) return
            caps = capabilities
            tell()
        }

        override fun onLinkPropertiesChanged(network: Network, properties: LinkProperties) {
            if (network != now) return
            props = properties
            tell()
        }

        override fun onLost(network: Network) {
            if (network != now) return
            now = null
            caps = null
            props = null
            link.value = Link.None
            send("")
            if (Build.VERSION.SDK_INT in 28..30) main.postDelayed(askAgain, ASK_AGAIN_MS)
        }
    }

    /**
     * Android 9 can turn Ethernet off when a VPN opens, although it was asked to keep it, and then leaves it off. All
     * an app can do is ask again, which doesn't always bring it back.
     */
    private val askAgain: Runnable = object : Runnable {
        override fun run() {
            if (now != null) return
            runCatching { manager.unregisterNetworkCallback(callback) }
            runCatching { listen() }
            main.postDelayed(this, ASK_AGAIN_MS * 6)
        }
    }

    private const val ASK_AGAIN_MS = 5_000L

    fun start(context: Context) {
        manager = context.getSystemService(ConnectivityManager::class.java)
        phone = context.getSystemService(TelephonyManager::class.java)
        main.post { listen() }
        manager.registerNetworkCallback(
            NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_VPN).removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN).build(),
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) = vpns.update { it + network }
                override fun onLost(network: Network) = vpns.update { it - network }
            },
        )
    }

    private fun listen(): Unit {
        // From Android 9 the default network is the VPN even for an app outside it, so the one below is asked for. Up to
        // Android 11 only a real request names the best one, and it also keeps Ethernet up, which Android 9 turns off
        // when the VPN is all that's left asking for a network.
        val real = NetworkRequest.Builder().addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET).addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN).build()
        when {
            Build.VERSION.SDK_INT >= 31 -> manager.registerBestMatchingNetworkCallback(real, callback, main)
            Build.VERSION.SDK_INT >= 28 -> manager.requestNetwork(real, callback, main)
            Build.VERSION.SDK_INT >= 26 -> manager.registerDefaultNetworkCallback(callback, main)
            else -> manager.registerDefaultNetworkCallback(callback)
        }
    }

    /** What was seen while the engine loaded is told to it now. */
    @Synchronized
    fun engineReady() {
        engine = true
        Engine.bridge.setNetwork(sent)
    }

    private fun tell() {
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
            put("handle", now?.networkHandle ?: 0)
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
            putJsonArray("ipv6") {
                p.linkAddresses.filter { it.address is Inet6Address }.forEach { a ->
                    addJsonArray {
                        // Link-local ones come with the interface's name after a %.
                        add(a.address.hostAddress.orEmpty().substringBefore('%'))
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
        if (engine) Engine.bridge.setNetwork(json)
    }
}
