use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::Result;
use axum::{Json, Router, routing::get};
use clap::{Parser, Subcommand};
use serde_json::json;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "bricks", version, about = "Self-hosted AI teammates")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Start the Bricks web server.
    Serve {
        /// Address to bind.
        #[arg(long, default_value = "127.0.0.1")]
        bind: String,
        /// Port to bind.
        #[arg(long, default_value_t = 8787)]
        port: u16,
        /// Directory for state and bot computers.
        #[arg(long, env = "BRICKS_DATA_DIR", default_value = ".bricks")]
        data_dir: PathBuf,
    },
    /// Initialize the data directory with the demo workspace.
    Seed {
        #[arg(long, env = "BRICKS_DATA_DIR", default_value = ".bricks")]
        data_dir: PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("bricks=info")),
        )
        .init();

    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Serve {
        bind: "127.0.0.1".to_owned(),
        port: 8787,
        data_dir: PathBuf::from(".bricks"),
    }) {
        Command::Serve {
            bind,
            port,
            data_dir,
        } => {
            std::fs::create_dir_all(&data_dir)?;
            let app = Router::new().route(
                "/healthz",
                get(|| async { Json(json!({"ok": true, "service": "bricks"})) }),
            );
            let addr: SocketAddr = format!("{bind}:{port}").parse()?;
            let listener = tokio::net::TcpListener::bind(addr).await?;
            info!("Bricks listening on http://{addr} (data: {})", data_dir.display());
            axum::serve(listener, app).await?;
        }
        Command::Seed { data_dir } => {
            std::fs::create_dir_all(&data_dir)?;
            println!("Initialized {}", data_dir.display());
        }
    }
    Ok(())
}
