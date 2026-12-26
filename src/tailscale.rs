use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Returns `true` if `ip` belongs to Tailscale's CGNAT IPv4 range (`100.64.0.0/10`)
/// or Tailscale's dedicated IPv6 ULA prefix (`fd7a:115c:a1e0::/48`).
pub fn is_tailscale_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_tailscale_v4(v4),
        IpAddr::V6(v6) => is_tailscale_v6(v6),
    }
}

pub fn is_tailscale_v4(v4: Ipv4Addr) -> bool {
    let o = v4.octets();
    o[0] == 100 && (o[1] & 0xC0) == 64
}

pub fn is_tailscale_v6(v6: Ipv6Addr) -> bool {
    let s = v6.segments();
    s[0] == 0xfd7a && s[1] == 0x115c && s[2] == 0xa1e0
}

pub fn is_tailscale_target(host: &str) -> bool {
    let trimmed = host.trim().trim_matches(|c| c == '[' || c == ']');
    let without_port = trimmed
        .rsplit_once(':')
        .and_then(|(h, p)| {
            if p.parse::<u16>().is_ok() {
                Some(h)
            } else {
                None
            }
        })
        .unwrap_or(trimmed)
        .trim_matches(|c| c == '[' || c == ']');

    if let Ok(ip) = without_port.parse::<IpAddr>() {
        return is_tailscale_ip(ip);
    }
    without_port.to_ascii_lowercase().ends_with(".ts.net")
}

#[derive(Debug, Clone)]
pub struct TailscalePeer {
    pub hostname: String,
    pub dns_name: Option<String>,
    pub os: String,
    pub ipv4: Option<Ipv4Addr>,
    pub ipv6: Option<Ipv6Addr>,
    pub online: bool,
    pub direct: bool,
}

#[derive(Debug, Clone, Default)]
pub struct TailscaleSnapshot {
    pub detected: bool,
    pub running: bool,
    pub loading: bool,
    pub self_hostname: Option<String>,
    pub self_dns_name: Option<String>,
    pub self_ipv4: Option<Ipv4Addr>,
    pub self_ipv6: Option<Ipv6Addr>,
    pub peers: Vec<TailscalePeer>,
    pub status_message: String,
}

/// Manages non-blocking Tailscale interface detection and `tailscale status --json` peer discovery.
pub struct TailscaleManager {
    snapshot: Arc<Mutex<TailscaleSnapshot>>,
}

impl Default for TailscaleManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TailscaleManager {
    pub fn new() -> Self {
        let mut initial = detect_from_interfaces();
        initial.loading = true;
        let mgr = Self {
            snapshot: Arc::new(Mutex::new(initial)),
        };
        mgr.refresh_async();
        mgr
    }

    pub fn snapshot(&self) -> TailscaleSnapshot {
        self.snapshot.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Refresh Tailscale status and online Tailnet peers on a background thread (never blocks UI).
    pub fn refresh_async(&self) {
        if let Ok(mut s) = self.snapshot.lock() {
            s.loading = true;
        }
        let snap_arc = Arc::clone(&self.snapshot);
        thread::spawn(move || {
            let next = query_tailscale_status();
            if let Ok(mut s) = snap_arc.lock() {
                *s = next;
            }
        });
    }
}

/// Fast, zero-subprocess detection of Tailscale adapter IPs from local network interfaces.
fn detect_from_interfaces() -> TailscaleSnapshot {
    let mut snap = TailscaleSnapshot::default();
    if let Ok(ifaces) = local_ip_address::list_afinet_netifas() {
        for (name, ip) in ifaces {
            let lower = name.to_ascii_lowercase();
            let iface_matches = lower.contains("tailscale");
            match ip {
                IpAddr::V4(v4)
                    if is_tailscale_v4(v4) && (iface_matches || snap.self_ipv4.is_none()) =>
                {
                    snap.self_ipv4 = Some(v4);
                    snap.detected = true;
                    snap.running = true;
                }
                IpAddr::V6(v6) if is_tailscale_v6(v6) => {
                    snap.self_ipv6 = Some(v6);
                    snap.detected = true;
                    snap.running = true;
                }
                _ => {}
            }
        }
    }
    if snap.detected {
        snap.status_message = "Tailscale interface active".to_string();
    } else {
        snap.status_message = "Tailscale not detected".to_string();
    }
    snap
}

fn find_tailscale_candidates() -> Vec<&'static str> {
    #[cfg(windows)]
    {
        vec![
            "tailscale",
            "C:\\Program Files\\Tailscale\\tailscale.exe",
            "C:\\Program Files (x86)\\Tailscale\\tailscale.exe",
        ]
    }
    #[cfg(target_os = "macos")]
    {
        vec![
            "tailscale",
            "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
            "/usr/local/bin/tailscale",
            "/opt/homebrew/bin/tailscale",
        ]
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        vec![
            "tailscale",
            "/usr/bin/tailscale",
            "/usr/local/bin/tailscale",
        ]
    }
}

