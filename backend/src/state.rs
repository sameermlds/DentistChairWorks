use crate::config::AppConfig;
use sqlx::SqlitePool;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Clone)]
pub struct AppState {
    pub pool: Arc<RwLock<SqlitePool>>,
    pub config: Arc<AppConfig>,
}

impl AppState {
    pub fn new(pool: SqlitePool, config: AppConfig) -> Self {
        Self {
            pool: Arc::new(RwLock::new(pool)),
            config: Arc::new(config),
        }
    }

    pub async fn db(&self) -> SqlitePool {
        self.pool.read().await.clone()
    }
}
