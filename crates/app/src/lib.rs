//! Wiring for the inputviz binary, split out as a library so integration
//! tests can start the full pipeline (input source → aggregator → server)
//! without spawning a process.
#![forbid(unsafe_code)]

pub mod pipeline;
pub mod single_instance;

use std::net::SocketAddr;

use overlay_server::{guard::GuardConfig, ServerState, BROADCAST_CAPACITY};
use shared::InputEvent;
use tokio::net::TcpListener;
use tokio::sync::{broadcast, mpsc, watch};
use tokio::task::JoinHandle;

/// Where input comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputSource {
    /// Generated fake input (`--simulate`). Works on every platform.
    Simulated,
    /// Windows Raw Input. Not wired up until Milestone 2.
    RawInput,
    /// No input at all (server and pages only).
    None,
}

/// Handles to a running core. Dropping it does not stop the tasks; call
/// [`Core::shutdown`] or let the runtime end.
pub struct Core {
    pub addr: SocketAddr,
    /// Send `true` to pause (privacy), `false` to resume.
    pub pause: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
}

impl Core {
    pub fn shutdown(self) {
        for t in self.tasks {
            t.abort();
        }
    }
}

/// Start the input source, the aggregation pipeline and the web server on an
/// already-bound listener.
pub fn start(
    listener: TcpListener,
    source: InputSource,
    allow_remote: bool,
) -> anyhow::Result<Core> {
    let addr = listener.local_addr()?;
    let (event_tx, event_rx) = mpsc::unbounded_channel::<InputEvent>();
    let (out_tx, _) = broadcast::channel(BROADCAST_CAPACITY);
    let (pause_tx, pause_rx) = watch::channel(false);

    let mut tasks = Vec::new();
    match source {
        InputSource::Simulated => tasks.push(tokio::spawn(input_core::simulate::run(event_tx))),
        InputSource::RawInput => {
            tracing::warn!(
                "Raw Input capture is not implemented yet (Milestone 2); \
                 run with --simulate to see demo input"
            );
            // Keep the sender alive so the pipeline doesn't treat this as end-of-input.
            tasks.push(tokio::spawn(async move {
                let _keep = event_tx;
                std::future::pending::<()>().await;
            }));
        }
        InputSource::None => drop(event_tx),
    }

    tasks.push(tokio::spawn(pipeline::run(
        event_rx,
        out_tx.clone(),
        pause_rx.clone(),
    )));

    let state = ServerState::new(
        out_tx,
        pause_rx,
        GuardConfig {
            port: addr.port(),
            allow_remote,
        },
    );
    tasks.push(tokio::spawn(async move {
        if let Err(e) = overlay_server::serve(listener, state).await {
            tracing::error!("server stopped: {e:#}");
        }
    }));

    Ok(Core {
        addr,
        pause: pause_tx,
        tasks,
    })
}
