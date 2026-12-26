use crate::upnp::{is_global_unicast_v6, is_ula_v6};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const SERVICE_TYPE: &str = "_voicelink._udp.local.";

#[derive(Debug, Clone)]
pub struct DiscoveredPeer {
    pub display_name: String,
    pub fullname: String,
    pub ipv4: Option<Ipv4Addr>,
    pub ipv6: Option<Ipv6Addr>,
    pub port: u16,
    pub last_seen: Instant,
}

/// Pure-Rust dual-stack (IPv4 + IPv6) mDNS LAN Auto-Discovery manager.
/// - In Client mode: advertises `_voicelink._udp.local.` with both IPv4 & IPv6 addresses.
/// - In Host mode: browses for active VoiceLink receivers for one-click connection.
pub struct LanDiscovery {
    daemon: Option<ServiceDaemon>,
    peers: Arc<Mutex<Vec<DiscoveredPeer>>>,
    stop_browse: Arc<AtomicBool>,
    advertised_fullname: Option<String>,
    status_note: String,
}

impl Default for LanDiscovery {
    fn default() -> Self {
        Self::new()
    }
}

impl LanDiscovery {
    pub fn new() -> Self {
        match ServiceDaemon::new() {
            Ok(daemon) => Self {
                daemon: Some(daemon),
                peers: Arc::new(Mutex::new(Vec::new())),
                stop_browse: Arc::new(AtomicBool::new(false)),
                advertised_fullname: None,
                status_note: "LAN mDNS ready (IPv4 + IPv6)".to_string(),
            },
            Err(e) => Self {
                daemon: None,
                peers: Arc::new(Mutex::new(Vec::new())),
                stop_browse: Arc::new(AtomicBool::new(false)),
                advertised_fullname: None,
                status_note: format!("mDNS unavailable ({e})"),
            },
        }
    }

    pub fn status_note(&self) -> &str {
        &self.status_note
    }

