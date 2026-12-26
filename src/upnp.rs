use igd_next::{PortMappingProtocol, SearchOptions};
use rand::{rngs::OsRng, RngCore};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum UpnpStatus {
    Idle,
    Mapping,
    Mapped {
        external_ip: IpAddr,
        external_port: u16,
    },
    Failed {
        reason: String,
        local_ip: String,
    },
}

#[derive(Debug, Clone)]
pub struct ReachabilityReport {
    pub in_progress: bool,
    pub reachable_summary: String,
    pub public_ipv4_endpoint: Option<String>,
    pub public_ipv6_endpoint: Option<String>,
    pub cgnat_warning: bool,
    pub is_ok: bool,
}

struct ActiveMapping {
    gateway: igd_next::Gateway,
    external_port: u16,
    renew_stop: Arc<AtomicBool>,
}

/// Manages automatic UPnP/IGD UDP port forwarding (IPv4) and dual-stack IPv4/IPv6
/// STUN public reachability diagnostics, cleanly unmapping on Stop and Drop.
pub struct UpnpManager {
    status: Arc<Mutex<UpnpStatus>>,
    active: Arc<Mutex<Option<ActiveMapping>>>,
    reachability: Arc<Mutex<Option<ReachabilityReport>>>,
}

impl Default for UpnpManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UpnpManager {
    pub fn new() -> Self {
        Self {
            status: Arc::new(Mutex::new(UpnpStatus::Idle)),
            active: Arc::new(Mutex::new(None)),
            reachability: Arc::new(Mutex::new(None)),
        }
    }

