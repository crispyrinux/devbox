use std::path::PathBuf;

use crate::cli::CliOptions;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub temp_dir: PathBuf,
    pub temp_ttl_secs: u64,
    pub static_dir: Option<PathBuf>,
    pub open_browser: bool,
}

impl AppConfig {
    pub fn from_env() -> Self {
        Self::from_env_and_cli(&CliOptions::default())
    }

    pub fn from_env_and_cli(cli: &CliOptions) -> Self {
        let port = cli
            .port
            .or_else(|| {
                std::env::var("DEVBOX_PORT")
                    .ok()
                    .and_then(|v| v.parse::<u16>().ok())
                    .filter(|&p| p > 0)
            })
            .unwrap_or(3000);

        let data_dir = cli
            .data_dir
            .clone()
            .or_else(|| std::env::var("DEVBOX_DATA_DIR").ok().map(PathBuf::from))
            .unwrap_or_else(default_global_data_dir);

        let static_dir = cli
            .static_dir
            .clone()
            .or_else(|| std::env::var("DEVBOX_STATIC_DIR").ok().map(PathBuf::from));

        let temp_ttl_secs = std::env::var("DEVBOX_TEMP_TTL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(3600);

        let env_no_open = std::env::var("DEVBOX_NO_OPEN")
            .ok()
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);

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
            open_browser: !(cli.no_open || env_no_open),
        }
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    pub fn base_url(&self) -> String {
        format!("http://{}:{}", self.host, self.port)
    }
}

pub fn default_global_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            if !local_app_data.is_empty() {
                return PathBuf::from(local_app_data).join("DevBox");
            }
        }
    }

    #[cfg(not(windows))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("devbox");
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join("devbox");
            }
        }
    }

    PathBuf::from("data")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_global_data_dir_resolves_non_empty_devbox_path() {
        let dir = default_global_data_dir();
        assert!(!dir.as_os_str().is_empty());
        let tail = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        assert!(tail == "devbox" || tail == "data");
    }

    #[test]
    fn cli_overrides_port_data_dir_and_open_browser() {
        let cli = CliOptions {
            port: Some(4123),
            no_open: true,
            data_dir: Some(PathBuf::from("custom-data")),
            static_dir: None,
            show_help: false,
            show_version: false,
        };
        let cfg = AppConfig::from_env_and_cli(&cli);
        assert_eq!(cfg.port, 4123);
        assert_eq!(cfg.data_dir, PathBuf::from("custom-data"));
        assert!(!cfg.open_browser);
        assert_eq!(cfg.base_url(), "http://127.0.0.1:4123");
    }
}