    /// Start browsing for VoiceLink Receivers on the LAN (Host mode).
    pub fn start_browsing(&mut self) {
        if self.daemon.is_none() {
            return;
        }
        self.stop_browsing();
        // Allocate a fresh stop token so any previously exiting browse thread
        // permanently sees `true` on its own token and cannot leak.
        let stop = Arc::new(AtomicBool::new(false));
        self.stop_browse = Arc::clone(&stop);

        let Some(ref daemon) = self.daemon else {
            return;
        };

        let Ok(receiver) = daemon.browse(SERVICE_TYPE) else {
            self.status_note = "mDNS browse failed".to_string();
            return;
        };

        let peers = Arc::clone(&self.peers);

        thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match receiver.recv_timeout(Duration::from_millis(250)) {
                    Ok(ServiceEvent::ServiceResolved(info)) => {
                        let mut ipv4: Option<Ipv4Addr> = None;
                        let mut ipv6: Option<Ipv6Addr> = None;

                        for addr in info.get_addresses() {
                            match *addr {
                                IpAddr::V4(v4) if !v4.is_loopback() => {
                                    if ipv4.is_none() {
                                        ipv4 = Some(v4);
                                    }
                                }
                                IpAddr::V6(v6) if !v6.is_loopback() => {
                                    // Prefer global unicast > ULA > link-local
                                    let is_better = match ipv6 {
                                        None => true,
                                        Some(cur) => {
                                            (is_global_unicast_v6(v6) && !is_global_unicast_v6(cur))
                                                || (is_ula_v6(v6)
                                                    && !is_global_unicast_v6(cur)
                                                    && !is_ula_v6(cur))
                                        }
                                    };
                                    if is_better {
                                        ipv6 = Some(v6);
                                    }
                                }
                                _ => {}
                            }
                        }

                        if ipv4.is_some() || ipv6.is_some() {
                            let port = info.get_port();
                            let fullname = info.get_fullname().to_string();
                            let display_name = info
                                .get_property_val_str("name")
                                .map(|s| s.to_string())
                                .unwrap_or_else(|| {
                                    fullname
                                        .split('.')
                                        .next()
                                        .unwrap_or("VoiceLink Receiver")
                                        .to_string()
                                });

                            if let Ok(mut list) = peers.lock() {
                                if let Some(existing) =
                                    list.iter_mut().find(|p| p.fullname == fullname)
                                {
                                    if ipv4.is_some() {
                                        existing.ipv4 = ipv4;
                                    }
                                    if ipv6.is_some() {
                                        existing.ipv6 = ipv6;
                                    }
                                    existing.port = port;
                                    existing.display_name = display_name;
                                    existing.last_seen = Instant::now();
                                } else {
                                    list.push(DiscoveredPeer {
                                        display_name,
                                        fullname,
                                        ipv4,
                                        ipv6,
                                        port,
                                        last_seen: Instant::now(),
                                    });
                                }
                            }
                        }
                    }
                    Ok(ServiceEvent::ServiceRemoved(_, fullname)) => {
                        if let Ok(mut list) = peers.lock() {
                            list.retain(|p| p.fullname != fullname);
                        }
                    }
                    Ok(_) => {}
                    Err(_) => {}
                }
            }
        });
    }

    pub fn stop_browsing(&mut self) {
        self.stop_browse.store(true, Ordering::Relaxed);
        if let Some(ref daemon) = self.daemon {
            let _ = daemon.stop_browse(SERVICE_TYPE);
        }
    }

    /// Advertise this PC as a dual-stack (IPv4 + IPv6) VoiceLink Client/Receiver on the LAN.
    pub fn start_advertising(&mut self, port: u16) {
        self.stop_advertising();
        let Some(ref daemon) = self.daemon else {
            return;
        };

        let host_label = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "VoiceLink-PC".to_string());
        let clean_host: String = host_label
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(24)
            .collect();
        let instance_name = if clean_host.is_empty() {
            "VoiceLink-Receiver".to_string()
        } else {
            format!("VoiceLink-{clean_host}")
        };
        let host_fqdn = format!("{instance_name}.local.");

        let mut ips: Vec<IpAddr> = Vec::new();
        if let Ok(v4) = local_ip_address::local_ip() {
            ips.push(v4);
        }
        if let Some(v6) = crate::upnp::UpnpManager::local_global_ipv6() {
            ips.push(IpAddr::V6(v6));
        }
        if ips.is_empty() {
            return;
        }

        let mut props = HashMap::new();
        props.insert("name".to_string(), format!("{clean_host} (Receiver)"));
        props.insert("proto".to_string(), "VLK1".to_string());

        let summary = ips
            .iter()
            .map(|ip| match ip {
                IpAddr::V6(v6) => format!("[{v6}]:{port}"),
                IpAddr::V4(v4) => format!("{v4}:{port}"),
            })
            .collect::<Vec<_>>()
            .join("  •  ");

        if let Ok(info) = ServiceInfo::new(
            SERVICE_TYPE,
            &instance_name,
            &host_fqdn,
            ips.as_slice(),
            port,
            props,
        ) {
            let fullname = info.get_fullname().to_string();
            if daemon.register(info).is_ok() {
                self.advertised_fullname = Some(fullname);
                self.status_note = format!("Broadcasting on LAN: {summary}");
            }
        }
    }

    pub fn stop_advertising(&mut self) {
        if let (Some(ref daemon), Some(fullname)) = (&self.daemon, self.advertised_fullname.take())
        {
            let _ = daemon.unregister(&fullname);
        }
        if self.daemon.is_some() {
            self.status_note = "LAN mDNS ready (IPv4 + IPv6)".to_string();
        }
    }

    pub fn discovered_peers(&self) -> Vec<DiscoveredPeer> {
        self.peers
            .lock()
            .map(|list| list.clone())
            .unwrap_or_default()
    }

    pub fn clear_peers(&self) {
        if let Ok(mut list) = self.peers.lock() {
            list.clear();
        }
    }
}

impl Drop for LanDiscovery {
    fn drop(&mut self) {
        self.stop_advertising();
        self.stop_browsing();
        if let Some(ref daemon) = self.daemon {
            let _ = daemon.shutdown();
        }
    }
}