    pub fn status(&self) -> UpnpStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or(UpnpStatus::Idle)
    }

    pub fn reachability_report(&self) -> Option<ReachabilityReport> {
        self.reachability.lock().ok().and_then(|r| r.clone())
    }

    pub fn local_lan_ip_string() -> String {
        local_ip_address::local_ip()
            .map(|ip| ip.to_string())
            .unwrap_or_else(|_| "192.168.1.x".to_string())
    }

    /// Detect a globally routable IPv6 unicast address (`2000::/3`) on this machine, if present.
    /// Excludes Tailscale's `fd7a:115c:a1e0::/48` ULA range (handled in the Tailscale panel).
    pub fn local_global_ipv6() -> Option<Ipv6Addr> {
        let ifaces = local_ip_address::list_afinet_netifas().ok()?;
        let mut fallback_ula = None;
        for (_, ip) in ifaces {
            if let IpAddr::V6(v6) = ip {
                if crate::tailscale::is_tailscale_v6(v6) {
                    continue;
                }
                if is_global_unicast_v6(v6) {
                    return Some(v6);
                }
                if is_ula_v6(v6) && fallback_ula.is_none() {
                    fallback_ula = Some(v6);
                }
            }
        }
        fallback_ula
    }

    /// Spawn a background UPnP discovery + port mapping request (never blocks UI),
    /// with automatic background lease renewal every 45 minutes.
    pub fn map_udp_port_async(&self, port: u16) {
        self.unmap_async();

        if let Ok(mut s) = self.status.lock() {
            *s = UpnpStatus::Mapping;
        }

        let status = Arc::clone(&self.status);
        let active = Arc::clone(&self.active);

        thread::spawn(move || {
            let local_ip = match local_ip_address::local_ip() {
                Ok(IpAddr::V4(v4)) => v4,
                _ => {
                    if let Ok(mut s) = status.lock() {
                        *s = UpnpStatus::Failed {
                            reason: "Could not determine local IPv4 LAN address.".to_string(),
                            local_ip: Self::local_lan_ip_string(),
                        };
                    }
                    return;
                }
            };

            let opts = SearchOptions {
                timeout: Some(Duration::from_secs(3)),
                ..Default::default()
            };

            let gateway = match igd_next::search_gateway(opts) {
                Ok(gw) => gw,
                Err(e) => {
                    if let Ok(mut s) = status.lock() {
                        *s = UpnpStatus::Failed {
                            reason: format!(
                                "UPnP router not found or disabled ({e}). Use manual UDP port forwarding or direct IPv6."
                            ),
                            local_ip: local_ip.to_string(),
                        };
                    }
                    return;
                }
            };

            let local_addr = SocketAddr::V4(SocketAddrV4::new(local_ip, port));
            if let Err(e) = gateway.add_port(
                PortMappingProtocol::UDP,
                port,
                local_addr,
                3600,
                "VoiceLink Encrypted Audio",
            ) {
                if let Ok(mut s) = status.lock() {
                    *s = UpnpStatus::Failed {
                        reason: format!("Router rejected UPnP UDP:{port} mapping ({e})."),
                        local_ip: local_ip.to_string(),
                    };
                }
                return;
            }

            let ext_ip = match gateway.get_external_ip() {
                Ok(ip) => ip,
                Err(_) => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            };

            let renew_stop = Arc::new(AtomicBool::new(false));
            let renew_stop_bg = Arc::clone(&renew_stop);
            let renew_gw = gateway.clone();

            if let Ok(mut a) = active.lock() {
                if let Some(prev) = a.take() {
                    prev.renew_stop.store(true, Ordering::Relaxed);
                }
                *a = Some(ActiveMapping {
                    gateway,
                    external_port: port,
                    renew_stop,
                });
            }

            if let Ok(mut s) = status.lock() {
                *s = UpnpStatus::Mapped {
                    external_ip: ext_ip,
                    external_port: port,
                };
            }

            // Periodically renew the 3600s lease every 45 minutes so long sessions never drop
            let mut last_renew = Instant::now();
            while !renew_stop_bg.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_secs(1));
                if renew_stop_bg.load(Ordering::Relaxed) {
                    break;
                }
                if last_renew.elapsed() >= Duration::from_secs(2700) {
                    let _ = renew_gw.add_port(
                        PortMappingProtocol::UDP,
                        port,
                        local_addr,
                        3600,
                        "VoiceLink Encrypted Audio",
                    );
                    last_renew = Instant::now();
                }
            }
        });
    }

    /// Remove any active UPnP mapping on a background thread so the UI never freezes.
    pub fn unmap_async(&self) {
        let taken = self.active.lock().ok().and_then(|mut a| a.take());
        if let Ok(mut s) = self.status.lock() {
            *s = UpnpStatus::Idle;
        }
        if let Some(mapping) = taken {
            mapping.renew_stop.store(true, Ordering::Relaxed);
            thread::spawn(move || {
                let _ = mapping
                    .gateway
                    .remove_port(PortMappingProtocol::UDP, mapping.external_port);
            });
        }
    }

    /// Cleanly remove any active UPnP mapping synchronously (used on Drop).
    pub fn unmap_sync(&self) {
        let taken = self.active.lock().ok().and_then(|mut a| a.take());
        if let Some(mapping) = taken {
            mapping.renew_stop.store(true, Ordering::Relaxed);
            let _ = mapping
                .gateway
                .remove_port(PortMappingProtocol::UDP, mapping.external_port);
        }
        if let Ok(mut s) = self.status.lock() {
            *s = UpnpStatus::Idle;
        }
    }

    /// Perform an asynchronous dual-stack (IPv4 + IPv6) UDP NAT & public reachability check
    /// using RFC 5389 STUN, cross-checking UPnP external IP to detect CGNAT / Double-NAT.
    pub fn test_reachability_async(&self, port: u16) {
        let report_arc = Arc::clone(&self.reachability);
        let status_arc = Arc::clone(&self.status);
        let local_ip = Self::local_lan_ip_string();

        if let Ok(mut r) = report_arc.lock() {
            *r = Some(ReachabilityReport {
                in_progress: true,
                reachable_summary: "Probing IPv4 and IPv6 public endpoints via STUN...".to_string(),
                public_ipv4_endpoint: None,
                public_ipv6_endpoint: None,
                cgnat_warning: false,
                is_ok: false,
            });
        }

        thread::spawn(move || {
            let upnp_ext_ip = status_arc.lock().ok().and_then(|s| match &*s {
                UpnpStatus::Mapped { external_ip, .. } => Some(*external_ip),
                _ => None,
            });

            let stun_v4 = stun_discover_public_endpoint(port, false);
            let stun_v6 = stun_discover_public_endpoint(port, true);

            let public_v6 = stun_v6.as_ref().ok().and_then(|(ip, _, _)| match ip {
                IpAddr::V6(v6) if is_global_unicast_v6(*v6) => Some(format!("[{v6}]:{port}")),
                _ => None,
            });

            let mut lines: Vec<String> = Vec::new();
            let mut cgnat_warning = false;
            let mut is_ok = false;
            let mut public_v4: Option<String> = None;

            if let Some(ref v6_ep) = public_v6 {
                is_ok = true;
                lines.push(format!(
                    "IPv6 Direct WAN ready: {v6_ep} (no NAT or port forwarding required; ensure router & OS firewall allow inbound UDP:{port})."
                ));
            } else {
                lines.push("IPv6 WAN: Not detected on this network.".to_string());
            }

            match stun_v4 {
                Ok((pub_ip, mapped_port, bound_exact_port)) => {
                    let is_cgnat = is_private_or_cgnat(pub_ip)
                        || upnp_ext_ip
                            .map(|uip| {
                                !uip.is_unspecified() && (is_private_or_cgnat(uip) || uip != pub_ip)
                            })
                            .unwrap_or(false);

                    let ep = format!("{pub_ip}:{port}");
                    public_v4 = Some(ep.clone());

                    if is_cgnat {
                        cgnat_warning = public_v6.is_none();
                        if public_v6.is_some() {
                            lines.push(format!(
                                "IPv4 CGNAT detected ({pub_ip}) — use the IPv6 endpoint above to bypass CGNAT directly!"
                            ));
                        } else {
                            lines.push(format!(
                                "IPv4 CGNAT / Double NAT detected ({pub_ip}). Direct IPv4 forwarding may fail without IPv6, Tailscale, or ZeroTier."
                            ));
                        }
                    } else if upnp_ext_ip.is_some() {
                        is_ok = true;
                        lines.push(format!("IPv4 WAN verified: {ep} (UPnP UDP:{port} active)."));
                    } else if bound_exact_port && mapped_port == port {
                        is_ok = true;
                        lines.push(format!(
                            "IPv4 Public IP: {ep} (port preserved by NAT). Forward UDP:{port} -> {local_ip}:{port}."
                        ));
                    } else {
                        is_ok = true;
                        lines.push(format!(
                            "IPv4 Public IP: {ep} (ephemeral NAT port {mapped_port}). Forward UDP:{port} -> {local_ip}:{port}."
                        ));
                    }
                }
                Err(e) => {
                    lines.push(format!("IPv4 STUN failed ({e})."));
                }
            }

            let report = ReachabilityReport {
                in_progress: false,
                reachable_summary: lines.join("\n"),
                public_ipv4_endpoint: public_v4,
                public_ipv6_endpoint: public_v6,
                cgnat_warning,
                is_ok,
            };

            if let Ok(mut r) = report_arc.lock() {
                *r = Some(report);
            }
        });
    }
}

