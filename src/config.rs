use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub temp_dir: PathBuf,
    pub temp_ttl_secs: u64,
    pub static_dir: PathBuf,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let port = std::env::var("DEVBOX_PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(3000);

        let data_dir = std::env::var("DEVBOX_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data"));

        let static_dir = std::env::var("DEVBOX_STATIC_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("web/dist"));

        let temp_ttl_secs = std::env::var("DEVBOX_TEMP_TTL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(3600);

        let db_path = data_dir.join("devbox.db");
        let temp_dir = data_dir.join("tmp");

        Self {
            // Keep server strictly local-only per project security rules.
            host: "127.0.0.1".to_string(),
            port,
            data_dir,
            db_path,
            temp_dir,
            temp_ttl_secs,
            static_dir,
        }
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}
