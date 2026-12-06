use crate::config::defaults::default_config;
use crate::config::schema::Config;
use crate::paths::{atomic_write, expand_tilde, AppPaths};
use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;

pub fn load_or_init(paths: &AppPaths) -> Result<Config> {
    let file = paths.config_file();
    if !file.exists() {
        let mut cfg = default_config();
        cfg.settings.sources_cache_dir = paths.default_sources_cache_dir().display().to_string();
        save(paths, &cfg)?;
        return Ok(cfg);
    }

    let raw = fs::read_to_string(&file)
        .with_context(|| format!("Failed to read config file {}", file.display()))?;
    let cfg: Config = serde_json::from_str(&raw)
        .with_context(|| format!("Invalid JSON in config file {}", file.display()))?;
    Ok(cfg)
}

pub fn save(paths: &AppPaths, config: &Config) -> Result<()> {
    let json = serde_json::to_string_pretty(config).context("Failed to serialize config")?;
    atomic_write(&paths.config_file(), format!("{json}\n").as_bytes())
}

pub fn resolve_sources_cache_dir(paths: &AppPaths, config: &Config) -> PathBuf {
    let raw = config.settings.sources_cache_dir.trim();
    if raw.is_empty() {
        paths.default_sources_cache_dir()
    } else {
        expand_tilde(raw)
    }
}