impl Drop for UpnpManager {
    fn drop(&mut self) {
        self.unmap_sync();
    }
}

/// Returns true for globally routable IPv6 unicast addresses (`2000::/3`).
pub fn is_global_unicast_v6(ip: Ipv6Addr) -> bool {
    let seg0 = ip.segments()[0];
    !ip.is_loopback() && !ip.is_unspecified() && !ip.is_multicast() && (seg0 & 0xE000) == 0x2000
}

/// Returns true for Unique Local IPv6 addresses (`fc00::/7`, useful on IPv6 LANs).
pub fn is_ula_v6(ip: Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xFE00) == 0xFC00
}

/// Detect RFC 1918 private addresses and RFC 6598 Carrier-Grade NAT (100.64.0.0/10).
fn is_private_or_cgnat(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || (o[0] == 100 && (o[1] & 0xC0) == 64)
        }
        IpAddr::V6(v6) => !is_global_unicast_v6(v6),
    }
}

/// Minimal RFC 5389 STUN Binding Request over IPv4 or IPv6 UDP (zero extra dependencies).
fn stun_discover_public_endpoint(
    preferred_port: u16,
    use_ipv6: bool,
) -> Result<(IpAddr, u16, bool), String> {
    let bind_pref = if use_ipv6 {
        format!("[::]:{preferred_port}")
    } else {
        format!("0.0.0.0:{preferred_port}")
    };
    let bind_any = if use_ipv6 { "[::]:0" } else { "0.0.0.0:0" };

    let (socket, exact) = match UdpSocket::bind(&bind_pref) {
        Ok(s) => (s, true),
        Err(_) => {
            let s = UdpSocket::bind(bind_any)
                .map_err(|e| format!("Failed to bind local UDP socket: {e}"))?;
            (s, false)
        }
    };
    socket
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|e| e.to_string())?;

    let servers = [
        "stun.l.google.com:19302",
        "stun1.l.google.com:19302",
        "stun.cloudflare.com:3478",
    ];

    let mut last_err = "No STUN server responded".to_string();

    for server in servers {
        let Ok(mut addrs) = server.to_socket_addrs() else {
            continue;
        };
        let Some(target) = addrs.find(|a| a.is_ipv6() == use_ipv6) else {
            continue;
        };

        // Build 20-byte RFC 5389 Binding Request
        let mut req = [0u8; 20];
        req[0] = 0x00;
        req[1] = 0x01; // Binding Request
        req[2] = 0x00;
        req[3] = 0x00; // Message Length = 0
        req[4..8].copy_from_slice(&0x2112_A442u32.to_be_bytes());
        OsRng.fill_bytes(&mut req[8..20]);

        if let Err(e) = socket.send_to(&req, target) {
            last_err = e.to_string();
            continue;
        }

        let mut resp = [0u8; 256];
        match socket.recv_from(&mut resp) {
            Ok((len, _)) if len >= 20 => {
                if resp[0] == 0x01 && resp[1] == 0x01 && resp[8..20] == req[8..20] {
                    if let Some((ip, port)) = parse_stun_mapped_address(&resp[..len], &req[8..20]) {
                        return Ok((ip, port, exact));
                    }
                }
            }
            Ok(_) => {}
            Err(e) => {
                last_err = e.to_string();
            }
        }
    }

    Err(last_err)
}

