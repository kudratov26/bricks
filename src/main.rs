use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use axum::{Router, routing::get};
use bricks::seed::{SeedMode, init_workspace};
use bricks::{AppState, Engine, config::Config};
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
        /// Force-seed the first-run workspace on startup. A brand-new or
        /// empty workspace is seeded automatically; use --no-seed to start
        /// empty instead.
        #[arg(long, conflicts_with = "no_seed")]
        seed: bool,
        /// Start empty: do not seed a brand-new or empty workspace on this boot.
        #[arg(long)]
        no_seed: bool,
    },
    /// Initialize the data directory with the seeded first-run workspace.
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

    // Load local env files before reading config or CLI env. Explicit shell
    // environment variables always win; `.env.local` overrides `.env`.
    // (dotenvy does not override already-set variables.)
    let _ = dotenvy::from_filename(".env.local");
    let _ = dotenvy::from_filename(".env");
    let _ = dotenvy::dotenv();

    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Serve {
        bind: "127.0.0.1".to_owned(),
        port: 8787,
        data_dir: PathBuf::from(".bricks"),
        seed: false,
        no_seed: false,
    }) {
        Command::Serve {
            bind,
            port,
            data_dir,
            seed: force_seed,
            no_seed,
        } => {
            let seed_mode = if no_seed {
                SeedMode::Never
            } else if force_seed {
                SeedMode::Force
            } else {
                SeedMode::FirstBoot
            };
            let (store, registry) = init_workspace(&data_dir, seed_mode)?;
            let config = Config::from_env()?;
            let llm = config.build_provider()?;
            let (tx, _) = broadcast::channel(128);
            let engine = Arc::new(Engine::new(Arc::clone(&store), config, llm, tx.clone()));
            let provider = engine.provider_name().to_owned();
            let state = AppState::new(store, registry, tx, engine);
            bricks::scheduler::spawn(Arc::clone(&state.engine));
            let app = Router::new()
                .merge(bricks::api::router(state))
                .route("/", get(bricks::ui::index))
                .route("/app.css", get(bricks::ui::css))
                .route("/app.js", get(bricks::ui::js))
                .route("/icons.js", get(bricks::ui::icons_js))
                .route("/fonts/inter-variable.woff2", get(bricks::ui::font))
                .nest_service("/assets", tower_http::services::ServeDir::new("web/assets"))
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
            let (store, registry) = init_workspace(&data_dir, SeedMode::Force)?;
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
