use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub attachments_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub frontend_dist_dir: PathBuf,
    pub mode: AppMode,
    pub reset_demo: bool,
    pub seed_demo_if_empty: bool,
    pub allow_demo_license_key: bool,
    pub vendor_public_key_b64: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppMode {
    Demo,
    Customer,
}

impl AppMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            AppMode::Demo => "demo",
            AppMode::Customer => "customer",
        }
    }

    pub fn is_demo(&self) -> bool {
        matches!(self, AppMode::Demo)
    }
}

impl AppConfig {
    pub fn for_test(data_dir: PathBuf, mode: AppMode) -> Self {
        let db_path = data_dir.join("chairbook.db");
        let attachments_dir = data_dir.join("attachments");
        let backups_dir = data_dir.join("backups");
        Self {
            host: "127.0.0.1".to_string(),
            port: 0,
            data_dir,
            db_path,
            attachments_dir,
            backups_dir,
            frontend_dist_dir: PathBuf::from("frontend/dist"),
            mode,
            reset_demo: false,
            seed_demo_if_empty: false,
            allow_demo_license_key: mode.is_demo(),
            vendor_public_key_b64: None,
        }
    }
}
