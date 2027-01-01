// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

package app.tunray.android

import app.tunray.android.engine.Notice

data class Message(val title: String, val body: String? = null, val detail: String? = null, val error: Boolean = true, val filtered: Boolean = false, val tried: Boolean = false)

/** What happened and what to do next, in the app's language. The codes are the engine's (`cause_of` in vpnd). */
fun explain(n: Notice): Message {
    val name = iso(flagged(n.server.orEmpty()).second)
    val why = when (n.cause) {
        "port_taken" -> joined(t("Another app is using one of the local ports TunRay needs."), t("Restart the device, or close the other VPN or proxy app."))
        "lookup_failed" -> joined(t("The server's address couldn't be looked up."), t("Check that your internet works, then try again."))
        "core_missing" -> joined(t("A part of TunRay is missing or was changed."), t("Install TunRay again to put it back."))
        "core_failed", "core_crashed" -> joined(t("The engine behind the connection didn't start."), t("Try again, or restart TunRay if it keeps failing."))
        "entry_gone" -> joined(t("Its entry server was removed, and it never connects directly."), t("Pick another entry server for it, or None."))
        "no_ipv6" -> joined(t("The server's address is IPv6, and this internet connection has none."), t("Try another server."))
        "insecure_link" -> joined(t("This link turns certificate checks off (insecure=1), which Xray no longer allows."), t("Ask your provider for a newer link."))
        else -> null
    }
    val network = when (n.diagnosis) {
        "offline" -> t("Nothing on the internet answers. Check Wi-Fi or mobile data. If they're on, the internet may be down where you are.")
        "filtered" -> joined(t("This network only lets some sites through."), t("Use another server or network."))
        "name_blocked" -> t("This network probably blocks this server by its name. Try another server, or another network.")
        "server" -> t("Your internet works, so this server is blocked or offline. Try another server.")
        else -> null
    }
    val tried = n.triedWays && n.diagnosis != "offline"
    val filtered = n.diagnosis in setOf("filtered", "name_blocked") && !n.triedWays
    val kept = n.kept?.takeIf { it.isNotEmpty() }?.let { t("Still connected through {name}", "name" to iso(flagged(it).second)) + "." }
    val body = listOfNotNull(kept, why, network, if (tried) triedAll() else null).joinToString("\n").ifEmpty { null }
    return when (n.kind) {
        "vpn_permission" -> Message(t("Android didn't allow the VPN"), t("Another app may be set as the always-on VPN. Check Android's VPN settings, then connect again."))
        "no_servers" -> Message(t("No servers yet"), t("Add a subscription or a link first."))
        "none_answered" -> Message(t("No server answered"), n.amount?.takeIf { it > 0 }?.let(::leftOut) ?: t("Your servers may be blocked on this network. Update the subscription, or try another group or network."))
        "only_udp" -> Message(t("UDP doesn't get through here"), t("UDP doesn't get through on this network right now, and all your servers need it. Add a server that uses TCP."))
        "group_udp" -> Message(t("UDP doesn't get through here"), t("The servers TunRay may use here all need UDP, which doesn't get through on this network right now. Pick a server from another group."))
        "entry_gone" -> Message(
            if (n.server.isNullOrEmpty()) t("An entry server was removed") else t("{name} was removed", "name" to name),
            joined(t("Servers that used it as their entry server: {n}.", "n" to (n.amount ?: 0)), if (n.cause == "entry_gone") t("Those set to Always won't connect until you pick another.") else ""),
        )
        "connect_failed" -> Message(t("Couldn't connect to {name}", "name" to name), body, n.detail.takeIf { body == null }, filtered = filtered, tried = tried)
        "switch_failed" -> Message(t("{name} didn't answer", "name" to name), body, filtered = filtered, tried = tried)
        "server_down" -> Message(t("Your server isn't answering"), when {
            n.amount == null || n.diagnosis != "server" -> network ?: t("TunRay is looking for another one.")
            else -> leftOut(n.amount)
        }, filtered = filtered)
        "rules_unmet" -> Message(t("{name} doesn't fit your switching rules", "name" to name), t("No other server that fits them answered, so TunRay stays on it."))
        "trying_next" -> Message(t("Connecting to {name}", "name" to name), t("{name} didn't answer, so TunRay tested your other servers.", "name" to iso(flagged(n.kept.orEmpty()).second)), error = false)
        "tests_blocked" -> Message(t("Failed tests weren't saved"), if (n.diagnosis == "offline") t("The internet connection dropped during the test, so a failed result may not mean the server is down. Results left out: {n}.", "n" to (n.amount ?: 0)) else n.detail, error = false)
        "sub_expiring" -> if (n.amount == 0L) Message(t("{name} has expired", "name" to name), t("Renew it with your provider to keep using its servers."))
        else Message(t("{name} expires in {n} days", "name" to name, "n" to (n.amount ?: 0)), t("Renew it with your provider to keep using its servers."))
        "sub_quota" -> Message(t("{name} has used {n}% of its traffic", "name" to name, "n" to (n.amount ?: 0)), t("Renew it with your provider to keep using its servers."))
        "moved_faster" -> Message(t("Moved to {name}", "name" to name), t("It answers in {ms} ms, much faster than {name}.", "ms" to (n.amount ?: 0), "name" to iso(n.kept.orEmpty())), error = false)
        else -> Message(t(n.title.ifEmpty { "Something went wrong" }), body ?: n.detail?.let { t(it) }, error = n.level == "error")
    }
}

fun triedAll() = t("TunRay also tried the ways past a filter, and none got through.")

private fun leftOut(n: Long) = if (n == 1L) t("1 server that worked is left out by your switching rules.") else t("{n} servers that worked are left out by your switching rules.", "n" to n)

/** The engine's own words for a failed download are technical, so they go below what to do about it. */
fun importFailed(error: String): Message = if (error.startsWith("Couldn't download it")) {
    Message(t("The subscription didn't download."), t("Check the address and your internet. If your provider is blocked here, connect to another server first."), error.substringAfter(": ", "").substringAfterLast("error: ").ifEmpty { null })
} else {
    Message(t(error.ifEmpty { "Something went wrong" }))
}
