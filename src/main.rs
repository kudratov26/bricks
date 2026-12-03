use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Result;
use axum::{Router, response::Html, routing::get};
use bricks::{
    AppState, Engine, Store, TemplateRegistry,
    config::Config,
    seed,
};
use clap::{Parser, Subcommand};
use tokio::sync::broadcast;
use tower_http::trace::TraceLayer;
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
        /// Install/refresh the demo workspace on startup.
        #[arg(long)]
        seed: bool,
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
        seed: false,
    }) {
        Command::Serve {
            bind,
            port,
            data_dir,
            seed: force_seed,
        } => {
            let (store, registry) = init_workspace(&data_dir, force_seed)?;
            let config = Config::from_env()?;
            let llm = config.build_provider()?;
            let (tx, _) = broadcast::channel(128);
            let engine = Arc::new(Engine::new(
                Arc::clone(&store),
                config,
                llm,
                tx.clone(),
            ));
            let provider = engine.provider_name().to_owned();
            let state = AppState::new(store, registry, tx, engine);
            let app = Router::new()
                .merge(bricks::api::router(state))
                .route("/", get(root))
                .layer(TraceLayer::new_for_http());
            let addr: SocketAddr = format!("{bind}:{port}").parse()?;
            let listener = tokio::net::TcpListener::bind(addr).await?;
            info!(
                "Bricks listening on http://{addr} (data: {}, provider: {provider})",
                data_dir.display()
            );
            axum::serve(listener, app).await?;
        }
        Command::Seed { data_dir } => {
            let (store, registry) = init_workspace(&data_dir, true)?;
            let snapshot = store.snapshot()?;
            println!(
                "Seeded {} with {} bots, {} channels, {} messages",
                data_dir.display(),
                snapshot.bots.len(),
                snapshot.channels.len(),
                snapshot.messages.len()
            );
            let _ = registry;
        }
    }
    Ok(())
}

fn init_workspace(
    data_dir: &Path,
    force_seed: bool,
) -> Result<(Arc<Store>, Arc<TemplateRegistry>)> {
    let (store, is_new) = Store::load_or_init(data_dir)?;
    let registry = TemplateRegistry::builtins()?;
    let snapshot = store.snapshot()?;
    if is_new || force_seed || snapshot.bots.is_empty() {
        let report = seed::seed(&store, &registry)?;
        info!(
            installed_bots = report.installed_bots,
            channels = report.channels,
            messages = report.messages,
            "demo workspace ready"
        );
    }
    Ok((Arc::new(store), Arc::new(registry)))
}

async fn root() -> Html<&'static str> {
    Html(
        r#"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>Bricks</title>
<style>
body{font-family:ui-sans-serif,system-ui,sans-serif;background:#11100e;color:#f4ede3;display:grid;place-items:center;min-height:100vh;margin:0}
main{max-width:640px;padding:2rem}
h1{font-size:2rem;margin:0 0 .5rem}code{background:#26221d;padding:.15rem .35rem;border-radius:4px}
a{color:#f0a35e}
</style></head>
<body><main>
<h1>Bricks</h1>
<p>Self-hosted AI teammates with their own computers.</p>
<p>The API is live. The web UI arrives in milestone 6.</p>
<ul>
<li><a href="/healthz">/healthz</a></li>
<li><a href="/api/state">/api/state</a></li>
<li><a href="/api/templates">/api/templates</a></li>
</ul>
</main></body></html>"#,
    )
}
