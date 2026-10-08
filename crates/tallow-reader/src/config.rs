use std::fs;
use std::path::PathBuf;

use anyhow::Context;
use rand::Rng;

/// Daemon configuration. Token + port persisted to `~/.tallow/reader/`.
/// Token is a 64-char hex bearer token generated on first run (0600 perms).
#[derive(Debug, Clone)]
pub struct Config {
    pub data_dir: PathBuf,
    pub token: String,
    pub token_path: PathBuf,
    pub port_file: PathBuf,
    pub port: u16,
    pub bind_addr: String,
    pub pool_max_size: usize,
    pub pool_tor_instances: usize,
    pub extract_timeout_secs: u64,
}

impl Config {
    /// Load or create configuration on daemon startup.
    /// Generates a 64-char hex bearer token on first run and persists to disk.
    pub fn load_or_create() -> anyhow::Result<Self> {
        let data_dir = dirs::data_dir()
            .context("failed to determine user data directory")?
            .join("tallow")
            .join("reader");

        fs::create_dir_all(&data_dir).context("failed to create reader data directory")?;

        let token_path = data_dir.join("token");
        let port_file = data_dir.join("port");

        let token = if token_path.exists() {
            fs::read_to_string(&token_path)
                .context("failed to read token file")?
                .trim()
                .to_string()
        } else {
            let new_token = Self::generate_token();
            fs::write(&token_path, &new_token).context("failed to write token file")?;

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
            data_dir,
            token,
            token_path,
            port_file,
            port: 0,
            bind_addr: String::new(),
            pool_max_size: 4,
            pool_tor_instances: 1,
            extract_timeout_secs: 60,
        })
    }

    /// Generate a 64-character hex token from 32 random bytes.
    pub fn generate_token() -> String {
        let mut bytes = [0u8; 32];
        rand::rng().fill(&mut bytes);
        bytes.iter().map(|b| format!("{:02x}", b)).collect()
    }
}
