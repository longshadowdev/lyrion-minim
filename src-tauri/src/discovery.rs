//! LMS server discovery via UDP broadcast on port 3483.
//!
//! Request: `e` followed by TLV queries (4-byte tag, 1-byte length 0).
//! Reply:   `E` followed by TLVs (4-byte tag, 1-byte length, value).

use crate::config::{Server, DEFAULT_HTTP_PORT};
use serde::Serialize;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::time::{timeout_at, Instant};

const DISCOVERY_PORT: u16 = 3483;
const REQUEST: &[u8] = b"eNAME\0JSON\0UUID\0VERS\0";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Discovered {
    pub name: String,
    pub server: Server,
}

/// Broadcast a discovery request and collect every distinct reply that
/// arrives within `window`. Never fails: network errors yield an empty list.
pub async fn discover(window: Duration) -> Vec<Discovered> {
    match try_discover(window).await {
        Ok(found) => found,
        Err(err) => {
            log::warn!("discovery failed: {err}");
            Vec::new()
        }
    }
}

async fn try_discover(window: Duration) -> std::io::Result<Vec<Discovered>> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
    sock.set_broadcast(true)?;
    sock.send_to(REQUEST, (Ipv4Addr::BROADCAST, DISCOVERY_PORT))
        .await?;

    let deadline = Instant::now() + window;
    let mut found: Vec<Discovered> = Vec::new();
    let mut buf = [0u8; 1500];
    while let Ok(result) = timeout_at(deadline, sock.recv_from(&mut buf)).await {
        let (len, from) = result?;
        if let Some(d) = parse_reply(&buf[..len], from) {
            if !found.iter().any(|f| f.server == d.server) {
                log::info!(
                    "discovered {} at {}:{}",
                    d.name,
                    d.server.host,
                    d.server.port
                );
                found.push(d);
            }
        }
    }
    found.sort_by_key(|d| d.name.to_lowercase());
    Ok(found)
}

/// Parse a discovery reply. Returns `None` if it isn't a valid LMS reply.
pub fn parse_reply(data: &[u8], from: SocketAddr) -> Option<Discovered> {
    let fields = parse_tlvs(data.strip_prefix(b"E")?)?;
    let port = fields
        .get(b"JSON")
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(DEFAULT_HTTP_PORT);
    let host = match from.ip() {
        IpAddr::V4(ip) => ip.to_string(),
        IpAddr::V6(ip) => ip.to_string(),
    };
    let name = fields
        .get(b"NAME")
        .map(|v| String::from_utf8_lossy(v).trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| host.clone());
    Some(Discovered {
        name,
        server: Server { host, port },
    })
}

fn parse_tlvs(mut data: &[u8]) -> Option<HashMap<[u8; 4], &[u8]>> {
    let mut fields = HashMap::new();
    while !data.is_empty() {
        let (tag, rest) = data.split_first_chunk::<4>()?;
        let (&len, rest) = rest.split_first()?;
        let value = rest.get(..len as usize)?;
        fields.insert(*tag, value);
        data = &rest[len as usize..];
    }
    Some(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tlv(tag: &[u8; 4], value: &[u8]) -> Vec<u8> {
        let mut v = tag.to_vec();
        v.push(value.len() as u8);
        v.extend_from_slice(value);
        v
    }

    fn from() -> SocketAddr {
        "192.168.1.10:3483".parse().unwrap()
    }

    #[test]
    fn parses_reply_in_any_order() {
        let mut reply = b"E".to_vec();
        reply.extend(tlv(b"VERS", b"9.0.2"));
        reply.extend(tlv(b"JSON", b"9002"));
        reply.extend(tlv(b"NAME", b"Living Room"));
        let d = parse_reply(&reply, from()).unwrap();
        assert_eq!(d.name, "Living Room");
        assert_eq!(d.server.host, "192.168.1.10");
        assert_eq!(d.server.port, 9002);
    }

    #[test]
    fn defaults_missing_fields() {
        let d = parse_reply(b"E", from()).unwrap();
        assert_eq!(d.name, "192.168.1.10");
        assert_eq!(d.server.port, DEFAULT_HTTP_PORT);
    }

    #[test]
    fn rejects_malformed() {
        assert!(parse_reply(b"", from()).is_none());
        assert!(parse_reply(b"eNAME\0", from()).is_none()); // our own request echoed
        assert!(parse_reply(b"ENAME\x05ab", from()).is_none()); // truncated value
        assert!(parse_reply(b"ENAM", from()).is_none()); // truncated tag
    }

    #[test]
    fn ignores_bad_port() {
        let mut reply = b"E".to_vec();
        reply.extend(tlv(b"JSON", b"notaport"));
        assert_eq!(
            parse_reply(&reply, from()).unwrap().server.port,
            DEFAULT_HTTP_PORT
        );
    }
}