fn query_tailscale_status() -> TailscaleSnapshot {
    let iface_snap = detect_from_interfaces();

    for bin in find_tailscale_candidates() {
        let mut cmd = Command::new(bin);
        cmd.args(["status", "--json"]);
        #[cfg(windows)]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        if let Ok(output) = cmd.output() {
            if output.status.success() {
                if let Ok(text) = String::from_utf8(output.stdout) {
                    if let Some(mut parsed) = parse_tailscale_status_json(&text) {
                        // Fill any missing IP from interface scan just in case
                        if parsed.self_ipv4.is_none() {
                            parsed.self_ipv4 = iface_snap.self_ipv4;
                        }
                        if parsed.self_ipv6.is_none() {
                            parsed.self_ipv6 = iface_snap.self_ipv6;
                        }
                        return parsed;
                    }
                }
            } else {
                // CLI exists, may be stopped or logged out
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                let mut snap = iface_snap;
                snap.detected = true;
                snap.loading = false;
                if !snap.running {
                    snap.status_message = if stderr.is_empty() {
                        "Tailscale installed (sign in or start Tailscale)".to_string()
                    } else {
                        stderr
                    };
                }
                return snap;
            }
        }
    }

    let mut snap = iface_snap;
    snap.loading = false;
    snap
}

