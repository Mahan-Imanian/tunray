// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import android.content.Context
import android.content.SharedPreferences
import android.telephony.TelephonyManager
import androidx.core.content.edit
import app.tunray.android.engine.Engine
import java.net.Inet4Address
import java.net.InetAddress
import java.util.Locale
import java.util.TimeZone
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/** The country each server stands in, by its address, so a list has its flags before anything connects. Works offline. */
object Places {
    /** Servers here mostly pass traffic on to another country, so where they stand says little. */
    private val relays = setOf("IR", "CN", "RU", "TM")

    private val known = ConcurrentHashMap<String, String>()
    /** Where the phone is, which is also where WARP usually comes out. */
    @Volatile
    var home: String? = null
        private set

    private lateinit var kept: SharedPreferences

    fun of(address: String?): String? = address?.let { known[it] }?.ifEmpty { null }

    fun locate(context: Context): String? {
        val phone = context.getSystemService(TelephonyManager::class.java)
        val zone = runCatching { android.icu.util.TimeZone.getRegion(TimeZone.getDefault().id) }.getOrNull()
        home = listOfNotNull(phone?.networkCountryIso, phone?.simCountryIso, zone).firstOrNull { it.length == 2 && it.all(Char::isLetter) }?.uppercase(Locale.ROOT)
        return home
    }

    fun start(context: Context, scope: CoroutineScope) {
        val app = context.applicationContext
        scope.launch {
            withContext(Dispatchers.IO) {
                kept = app.getSharedPreferences("places", Context.MODE_PRIVATE)
                for ((host, code) in kept.all) if (code is String) known[host] = code
            }
            Engine.state.map { it.servers }.distinctUntilChanged { a, b -> a === b }.collectLatest { servers ->
                if (home == null) locate(app)
                val open = servers.filter { it.land == null && it.address != null }
                learn(app, open.map { it.address!! }.filter { literal(it) != null })
                // A name is only looked up for a server that was tested, since the test did the same.
                learn(app, open.filter { it.testedAt != null }.map { it.address!! })
                if (open.any { of(it.address) != null } || servers.any { it.warp != null && it.land == null }) Engine.placed()
            }
        }
    }

    private suspend fun learn(context: Context, hosts: List<String>) = withContext(Dispatchers.IO) {
        val new = hosts.distinct().filter { !known.containsKey(it) }
        if (new.isEmpty()) return@withContext
        val found = new.chunked(16).flatMap { some ->
            some.map { host -> async { host to (literal(host) ?: withTimeoutOrNull(4_000) { look(host) }) } }.awaitAll()
        }.mapNotNull { (host, at) -> at?.let { host to it } }
        if (found.isEmpty()) return@withContext
        val codes = context.assets.open("places.bin").use { countriesIn(it.readBytes(), found.map { (_, at) -> at }) }
        for ((host, at) in found) known[host] = codes[at]?.takeIf { it !in relays }.orEmpty()
        kept.edit {
            if (known.size > 4000) clear()
            for ((host, at) in found) if (literal(host) == null) putString(host, codes[at].orEmpty().takeIf { it !in relays }.orEmpty())
        }
    }

    private fun look(host: String): Long? = runCatching { InetAddress.getAllByName(host).firstOrNull { it is Inet4Address }?.hostAddress?.let(::literal) }.getOrNull()
}

/** An IPv4 address as a number, or null for a name. */
internal fun literal(host: String): Long? {
    val parts = host.split('.')
    if (parts.size != 4) return null
    return parts.fold(0L) { sum, part -> sum * 256 + (part.toIntOrNull()?.takeIf { it in 0..255 && part.length <= 3 } ?: return null) }
}

/** The countries of some addresses, read in one pass from the table scripts/android-places.mjs makes. */
internal fun countriesIn(table: ByteArray, addresses: Collection<Long>): Map<Long, String> {
    val wanted = addresses.distinct().sorted()
    val out = HashMap<Long, String>()
    val count = table[0].toInt() and 255
    var at = 1 + count * 2
    fun number(): Long {
        var n = 0L
        var shift = 0
        while (true) {
            val b = table[at++].toInt()
            n = n or ((b and 127).toLong() shl shift)
            if (b >= 0) return n
            shift += 7
        }
    }
    var next = 0L
    var i = 0
    while (at < table.size && i < wanted.size) {
        val from = next + number()
        val to = from + number()
        val code = 1 + (table[at++].toInt() and 255) * 2
        next = to + 1
        while (i < wanted.size && wanted[i] < from) i++
        while (i < wanted.size && wanted[i] <= to) out[wanted[i++]] = String(charArrayOf(table[code].toInt().toChar(), table[code + 1].toInt().toChar()))
    }
    return out
}
