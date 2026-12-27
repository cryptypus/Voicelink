package expo.modules.voicelinknative

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.net.wifi.WifiManager
import java.net.Inet4Address
import java.net.Inet6Address
import java.net.NetworkInterface
import java.util.concurrent.ConcurrentHashMap

/**
 * Android NsdManager LAN auto-discovery for `_voicelink._udp.` services,
 * plus local IPv4/IPv6/Tailscale address inspection.
 */
class VlkDiscovery(
    private val context: Context,
    private val onPeersChanged: (List<Map<String, Any?>>) -> Unit
) {
    private val serviceType = "_voicelink._udp."
    private val nsd = context.getSystemService(Context.NSD_SERVICE) as? NsdManager
    private var multicastLock: WifiManager.MulticastLock? = null
    private var discoveryListener: NsdManager.DiscoveryListener? = null
    private val peers = ConcurrentHashMap<String, MutableMap<String, Any?>>()

    fun start() {
        stop()
        try {
            val wm = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
            multicastLock = wm?.createMulticastLock("voicelink_mdns")?.apply {
                setReferenceCounted(false)
                acquire()
            }
        } catch (_: Exception) {}

        val listener = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(regType: String) {}
            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {}
            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {}
            override fun onDiscoveryStopped(serviceType: String) {}

            override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                try {
                    nsd?.resolveService(serviceInfo, object : NsdManager.ResolveListener {
                        override fun onResolveFailed(si: NsdServiceInfo, errorCode: Int) {}
                        override fun onServiceResolved(si: NsdServiceInfo) {
                            val host = si.host ?: return
                            val name = si.serviceName ?: "VoiceLink Receiver"
                            val map = peers.getOrPut(name) {
                                mutableMapOf(
                                    "displayName" to name,
                                    "fullname" to "$name.$serviceType",
                                    "port" to si.port
                                )
                            }
                            map["port"] = si.port
                            val ip = host.hostAddress?.substringBefore('%')
                            if (host is Inet4Address) map["ipv4"] = ip
                            if (host is Inet6Address) map["ipv6"] = ip
                            emit()
                        }
                    })
                } catch (_: Exception) {}
            }

            override fun onServiceLost(serviceInfo: NsdServiceInfo) {
                peers.remove(serviceInfo.serviceName)
                emit()
            }
        }
        discoveryListener = listener
        try {
            nsd?.discoverServices(serviceType, NsdManager.PROTOCOL_DNS_SD, listener)
        } catch (_: Exception) {}
    }

    fun stop() {
        discoveryListener?.let {
            try { nsd?.stopServiceDiscovery(it) } catch (_: Exception) {}
        }
        discoveryListener = null
        try { multicastLock?.takeIf { it.isHeld }?.release() } catch (_: Exception) {}
        multicastLock = null
    }

    private fun emit() {
        onPeersChanged(peers.values.map { it.toMap() })
    }

    companion object {
        fun getLocalNetworkInfo(): Map<String, Any?> {
            val ipv4 = mutableListOf<String>()
            val ipv6 = mutableListOf<String>()
            var tailscaleIp: String? = null
            try {
                val ifaces = NetworkInterface.getNetworkInterfaces()
                while (ifaces.hasMoreElements()) {
                    val iface = ifaces.nextElement()
                    if (!iface.isUp || iface.isLoopback) continue
                    val addrs = iface.inetAddresses
                    while (addrs.hasMoreElements()) {
                        val a = addrs.nextElement()
                        if (a.isLoopbackAddress) continue
                        val host = a.hostAddress?.substringBefore('%') ?: continue
                        if (a is Inet4Address) {
                            val b = a.address
                            val first = b[0].toInt() and 0xFF
                            val second = b[1].toInt() and 0xFF
                            if (first == 100 && second in 64..127) {
                                tailscaleIp = host
                            } else {
                                ipv4.add(host)
                            }
                        } else if (a is Inet6Address && !a.isLinkLocalAddress) {
                            ipv6.add(host)
                        }
                    }
                }
            } catch (_: Exception) {}
            return mapOf(
                "ipv4" to ipv4,
                "ipv6" to ipv6,
                "tailscaleIp" to tailscaleIp
            )
        }
    }
}
