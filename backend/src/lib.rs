#![recursion_limit = "256"]

pub mod api;
pub mod audit;
pub mod auth;
pub mod backup;
pub mod config;
pub mod db;
pub mod domain;
pub mod errors;
pub mod licensing;
pub mod seed;
pub mod state;

use crate::config::AppConfig;
use crate::state::AppState;
use axum::Router;

pub async fn init_app(config: AppConfig) -> Result<(Router, AppState), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(&config.data_dir)?;
    std::fs::create_dir_all(&config.attachments_dir)?;
    std::fs::create_dir_all(&config.backups_dir)?;

    if config.reset_demo && config.mode.is_demo() && config.db_path.exists() {
        let _ = std::fs::remove_file(&config.db_path);
        let _ = std::fs::remove_file(config.db_path.with_extension("db-wal"));
        let _ = std::fs::remove_file(config.db_path.with_extension("db-shm"));
    }

    let pool = db::open_sqlite_pool(&config.db_path).await?;
    db::run_migrations(&pool).await?;

    if config.seed_demo_if_empty && config.mode.is_demo() {
        seed::seed_demo_data(&pool, &config.attachments_dir).await?;
    } else if !seed::is_seeded(&pool).await && !config.mode.is_demo() {
        seed::seed_blank_customer(&pool, "My Dental Clinic").await?;
    }

    let state = AppState::new(pool, config);
    let router = api::build_router(state.clone());
    Ok((router, state))
}
