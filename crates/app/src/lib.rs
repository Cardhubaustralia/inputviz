//! Wiring for the inputviz binary, split out as a library so integration
//! tests can start the full pipeline (input source → aggregator → server)
//! without spawning a process.
#![forbid(unsafe_code)]

pub mod pipeline;
pub mod single_instance;

use std::net::SocketAddr;
use std::sync::{Arc, RwLock};

use input_core::SharedFilter;
use overlay_server::{guard::GuardConfig, ServerState, BROADCAST_CAPACITY};
use shared::devices::{DevicesSnapshot, SharedDevices};
use shared::InputEvent;
use tokio::net::TcpListener;
use tokio::sync::{broadcast, mpsc, watch};
use tokio::task::JoinHandle;

/// Where input comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputSource {
    /// Generated fake input (`--simulate`). Works on every platform.
    Simulated,
    /// Windows Raw Input (Windows only).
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
    /// Current device list (written by the capture thread).
    pub devices: SharedDevices,
    /// Which devices' input is shown. Edit it to change live.
    pub filter: SharedFilter,
    tasks: Vec<JoinHandle<()>>,
    #[cfg(windows)]
    capture: Option<input_core::win32::Capture>,
}

impl Core {
    pub fn shutdown(self) {
        #[cfg(windows)]
        if let Some(capture) = self.capture {
            capture.stop();
        }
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
    let devices: SharedDevices = Arc::new(RwLock::new(DevicesSnapshot {
        source: "none".into(),
        ..Default::default()
    }));
    let filter: SharedFilter = Arc::default();

    let mut tasks = Vec::new();
    #[cfg(windows)]
    let mut capture = None;
    match source {
        InputSource::Simulated => {
            if let Ok(mut snap) = devices.write() {
                *snap = input_core::simulate::devices_snapshot();
            }
            tasks.push(tokio::spawn(input_core::simulate::run(event_tx)));
        }
        #[cfg(windows)]
        InputSource::RawInput => {
            capture = Some(input_core::win32::start(
                event_tx,
                devices.clone(),
                filter.clone(),
            )?);
        }
        #[cfg(not(windows))]
        InputSource::RawInput => {
            anyhow::bail!("Raw Input capture is only available on Windows; use --simulate")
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
        devices.clone(),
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
        devices,
        filter,
        tasks,
        #[cfg(windows)]
        capture,
    })
}
