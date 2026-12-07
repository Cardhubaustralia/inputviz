//! inputviz: keyboard and mouse overlay for OBS.
#![forbid(unsafe_code)]
// Release builds on Windows run without a console window (tray app).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use anyhow::bail;
use clap::Parser;
use inputviz_app::single_instance::{bind_or_detect, BindOutcome};
use inputviz_app::InputSource;
use tracing_subscriber::EnvFilter;

#[derive(Parser, Debug)]
#[command(name = "inputviz", version, about)]
struct Cli {
    /// Generate fake keyboard/mouse input instead of reading real devices.
    /// Works on any OS; for UI development and testing.
    #[arg(long)]
    simulate: bool,

    /// Port for the local overlay server.
    #[arg(long, default_value_t = shared::DEFAULT_PORT)]
    port: u16,

    /// Address to bind. Anything other than a loopback address exposes your
    /// keystrokes to the network and requires --allow-remote.
    #[arg(long, default_value_t = IpAddr::V4(Ipv4Addr::LOCALHOST))]
    bind: IpAddr,

    /// Allow binding to a non-loopback address. Anyone who can reach this
    /// computer on the network can then see everything you type.
    #[arg(long)]
    allow_remote: bool,

    /// Don't open the settings page when another instance is already running.
    #[arg(long)]
    no_open: bool,
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_env("INPUTVIZ_LOG").unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run(cli))
}

async fn run(cli: Cli) -> anyhow::Result<()> {
    if !cli.bind.is_loopback() {
        if !cli.allow_remote {
            bail!(
                "refusing to bind to {} without --allow-remote: other devices on the network \
                 would be able to see every key you press",
                cli.bind
            );
        }
        tracing::warn!(
            "REMOTE ACCESS ENABLED on {}: anyone who can reach this address can see your input",
            cli.bind
        );
    }

    let source = if cli.simulate {
        InputSource::Simulated
    } else if cfg!(windows) {
        InputSource::RawInput
    } else {
        bail!("real input capture only works on Windows; run with --simulate on this platform");
    };

    let addr = SocketAddr::new(cli.bind, cli.port);
    let listener = match bind_or_detect(addr).await? {
        BindOutcome::Bound(l) => l,
        BindOutcome::AlreadyRunning => {
            let url = format!("http://127.0.0.1:{}/settings", cli.port);
            tracing::info!("inputviz is already running; opening {url}");
            if !cli.no_open {
                if let Err(e) = webbrowser::open(&url) {
                    tracing::warn!("could not open a browser: {e}");
                }
            }
            return Ok(());
        }
    };

    let core = inputviz_app::start(listener, source, cli.allow_remote)?;
    let port = core.addr.port();
    tracing::info!("OBS Browser Source URL: http://127.0.0.1:{port}/overlay");
    tracing::info!("Settings: http://127.0.0.1:{port}/settings");
    if cli.simulate {
        tracing::info!("simulated input is ON (no real keyboard/mouse is read)");
    }

    tokio::signal::ctrl_c().await?;
    tracing::info!("shutting down");
    core.shutdown();
    Ok(())
}