/// Parse `tailscale status --json` using a compact zero-dependency JSON parser.
pub fn parse_tailscale_status_json(input: &str) -> Option<TailscaleSnapshot> {
    let root = JsonParser::new(input).parse_value()?;
    let obj = root.as_object()?;

    let backend_state = obj
        .get("BackendState")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown");
    let running = backend_state.eq_ignore_ascii_case("Running");

    let mut snap = TailscaleSnapshot {
        detected: true,
        running,
        loading: false,
        status_message: if running {
            "Connected to Tailnet".to_string()
        } else {
            format!("Tailscale state: {backend_state}")
        },
        ..Default::default()
    };

    if let Some(self_obj) = obj.get("Self").and_then(|v| v.as_object()) {
        snap.self_hostname = self_obj
            .get("HostName")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        snap.self_dns_name = self_obj
            .get("DNSName")
            .and_then(|v| v.as_str())
            .map(|s| s.trim_end_matches('.').to_string())
            .filter(|s| !s.is_empty());

        if let Some(ips) = self_obj.get("TailscaleIPs").and_then(|v| v.as_array()) {
            for item in ips {
                if let Some(ip_str) = item.as_str() {
                    match ip_str.parse::<IpAddr>() {
                        Ok(IpAddr::V4(v4)) => snap.self_ipv4 = Some(v4),
                        Ok(IpAddr::V6(v6)) => snap.self_ipv6 = Some(v6),
                        Err(_) => {}
                    }
                }
            }
        }
    }

    if let Some(peer_map) = obj.get("Peer").and_then(|v| v.as_object()) {
        for peer_val in peer_map.values() {
            let Some(pobj) = peer_val.as_object() else {
                continue;
            };
            let hostname = pobj
                .get("HostName")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown")
                .to_string();
            let dns_name = pobj
                .get("DNSName")
                .and_then(|v| v.as_str())
                .map(|s| s.trim_end_matches('.').to_string())
                .filter(|s| !s.is_empty());
            let os = pobj
                .get("OS")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let online = pobj
                .get("Online")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let direct = pobj
                .get("CurAddr")
                .and_then(|v| v.as_str())
                .map(|s| !s.is_empty())
                .unwrap_or(false);

            let mut ipv4 = None;
            let mut ipv6 = None;
            if let Some(ips) = pobj.get("TailscaleIPs").and_then(|v| v.as_array()) {
                for item in ips {
                    if let Some(ip_str) = item.as_str() {
                        match ip_str.parse::<IpAddr>() {
                            Ok(IpAddr::V4(v4)) => ipv4 = Some(v4),
                            Ok(IpAddr::V6(v6)) => ipv6 = Some(v6),
                            Err(_) => {}
                        }
                    }
                }
            }

            if ipv4.is_some() || ipv6.is_some() {
                snap.peers.push(TailscalePeer {
                    hostname,
                    dns_name,
                    os,
                    ipv4,
                    ipv6,
                    online,
                    direct,
                });
            }
        }
    }

    // Sort online peers first, then alphabetically by hostname
    snap.peers.sort_by(|a, b| {
        b.online.cmp(&a.online).then_with(|| {
            a.hostname
                .to_ascii_lowercase()
                .cmp(&b.hostname.to_ascii_lowercase())
        })
    });

    Some(snap)
}

// ============================================================================
// COMPACT ZERO-DEPENDENCY JSON PARSER (for `tailscale status --json`)
// ============================================================================

#[derive(Debug)]
enum JsonValue {
    Null,
    Bool(bool),
    Number,
    Str(String),
    Array(Vec<JsonValue>),
    Object(HashMap<String, JsonValue>),
}

