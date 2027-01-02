package com.cryptypus.voicelink.engine

import java.net.Inet4Address
import java.net.Inet6Address
import java.net.NetworkInterface

data class LocalInterface(
    val ip: String,
    val label: String,
    val kind: String // "tailscale", "wifi", "ethernet", "cellular", "ipv4", "ipv6"
)

data class LocalNetInfo(
    val tailscaleIp: String?,
    val ipv4: List<String>,
    val ipv6: List<String>,
    val interfaces: List<LocalInterface> = emptyList()
) {
    fun bestHost(): String = tailscaleIp ?: ipv4.firstOrNull() ?: ipv6.firstOrNull() ?: "127.0.0.1"
}

object VlkLocalNet {
    fun isTailscaleIpv4(ip: String): Boolean {
        val parts = ip.split(".")
        if (parts.size != 4) return false
        val a = parts[0].toIntOrNull() ?: return false
        val b = parts[1].toIntOrNull() ?: return false
        return a == 100 && b in 64..127
    }

    fun inspect(): LocalNetInfo {
        var tailscale: String? = null
        val wifiV4 = mutableListOf<String>()
        val ethV4 = mutableListOf<String>()
        val otherV4 = mutableListOf<String>()
        val v6List = mutableListOf<String>()
        val ifaceEntries = mutableListOf<LocalInterface>()
        val seen = mutableSetOf<String>()

        fun push(ip: String, label: String, kind: String) {
            if (seen.add(ip)) ifaceEntries.add(LocalInterface(ip, label, kind))
        }

        try {
            val ifaces = NetworkInterface.getNetworkInterfaces()
            while (ifaces != null && ifaces.hasMoreElements()) {
                val iface = ifaces.nextElement()
                if (!iface.isUp || iface.isLoopback) continue
                val name = iface.name.lowercase()
                val isWifi = name.startsWith("wlan") || name.startsWith("swlan") || name.startsWith("ap")
                val isEth = name.startsWith("eth") || name.startsWith("en")
                val isCell = name.startsWith("rmnet") || name.startsWith("ccmni") || name.startsWith("pdp")
                val addrs = iface.inetAddresses
                while (addrs.hasMoreElements()) {
                    val addr = addrs.nextElement()
                    if (addr.isLoopbackAddress || addr.isLinkLocalAddress) continue
                    when (addr) {
                        is Inet4Address -> {
                            val ip = addr.hostAddress ?: continue
                            when {
                                isTailscaleIpv4(ip) -> {
                                    if (tailscale == null) tailscale = ip
                                    push(ip, "Tailscale", "tailscale")
                                }
                                isWifi -> {
                                    wifiV4.add(ip)
                                    push(ip, "Wi-Fi / LAN", "wifi")
                                }
                                isEth -> {
                                    ethV4.add(ip)
                                    push(ip, "Ethernet", "ethernet")
                                }
                                isCell -> {
                                    otherV4.add(ip)
                                    push(ip, "Mobile Data", "cellular")
                                }
                                else -> {
                                    otherV4.add(ip)
                                    push(ip, "Network (${iface.name})", "ipv4")
                                }
                            }
                        }
                        is Inet6Address -> {
                            val ip = (addr.hostAddress ?: continue).substringBefore('%')
                            if (!ip.startsWith("fe80", ignoreCase = true) && !v6List.contains(ip)) {
                                v6List.add(ip)
                            }
                        }
                    }
                }
            }
        } catch (_: Exception) {}

        // Order: Tailscale -> Wi-Fi -> Ethernet -> Other IPv4 -> IPv6
        val ordered = ifaceEntries.sortedBy {
            when (it.kind) {
                "tailscale" -> 0
                "wifi" -> 1
                "ethernet" -> 2
                "ipv4" -> 3
                "cellular" -> 4
                else -> 5
            }
        }.toMutableList()

        v6List.distinct().forEachIndexed { idx, ip ->
            if (seen.add(ip)) {
                ordered.add(LocalInterface(ip, if (v6List.size > 1) "IPv6 #${idx + 1}" else "IPv6", "ipv6"))
            }
        }

        val mergedV4 = (wifiV4 + ethV4 + otherV4).distinct()
        return LocalNetInfo(
            tailscaleIp = tailscale,
            ipv4 = mergedV4,
            ipv6 = v6List.distinct(),
            interfaces = ordered
        )
    }

    fun buildInviteLink(host: String, port: Int): String {
        val h = if (host.contains(":") && !host.startsWith("[")) "[$host]" else host
        return "voicelink://$h:$port"
    }

    data class ParsedInvite(val host: String, val port: Int?)

    /**
     * Extracts a `voicelink://host:port` invite (or bare `host:port` / `[ipv6]:port`) from any pasted text.
     * Returns null when the input does not look like a valid invite or endpoint.
     */
    fun parseInvite(raw: String): ParsedInvite? {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return null
        val match = Regex("voicelink://([^\\s?#]+)", RegexOption.IGNORE_CASE).find(trimmed)
        val hasScheme = match != null
        val body = (match?.groupValues?.getOrNull(1) ?: trimmed)
            .trimEnd('/', '.', ',', ';', '!', ')', '>', '"', '\'')
        if (body.isEmpty()) return null

        // [IPv6]:port
        if (body.startsWith("[")) {
            val end = body.indexOf(']')
            if (end <= 1) return null
            val host = body.substring(1, end).trim()
            val port = if (end + 1 < body.length && body[end + 1] == ':') {
                body.substring(end + 2).takeWhile { it.isDigit() }.toIntOrNull()?.takeIf { it in 1..65535 }
            } else null
            return if (host.isNotEmpty()) ParsedInvite(host, port) else null
        }

        val colons = body.count { it == ':' }
        if (colons == 1) {
            val idx = body.indexOf(':')
            val host = body.substring(0, idx).trim()
            val portStr = body.substring(idx + 1).takeWhile { it.isDigit() }
            val port = portStr.toIntOrNull()?.takeIf { it in 1..65535 }
            if (host.isEmpty()) return null
            return if (hasScheme || port != null) ParsedInvite(host, port) else null
        }
        return if (hasScheme) ParsedInvite(body, null) else null
    }
}
