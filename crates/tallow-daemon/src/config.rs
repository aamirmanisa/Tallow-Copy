use std::fs;
use std::path::PathBuf;

use anyhow::Context;
use rand::Rng;

#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: String,
    pub port: u16,
    pub token: String,
    pub data_dir: PathBuf,
    pub token_path: PathBuf,
    pub port_file: PathBuf,
    pub db_path: PathBuf,
    /// Optional override for the `tallow` binary used to execute
    /// `tallow_script` jobs (env `TALLOW_DAEMON_TALLOW_BIN`). When unset the
    /// executor discovers it next to the daemon binary or on PATH.
    pub tallow_bin: Option<PathBuf>,
    pub concurrency_limit: usize,
    pub retry_base_ms: u64,
    pub retry_max_ms: u64,
    pub retry_jitter_ms: u64,
    pub bandwidth_limit_bytes_per_sec: u64,
    pub bandwidth_schedule: Vec<(String, String, u64)>,
    pub watch_dirs: Vec<PathBuf>,
    pub debounce_delay_ms: u64,
    pub debounce_large_file_ms: u64,
    pub large_file_threshold_bytes: u64,
}

impl Config {
    /// Load or create configuration on daemon startup.
    /// Generates a 64-char hex bearer token on first run and persists to disk.
    pub fn load_or_create() -> anyhow::Result<Self> {
        let data_dir = dirs::data_dir()
            .context("failed to determine user data directory")?
            .join("tallow")
            .join("daemon");

        fs::create_dir_all(&data_dir)
            .context("failed to create daemon data directory")?;

        let db_path = data_dir.join("daemon.db");
        let token_path = data_dir.join("token");
        let port_file = data_dir.join("port");
        let token = if token_path.exists() {
            fs::read_to_string(&token_path)
                .context("failed to read token file")?
                .trim()
                .to_string()
        } else {
            let new_token = Self::generate_token();
            fs::write(&token_path, &new_token)
                .context("failed to write token file")?;

            // Restrict token file permissions on Unix
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = fs::metadata(&token_path)?.permissions();
                perms.set_mode(0o600);
                fs::set_permissions(&token_path, perms)?;
            }

            new_token
        };

        Ok(Self {
            port: 0, // OS assigns a random available port
            bind_addr: String::new(), // set after binding
            token,
            data_dir,
            token_path,
            port_file,
            db_path,
            tallow_bin: std::env::var("TALLOW_DAEMON_TALLOW_BIN")
                .ok()
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            concurrency_limit: 4,
            retry_base_ms: 1000,
            retry_max_ms: 60000,
            retry_jitter_ms: 500,
            bandwidth_limit_bytes_per_sec: 0,
            bandwidth_schedule: Vec::new(),
            watch_dirs: Vec::new(),
            debounce_delay_ms: 2000,
            debounce_large_file_ms: 10000,
            large_file_threshold_bytes: 10485760,
        })
    }

    /// Generate a 64-character hex token from 32 random bytes.
    pub fn generate_token() -> String {
        let mut bytes = [0u8; 32];
        rand::rng().fill(&mut bytes);
        bytes.iter().map(|b| format!("{:02x}", b)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_concurrency_limit_default() {
        let cfg = Config::load_or_create().expect("failed to load config");
        assert_eq!(cfg.concurrency_limit, 4, "default concurrency_limit should be 4");
    }

    #[test]
    fn test_retry_base_ms_default() {
        let cfg = Config::load_or_create().expect("failed to load config");
        assert_eq!(cfg.retry_base_ms, 1000, "default retry_base_ms should be 1000");
    }

    #[test]
    fn test_retry_max_ms_default() {
        let cfg = Config::load_or_create().expect("failed to load config");
        assert_eq!(cfg.retry_max_ms, 60000, "default retry_max_ms should be 60000");
    }

    #[test]
    fn test_retry_jitter_ms_default() {
        let cfg = Config::load_or_create().expect("failed to load config");
        assert_eq!(cfg.retry_jitter_ms, 500, "default retry_jitter_ms should be 500");
    }

    #[test]
    fn test_bandwidth_limit_default_is_zero() {
        let cfg = Config::load_or_create().expect("failed to load config");
        assert_eq!(
            cfg.bandwidth_limit_bytes_per_sec, 0,
            "default bandwidth_limit_bytes_per_sec should be 0 (unlimited)"
        );
    }

    #[test]
    fn test_bandwidth_schedule_default_is_empty() {
        let cfg = Config::load_or_create().expect("failed to load config");
        assert!(
            cfg.bandwidth_schedule.is_empty(),
            "default bandwidth_schedule should be empty"
        );
    }
}
