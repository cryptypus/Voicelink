use crate::crypto::{Channel, ACCEPT, MAGIC, PROOF};
use rand::{rngs::OsRng, RngCore};
use socket2::{Domain, Protocol, Socket, Type};
use std::net::{Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

pub struct Request {
    pub name: String,
    pub target: Option<String>,
    pub port: u16,
    pub room: u64,
    pub password: Zeroizing<String>,
}
pub struct Link {
    pub socket: UdpSocket,
    pub peer: SocketAddr,
    pub channel: Channel,
    pub name: String,
    pub retry: Option<(Vec<u8>, Vec<u8>)>,
}
pub fn invite(host: &str, port: u16, room: u64) -> String {
    let host = if host.parse::<Ipv6Addr>().is_ok() {
        format!("[{host}]")
    } else {
        host.to_owned()
    };
    format!("voicelink://{host}:{port}/{room:016x}")
}
pub fn parse(input: &str, port: u16) -> Result<(String, u64), String> {
    let input = input.trim();
    let (address, room) = if let Some(rest) = input.strip_prefix("voicelink://") {
        let (addr, code) = rest.split_once('/').ok_or("Incomplete invite")?;
        (
            addr,
            u64::from_str_radix(code, 16).map_err(|_| "Invalid invite code")?,
        )
    } else {
        (input, 0)
    };
    if address.is_empty() || address.contains(['/', ' ']) {
        return Err("Enter a peer address or invite".into());
    }
    let address = if address.parse::<Ipv6Addr>().is_ok() {
        format!("[{address}]:{port}")
    } else if !address.contains(':') || address.ends_with(']') {
        format!("{address}:{port}")
    } else {
        address.to_owned()
    };
    Ok((address, room))
}
fn bind(port: u16) -> Result<UdpSocket, String> {
    let create = || -> std::io::Result<UdpSocket> {
        let s = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;
        s.set_only_v6(false)?;
        let _ = s.set_tos(0x10);
        #[cfg(unix)]
        let _ = s.set_tclass_v6(0x10);
        s.bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)).into())?;
        s.set_read_timeout(Some(Duration::from_millis(40)))?;
        Ok(s.into())
    };
    create().map_err(|e| format!("Cannot open UDP port {port}: {e}"))
}
fn packet(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.push(kind);
    out.extend_from_slice(data);
    out
}
fn display_name(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .filter(|c| !c.is_control())
        .take(32)
        .collect()
}
fn receive<'a>(
    socket: &UdpSocket,
    buf: &'a mut [u8],
) -> Result<Option<(SocketAddr, &'a [u8])>, String> {
    match socket.recv_from(buf) {
        Ok((n, addr)) if n >= 5 && buf.starts_with(MAGIC) => Ok(Some((addr, &buf[..n]))),
        Ok(_) => Ok(None),
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::WouldBlock
                    | std::io::ErrorKind::TimedOut
                    | std::io::ErrorKind::ConnectionReset
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(e.to_string()),
    }
}

pub fn connect(request: Request, stop: &AtomicBool) -> Result<Link, String> {
    let mut buf = [0; 1536];
    let mut salt = [0u8; 32];
    let mut random = OsRng;
    random
        .try_fill_bytes(&mut salt)
        .map_err(|e| e.to_string())?;
    if let Some(target) = &request.target {
        let socket = bind(0)?;
        let (address, room) = parse(target, request.port)?;
        let peers: Vec<_> = address
            .to_socket_addrs()
            .map_err(|e| format!("Address lookup failed: {e}"))?
            .map(|a| match a {
                SocketAddr::V4(v) => SocketAddr::from((v.ip().to_ipv6_mapped(), v.port())),
                other => other,
            })
            .take(8)
            .collect();
        if peers.is_empty() {
            return Err("No address found".into());
        }
        let mut hello = packet(1, &salt[..16]);
        hello.extend_from_slice(&room.to_le_bytes());
        let start = Instant::now();
        let mut next = start;
        let mut pending: Option<(SocketAddr, Channel, Vec<u8>)> = None;
        while !stop.load(Relaxed) && start.elapsed() < Duration::from_secs(12) {
            if Instant::now() >= next {
                if let Some((addr, _, ref proof)) = pending {
                    let _ = socket.send_to(proof, addr);
                } else {
                    for peer in &peers {
                        let _ = socket.send_to(&hello, peer);
                    }
                }
                next = Instant::now() + Duration::from_millis(300);
            }
            let Some((addr, bytes)) = receive(&socket, &mut buf)? else {
                continue;
            };
            if !peers.contains(&addr) {
                continue;
            }
            if bytes[4] == 0 && bytes[5..] == salt[..16] {
                return Err("Wrong passphrase or expired invite".into());
            }
            if bytes[4] == 2 && bytes.len() == 37 && bytes[5..21] == salt[..16] && pending.is_none()
            {
                salt.copy_from_slice(&bytes[5..]);
                let mut channel = Channel::new(&request.password, &salt, false)?;
                let proof = channel.seal(PROOF, request.name.as_bytes())?;
                pending = Some((addr, channel, proof));
                next = Instant::now();
            }
            if let Some((peer, mut channel, proof)) = pending.take() {
                if peer == addr && bytes[4] == ACCEPT {
                    if let Some((_, body)) = channel.open(bytes) {
                        return Ok(Link {
                            socket,
                            peer,
                            channel,
                            name: display_name(&body),
                            retry: None,
                        });
                    }
                }
                pending = Some((peer, channel, proof));
            }
        }
        return Err("Peer unreachable. Check the address and UDP port.".into());
    }
    let socket = bind(request.port)?;
    while !stop.load(Relaxed) {
        let Some((peer, hello)) = receive(&socket, &mut buf)? else {
            continue;
        };
        if hello[4] != 1 || hello.len() != 29 {
            continue;
        }
        let room = &hello[21..];
        salt[..16].copy_from_slice(&hello[5..21]);
        let reject = packet(0, &salt[..16]);
        if room != [0; 8] && room != request.room.to_le_bytes() {
            let _ = socket.send_to(&reject, peer);
            continue;
        }
        random
            .try_fill_bytes(&mut salt[16..])
            .map_err(|e| e.to_string())?;
        let challenge = packet(2, &salt);
        let _ = socket.send_to(&challenge, peer);
        let start = Instant::now();
        while !stop.load(Relaxed) && start.elapsed() < Duration::from_secs(6) {
            let Some((addr, bytes)) = receive(&socket, &mut buf)? else {
                continue;
            };
            if addr != peer {
                continue;
            }
            if bytes[4] == 1 {
                let _ = socket.send_to(&challenge, peer);
                continue;
            }
            if bytes[4] != PROOF {
                continue;
            }
            let mut channel = Channel::new(&request.password, &salt, true)?;
            let Some((_, body)) = channel.open(bytes) else {
                let _ = socket.send_to(&reject, peer);
                break;
            };
            let accept = channel.seal(ACCEPT, request.name.as_bytes())?;
            socket.send_to(&accept, peer).map_err(|e| e.to_string())?;
            return Ok(Link {
                socket,
                peer,
                channel,
                name: display_name(&body),
                retry: Some((bytes.to_vec(), accept)),
            });
        }
    }
    Err("Cancelled".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invite_round_trip() {
        for address in ["::1", "100.65.2.3", "call.example.org"] {
            let text = invite(address, 48001, 123);
            assert_eq!(
                parse(&text, 9999),
                parse(address, 48001).map(|(host, _)| (host, 123))
            );
        }
        assert!(parse("voicelink://test/malformed", 48001).is_err());
    }
}
