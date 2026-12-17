//! Check that a host:port is an LMS server with the Material skin installed.
//!
//! Uses a minimal HTTP/1.0 request over TCP rather than an HTTP client crate:
//! we only need the status line.

use crate::config::Server;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{lookup_host, TcpStream};
use tokio::time::timeout;

const TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CheckError {
    #[error("Couldn't find a server called \"{0}\".")]
    UnknownHost(String),
    #[error("Couldn't connect to {0}. Check the address and that LMS is running.")]
    Unreachable(String),
    #[error("{0} didn't respond like an LMS server.")]
    NotLms(String),
    #[error("Connected to LMS, but the Material skin isn't installed (HTTP {0}).")]
    NoMaterial(u16),
}

pub async fn check(server: &Server) -> Result<(), CheckError> {
    let target = format!("{}:{}", server.host, server.port);
    let addr = timeout(TIMEOUT, lookup_host(&target))
        .await
        .ok()
        .and_then(|r| r.ok())
        .and_then(|mut addrs| addrs.next())
        .ok_or_else(|| CheckError::UnknownHost(server.host.clone()))?;

    let unreachable = || CheckError::Unreachable(target.clone());
    let mut stream = timeout(TIMEOUT, TcpStream::connect(addr))
        .await
        .map_err(|_| unreachable())?
        .map_err(|_| unreachable())?;

    let request =
        format!("GET /Material/ HTTP/1.0\r\nHost: {target}\r\nUser-Agent: LyrionMinim\r\n\r\n");
    let mut head = [0u8; 64];
    let read = timeout(TIMEOUT, async {
        stream.write_all(request.as_bytes()).await?;
        stream.read(&mut head).await
    })
    .await;
    let n = match read {
        Ok(Ok(n)) => n,
        _ => return Err(CheckError::NotLms(target)),
    };

    match parse_status(&head[..n]) {
        Some(200) => Ok(()),
        Some(code) => Err(CheckError::NoMaterial(code)),
        None => Err(CheckError::NotLms(target)),
    }
}

/// Extract the status code from `HTTP/1.x NNN ...`.
fn parse_status(head: &[u8]) -> Option<u16> {
    let line = std::str::from_utf8(head).ok()?.lines().next()?;
    let mut parts = line.split_whitespace();
    parts.next().filter(|p| p.starts_with("HTTP/"))?;
    parts.next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn parses_status_line() {
        assert_eq!(parse_status(b"HTTP/1.1 200 OK\r\n"), Some(200));
        assert_eq!(parse_status(b"HTTP/1.0 404 Not Found\r\n"), Some(404));
        assert_eq!(parse_status(b"SSH-2.0-OpenSSH\r\n"), None);
        assert_eq!(parse_status(b""), None);
    }

    async fn serve_once(response: &'static [u8]) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 512];
            let _ = sock.read(&mut buf).await;
            let _ = sock.write_all(response).await;
        });
        Server {
            host: "127.0.0.1".into(),
            port,
        }
    }

    #[tokio::test]
    async fn accepts_material() {
        let server = serve_once(b"HTTP/1.1 200 OK\r\n\r\n").await;
        assert_eq!(check(&server).await, Ok(()));
    }

    #[tokio::test]
    async fn reports_missing_material() {
        let server = serve_once(b"HTTP/1.1 404 Not Found\r\n\r\n").await;
        assert_eq!(check(&server).await, Err(CheckError::NoMaterial(404)));
    }

    #[tokio::test]
    async fn reports_refused() {
        // Bind then drop to get a port that is very likely closed.
        let port = TcpListener::bind("127.0.0.1:0")
            .await
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let server = Server {
            host: "127.0.0.1".into(),
            port,
        };
        assert!(matches!(
            check(&server).await,
            Err(CheckError::Unreachable(_))
        ));
    }
}