/// Parse RFC 5389 `XOR-MAPPED-ADDRESS` (0x0020) and `MAPPED-ADDRESS` (0x0001)
/// for both IPv4 (family 0x01) and IPv6 (family 0x02).
fn parse_stun_mapped_address(pkt: &[u8], tx_id: &[u8]) -> Option<(IpAddr, u16)> {
    const MAGIC_COOKIE: u32 = 0x2112_A442;
    let magic_bytes = MAGIC_COOKIE.to_be_bytes();
    let msg_len = u16::from_be_bytes([pkt[2], pkt[3]]) as usize;
    let end = (20 + msg_len).min(pkt.len());
    let mut pos = 20;

    while pos + 4 <= end {
        let attr_type = u16::from_be_bytes([pkt[pos], pkt[pos + 1]]);
        let attr_len = u16::from_be_bytes([pkt[pos + 2], pkt[pos + 3]]) as usize;
        pos += 4;
        if pos + attr_len > end {
            break;
        }

        if attr_type == 0x0020 && attr_len >= 8 {
            let family = pkt[pos + 1];
            let xport = u16::from_be_bytes([pkt[pos + 2], pkt[pos + 3]]);
            let port = xport ^ ((MAGIC_COOKIE >> 16) as u16);

            if family == 0x01 {
                let xip =
                    u32::from_be_bytes([pkt[pos + 4], pkt[pos + 5], pkt[pos + 6], pkt[pos + 7]]);
                let ip = Ipv4Addr::from(xip ^ MAGIC_COOKIE);
                return Some((IpAddr::V4(ip), port));
            } else if family == 0x02 && attr_len >= 20 && tx_id.len() == 12 {
                let mut mask = [0u8; 16];
                mask[0..4].copy_from_slice(&magic_bytes);
                mask[4..16].copy_from_slice(tx_id);

                let mut octets = [0u8; 16];
                for i in 0..16 {
                    octets[i] = pkt[pos + 4 + i] ^ mask[i];
                }
                return Some((IpAddr::V6(Ipv6Addr::from(octets)), port));
            }
        } else if attr_type == 0x0001 && attr_len >= 8 {
            let family = pkt[pos + 1];
            let port = u16::from_be_bytes([pkt[pos + 2], pkt[pos + 3]]);

            if family == 0x01 {
                let ip = Ipv4Addr::new(pkt[pos + 4], pkt[pos + 5], pkt[pos + 6], pkt[pos + 7]);
                return Some((IpAddr::V4(ip), port));
            } else if family == 0x02 && attr_len >= 20 {
                let mut octets = [0u8; 16];
                octets.copy_from_slice(&pkt[pos + 4..pos + 20]);
                return Some((IpAddr::V6(Ipv6Addr::from(octets)), port));
            }
        }

        let padded = (attr_len + 3) & !3;
        pos += padded;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rfc5389_ipv6_xor_mapped_address() {
        let tx_id: [u8; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let expected_ip: Ipv6Addr = "2001:db8:85a3::8a2e:370:7334".parse().unwrap();
        let expected_port: u16 = 48000;

        let magic = 0x2112_A442u32.to_be_bytes();
        let mut mask = [0u8; 16];
        mask[0..4].copy_from_slice(&magic);
        mask[4..16].copy_from_slice(&tx_id);

        let mut pkt = vec![0u8; 44];
        pkt[0] = 0x01;
        pkt[1] = 0x01;
        pkt[2..4].copy_from_slice(&24u16.to_be_bytes()); // attr header (4) + value (20)
        pkt[4..8].copy_from_slice(&magic);
        pkt[8..20].copy_from_slice(&tx_id);

        // XOR-MAPPED-ADDRESS attribute
        pkt[20..22].copy_from_slice(&0x0020u16.to_be_bytes());
        pkt[22..24].copy_from_slice(&20u16.to_be_bytes());
        pkt[24] = 0x00;
        pkt[25] = 0x02; // IPv6 family
        let xport = expected_port ^ 0x2112u16;
        pkt[26..28].copy_from_slice(&xport.to_be_bytes());

        let ip_bytes = expected_ip.octets();
        for i in 0..16 {
            pkt[28 + i] = ip_bytes[i] ^ mask[i];
        }

        let parsed = parse_stun_mapped_address(&pkt, &tx_id).unwrap();
        assert_eq!(parsed, (IpAddr::V6(expected_ip), expected_port));
    }
}