impl JsonValue {
    fn as_object(&self) -> Option<&HashMap<String, JsonValue>> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Array(arr) => Some(arr),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            bytes: s.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Option<JsonValue> {
        self.skip_ws();
        match self.peek()? {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(JsonValue::Str),
            b't' => self.parse_literal(b"true").map(|()| JsonValue::Bool(true)),
            b'f' => self
                .parse_literal(b"false")
                .map(|()| JsonValue::Bool(false)),
            b'n' => self.parse_literal(b"null").map(|()| JsonValue::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => None,
        }
    }

    fn parse_literal(&mut self, lit: &[u8]) -> Option<()> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Some(())
        } else {
            None
        }
    }

    fn parse_number(&mut self) -> Option<JsonValue> {
        let start = self.pos;
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E' => self.pos += 1,
                _ => break,
            }
        }
        if self.pos > start {
            Some(JsonValue::Number)
        } else {
            None
        }
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        if self.pos + 4 > self.bytes.len() {
            return None;
        }
        let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).ok()?;
        let val = u16::from_str_radix(hex, 16).ok()?;
        self.pos += 4;
        Some(val)
    }

    fn parse_string(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.pos += 1;
        let mut out: Vec<u8> = Vec::new();
        let mut utf8_buf = [0u8; 4];
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let esc = *self.bytes.get(self.pos)?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push(b'"'),
                        b'\\' => out.push(b'\\'),
                        b'/' => out.push(b'/'),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0C),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            let ch = if (0xD800..=0xDBFF).contains(&code) {
                                // High surrogate: expect trailing \uXXXX low surrogate
                                if self.pos + 2 <= self.bytes.len()
                                    && self.bytes[self.pos] == b'\\'
                                    && self.bytes[self.pos + 1] == b'u'
                                {
                                    self.pos += 2;
                                    let low = self.parse_hex4()?;
                                    if (0xDC00..=0xDFFF).contains(&low) {
                                        let combined = 0x10000
                                            + (((code as u32 - 0xD800) << 10)
                                                | (low as u32 - 0xDC00));
                                        char::from_u32(combined)
                                    } else {
                                        Some('\u{FFFD}')
                                    }
                                } else {
                                    Some('\u{FFFD}')
                                }
                            } else {
                                char::from_u32(code as u32)
                            };
                            if let Some(c) = ch {
                                out.extend_from_slice(c.encode_utf8(&mut utf8_buf).as_bytes());
                            }
                        }
                        other => out.push(other),
                    }
                }
                other => out.push(other),
            }
        }
        None
    }

    fn parse_array(&mut self) -> Option<JsonValue> {
        self.pos += 1; // '['
        let mut arr = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(JsonValue::Array(arr));
        }
        loop {
            arr.push(self.parse_value()?);
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(JsonValue::Array(arr));
                }
                _ => return None,
            }
        }
    }

    fn parse_object(&mut self) -> Option<JsonValue> {
        self.pos += 1; // '{'
        let mut map = HashMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek()? != b':' {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value()?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(JsonValue::Object(map));
                }
                _ => return None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_tailscale_ips_and_magicdns() {
        assert!(is_tailscale_target("100.101.102.103"));
        assert!(is_tailscale_target("100.64.0.1:48000"));
        assert!(is_tailscale_target("fd7a:115c:a1e0::ab12:3456"));
        assert!(is_tailscale_target("[fd7a:115c:a1e0::1]:48000"));
        assert!(is_tailscale_target("gaming-pc.tail9a2b.ts.net"));
        assert!(!is_tailscale_target("192.168.1.50"));
        assert!(!is_tailscale_target("2001:db8::1"));
    }

    #[test]
    fn parses_tailscale_status_json_peers() {
        let sample = r#"{
            "BackendState": "Running",
            "Self": {
                "HostName": "my-pc",
                "DNSName": "my-pc.tail1234.ts.net.",
                "TailscaleIPs": ["100.80.1.10", "fd7a:115c:a1e0::10"]
            },
            "Peer": {
                "node1": {
                    "HostName": "studio-pc",
                    "DNSName": "studio-pc.tail1234.ts.net.",
                    "OS": "windows",
                    "TailscaleIPs": ["100.80.1.25", "fd7a:115c:a1e0::25"],
                    "Online": true,
                    "CurAddr": "203.0.113.4:41641"
                },
                "node2": {
                    "HostName": "old-laptop",
                    "DNSName": "old-laptop.tail1234.ts.net.",
                    "OS": "linux",
                    "TailscaleIPs": ["100.80.1.99"],
                    "Online": false,
                    "CurAddr": ""
                }
            }
        }"#;

        let snap = parse_tailscale_status_json(sample).unwrap();
        assert!(snap.running);
        assert_eq!(snap.self_ipv4, Some("100.80.1.10".parse().unwrap()));
        assert_eq!(snap.self_dns_name.as_deref(), Some("my-pc.tail1234.ts.net"));
        assert_eq!(snap.peers.len(), 2);
        assert_eq!(snap.peers[0].hostname, "studio-pc");
        assert!(snap.peers[0].online);
        assert!(snap.peers[0].direct);
        assert!(!snap.peers[1].online);
    }

    #[test]
    fn json_parser_preserves_utf8_and_surrogate_pairs() {
        let sample = r#"{
            "BackendState": "Running",
            "Self": {
                "HostName": "José\u2019s 東京-PC \uD83C\uDF99",
                "TailscaleIPs": ["100.80.1.10"]
            },
            "Peer": {}
        }"#;
        let snap = parse_tailscale_status_json(sample).unwrap();
        assert_eq!(
            snap.self_hostname.as_deref(),
            Some("José\u{2019}s 東京-PC \u{1F399}")
        );
    }
}
