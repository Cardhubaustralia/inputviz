//! Local web server for inputviz.
//!
//! Routes:
//! * `GET /overlay`, `GET /settings`: the two web pages (embedded in the binary).
//! * `GET /ws`: WebSocket stream of [`ServerMessage`]s.
//! * `GET /api/devices`: keyboards/mice, active keyboard, layout suggestions.
//! * `GET /api/health`: `{"app":"inputviz","version":...}`, used by the
//!   single-instance check.
//! * Everything else under `/` is looked up in the embedded `web/` folder,
//!   and `/assets/...` in the embedded `assets/` folder.
//!
//! Every request goes through [`guard::check_request`], which rejects
//! requests whose `Host` or `Origin` isn't this local server. That stops other
//! websites in the user's browser from reading the input stream (including via
//! DNS rebinding).
#![forbid(unsafe_code)]

pub mod guard;
mod static_files;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::{IntoResponse, Redirect};
use axum::routing::get;
use axum::{middleware, Json, Router};
use futures_util::{SinkExt, StreamExt};
use shared::devices::{DevicesSnapshot, SharedDevices};
use shared::{ServerMessage, APP_NAME, PROTOCOL_VERSION};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, watch};

/// How many messages a slow client may fall behind before it skips ahead.
pub const BROADCAST_CAPACITY: usize = 1024;

/// Shared state handed to every request.
#[derive(Clone)]
pub struct ServerState {
    inner: Arc<Inner>,
}

struct Inner {
    tx: broadcast::Sender<ServerMessage>,
    paused: watch::Receiver<bool>,
    devices: SharedDevices,
    guard: guard::GuardConfig,
}

impl ServerState {
    /// `tx` carries messages to every connected page. `paused` is read when a
    /// page connects so it starts in the right state.
    pub fn new(
        tx: broadcast::Sender<ServerMessage>,
        paused: watch::Receiver<bool>,
        devices: SharedDevices,
        guard: guard::GuardConfig,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                tx,
                paused,
                devices,
                guard,
            }),
        }
    }

    pub fn guard(&self) -> &guard::GuardConfig {
        &self.inner.guard
    }
}

/// Build the router. Exposed separately from [`serve`] for tests.
pub fn router(state: ServerState) -> Router {
    Router::new()
        .route("/", get(|| async { Redirect::temporary("/settings") }))
        .route("/overlay", get(static_files::overlay_page))
        .route("/settings", get(static_files::settings_page))
        .route("/ws", get(ws_handler))
        .route("/api/health", get(health))
        .route("/api/devices", get(devices))
        .route("/assets/{*path}", get(static_files::asset_file))
        .fallback(get(static_files::web_file))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            guard::check_request,
        ))
        .with_state(state)
}

/// Serve on an already-bound listener until the future is dropped.
pub async fn serve(listener: TcpListener, state: ServerState) -> anyhow::Result<()> {
    let addr = listener.local_addr()?;
    tracing::info!("overlay server listening on http://{addr}");
    axum::serve(
        listener,
        router(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

#[derive(serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct Health {
    pub app: String,
    pub version: String,
}

async fn health() -> Json<Health> {
    Json(Health {
        app: APP_NAME.into(),
        version: env!("CARGO_PKG_VERSION").into(),
    })
}

async fn devices(State(state): State<ServerState>) -> Json<DevicesSnapshot> {
    let snap = match state.inner.devices.read() {
        Ok(s) => s.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    };
    Json(snap)
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<ServerState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| client_session(socket, state))
}

async fn client_session(socket: WebSocket, state: ServerState) {
    let (mut sink, mut stream) = socket.split();
    // Subscribe before sending hello so no message falls between the two.
    let mut rx = state.inner.tx.subscribe();
    let hello = ServerMessage::Hello {
        app: APP_NAME.into(),
        version: env!("CARGO_PKG_VERSION").into(),
        protocol: PROTOCOL_VERSION,
        paused: *state.inner.paused.borrow(),
    };
    if send_json(&mut sink, &hello).await.is_err() {
        return;
    }
    tracing::debug!("overlay client connected");

    loop {
        tokio::select! {
            msg = rx.recv() => match msg {
                Ok(msg) => {
                    if send_json(&mut sink, &msg).await.is_err() {
                        break;
                    }
                }
                // A slow client missed some frames: skip ahead rather than
                // disconnecting. Held-key state self-corrects on the next
                // key event.
                Err(broadcast::error::RecvError::Lagged(n)) => {
                    tracing::debug!(skipped = n, "overlay client lagged");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            },
            incoming = stream.next() => match incoming {
                // Pages don't send anything yet; ignore all but close.
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            },
        }
    }
    tracing::debug!("overlay client disconnected");
}

async fn send_json<S>(sink: &mut S, msg: &ServerMessage) -> Result<(), ()>
where
    S: SinkExt<Message> + Unpin,
{
    let text = serde_json::to_string(msg).map_err(|_| ())?;
    sink.send(Message::Text(text.into())).await.map_err(|_| ())
}
