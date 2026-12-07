//! Single-instance check.
//!
//! The overlay port doubles as the instance lock: if binding fails because
//! the port is taken, we ask whoever holds it for `/api/health`. If it
//! answers as inputviz, the caller opens the settings page and exits instead
//! of starting a second server. A named Win32 mutex is added with the tray
//! work in Milestone 4, for the case where the port is changed between runs.

use std::net::SocketAddr;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub enum BindOutcome {
    /// We own the port; start normally.
    Bound(TcpListener),
    /// Another inputviz is already serving on this address.
    AlreadyRunning,
}

pub async fn bind_or_detect(addr: SocketAddr) -> anyhow::Result<BindOutcome> {
    match TcpListener::bind(addr).await {
        Ok(l) => Ok(BindOutcome::Bound(l)),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            if is_inputviz(addr).await {
                Ok(BindOutcome::AlreadyRunning)
            } else {
                anyhow::bail!(
                    "port {} is already used by another program. \
                     Pick another with --port (or in settings) and update the OBS Browser Source URL.",
                    addr.port()
                )
            }
        }
        Err(e) => Err(anyhow::Error::new(e).context(format!("could not listen on {addr}"))),
    }
}

/// Minimal HTTP/1.1 GET so we don't need an HTTP client dependency.
async fn is_inputviz(addr: SocketAddr) -> bool {
    let probe = async {
        let connect_addr = if addr.ip().is_unspecified() {
            SocketAddr::from(([127, 0, 0, 1], addr.port()))
        } else {
            addr
        };
        let mut stream = TcpStream::connect(connect_addr).await.ok()?;
        let req = format!(
            "GET /api/health HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
            addr.port()
        );
        stream.write_all(req.as_bytes()).await.ok()?;
        let mut buf = Vec::new();
        stream.take(8192).read_to_end(&mut buf).await.ok()?;
        let text = String::from_utf8_lossy(&buf);
        Some(text.contains(&format!("\"app\":\"{}\"", shared::APP_NAME)))
    };
    tokio::time::timeout(Duration::from_secs(2), probe)
        .await
        .ok()
        .flatten()
        .unwrap_or(false)
}
