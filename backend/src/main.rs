use chairbook_server::config::{AppConfig, AppMode};
use chairbook_server::init_app;
use clap::Parser;
use std::path::PathBuf;
use tokio::net::TcpListener;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Parser, Debug)]
#[command(name = "chairbook-server", about = "Chairbook Dental Clinic CRM & Mini EMR")]
struct Cli {
    #[arg(long, env = "CHAIRBOOK_HOST", default_value = "127.0.0.1")]
    host: String,

    #[arg(long, env = "CHAIRBOOK_PORT", default_value_t = 8080)]
    port: u16,

    #[arg(long, env = "CHAIRBOOK_DATA_DIR", default_value = "./data")]
    data_dir: PathBuf,

    #[arg(long, env = "CHAIRBOOK_FRONTEND_DIST", default_value = "./frontend/dist")]
    frontend_dist: PathBuf,

    #[arg(long, env = "CHAIRBOOK_MODE", default_value = "demo")]
    mode: String,

    #[arg(long, default_value_t = false)]
    reset_demo: bool,

    #[arg(long, env = "CHAIRBOOK_VENDOR_PUBLIC_KEY")]
    vendor_public_key: Option<String>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "chairbook_server=info,tower_http=warn".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let cli = Cli::parse();
    let mode = if cli.mode.eq_ignore_ascii_case("customer") {
        AppMode::Customer
    } else {
        AppMode::Demo
    };

    let db_path = cli.data_dir.join("chairbook.db");
    let attachments_dir = cli.data_dir.join("attachments");
    let backups_dir = cli.data_dir.join("backups");

    let config = AppConfig {
        host: cli.host.clone(),
        port: cli.port,
        data_dir: cli.data_dir.clone(),
        db_path: db_path.clone(),
        attachments_dir,
        backups_dir,
        frontend_dist_dir: cli.frontend_dist.clone(),
        mode,
        reset_demo: cli.reset_demo,
        seed_demo_if_empty: mode.is_demo(),
        allow_demo_license_key: mode.is_demo(),
        vendor_public_key_b64: cli.vendor_public_key,
    };

    let (router, _state) = init_app(config).await?;
    let addr = format!("{}:{}", cli.host, cli.port);
    let listener = TcpListener::bind(&addr).await?;

    tracing::info!(
        "Chairbook {} ({}) listening on http://{} (db: {})",
        env!("CARGO_PKG_VERSION"),
        mode.as_str(),
        addr,
        db_path.display()
    );
    if mode.is_demo() {
        tracing::info!("Demo accounts password: Chairbook@2026 (users: owner, dentist, dentist2, assistant, reception, billing, auditor, admin, buyer, vendor)");
    }

    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("Shutting down Chairbook gracefully.");
}
