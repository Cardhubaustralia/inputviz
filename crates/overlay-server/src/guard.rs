//! Request guard: only this machine's own pages may talk to the server.
//!
//! Binding to 127.0.0.1 alone is not enough. Any website open in the user's
//! browser can try `new WebSocket("ws://127.0.0.1:7878/ws")`, and a DNS
//! rebinding attack can make a remote hostname resolve to 127.0.0.1. So:
//!
//! * `Host` must be `127.0.0.1:<port>`, `localhost:<port>` or `[::1]:<port>`
//!   (defeats DNS rebinding: the attacker's hostname shows up in `Host`).
//! * If an `Origin` header is present (browsers always send one for
//!   WebSockets and cross-origin requests), it must be `http://` plus that
//!   same `Host` (defeats other websites).
//!
//! With remote access enabled (`allow_remote`), any `Host` is accepted, but
//! `Origin` must still match `Host`.

use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::ServerState;

#[derive(Debug, Clone)]
pub struct GuardConfig {
    /// The port the server actually bound (may differ from config if 0).
    pub port: u16,
    /// User explicitly enabled binding to a non-loopback address.
    pub allow_remote: bool,
}

/// Why a request was rejected. Never includes header values in logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    MissingHost,
    ForeignHost,
    ForeignOrigin,
}

impl GuardConfig {
    fn local_hosts(&self) -> [String; 3] {
        let p = self.port;
        [
            format!("127.0.0.1:{p}"),
            format!("localhost:{p}"),
            format!("[::1]:{p}"),
        ]
    }

    /// Decide whether a request with these headers may proceed.
    pub fn check(&self, host: Option<&str>, origin: Option<&str>) -> Result<(), Rejection> {
        let host = host
            .map(|h| h.trim().to_ascii_lowercase())
            .filter(|h| !h.is_empty())
            .ok_or(Rejection::MissingHost)?;
        if !self.allow_remote && !self.local_hosts().contains(&host) {
            return Err(Rejection::ForeignHost);
        }
        if let Some(origin) = origin {
            let origin = origin.trim().to_ascii_lowercase();
            if origin != format!("http://{host}") {
                return Err(Rejection::ForeignOrigin);
            }
        }
        Ok(())
    }
}

/// axum middleware wrapper around [`GuardConfig::check`].
pub async fn check_request(
    State(state): State<ServerState>,
    request: Request,
    next: Next,
) -> Response {
    let headers = request.headers();
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    match state.guard().check(host, origin) {
        Ok(()) => next.run(request).await,
        Err(why) => {
            tracing::warn!(reason = ?why, path = request.uri().path(), "rejected request");
            (
                StatusCode::FORBIDDEN,
                "forbidden: inputviz only accepts requests from this computer",
            )
                .into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local() -> GuardConfig {
        GuardConfig {
            port: 7878,
            allow_remote: false,
        }
    }

    #[test]
    fn local_hosts_without_origin_pass() {
        let g = local();
        for h in [
            "127.0.0.1:7878",
            "localhost:7878",
            "[::1]:7878",
            "LOCALHOST:7878",
        ] {
            assert_eq!(g.check(Some(h), None), Ok(()), "{h}");
        }
    }

    #[test]
    fn same_origin_passes() {
        let g = local();
        assert_eq!(
            g.check(Some("127.0.0.1:7878"), Some("http://127.0.0.1:7878")),
            Ok(())
        );
    }

    #[test]
    fn other_website_is_rejected() {
        let g = local();
        assert_eq!(
            g.check(Some("127.0.0.1:7878"), Some("https://evil.example")),
            Err(Rejection::ForeignOrigin)
        );
        // Same host but different port is a different origin.
        assert_eq!(
            g.check(Some("127.0.0.1:7878"), Some("http://127.0.0.1:9999")),
            Err(Rejection::ForeignOrigin)
        );
        assert_eq!(
            g.check(Some("127.0.0.1:7878"), Some("null")),
            Err(Rejection::ForeignOrigin)
        );
    }

    #[test]
    fn dns_rebinding_is_rejected() {
        let g = local();
        assert_eq!(
            g.check(Some("evil.example:7878"), Some("http://evil.example:7878")),
            Err(Rejection::ForeignHost)
        );
        assert_eq!(
            g.check(Some("127.0.0.1:1234"), None),
            Err(Rejection::ForeignHost)
        );
    }

    #[test]
    fn missing_host_is_rejected() {
        assert_eq!(local().check(None, None), Err(Rejection::MissingHost));
        assert_eq!(local().check(Some(" "), None), Err(Rejection::MissingHost));
    }

    #[test]
    fn remote_mode_still_requires_same_origin() {
        let g = GuardConfig {
            port: 7878,
            allow_remote: true,
        };
        assert_eq!(g.check(Some("192.168.1.20:7878"), None), Ok(()));
        assert_eq!(
            g.check(Some("192.168.1.20:7878"), Some("http://192.168.1.20:7878")),
            Ok(())
        );
        assert_eq!(
            g.check(Some("192.168.1.20:7878"), Some("https://evil.example")),
            Err(Rejection::ForeignOrigin)
        );
    }
}
