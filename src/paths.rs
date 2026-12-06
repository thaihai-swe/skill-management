use anyhow::{Context, Result};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Resolved filesystem roots for `asm` configuration, cache, vault, backups, and active project.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub project_root: PathBuf,
}

impl AppPaths {
    /// Discover platform-standard XDG / Windows directories and the current working directory.
    pub fn discover() -> Result<Self> {
        let config_dir = resolve_config_dir()?;
        let cache_dir = resolve_cache_dir(&config_dir)?;
        let project_root = std::env::current_dir().context("Failed to read current working directory")?;
        Ok(Self {
            config_dir,
            cache_dir,
            project_root,
        })
    }

    /// Construct isolated paths for testing or custom roots.
    pub fn with_roots(config_dir: PathBuf, cache_dir: PathBuf, project_root: PathBuf) -> Self {
        Self {
            config_dir,
            cache_dir,
            project_root,
        }
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.json")
    }

    pub fn global_sources_file(&self) -> PathBuf {
        self.config_dir.join("sources.json")
    }

    pub fn project_sources_file(&self) -> PathBuf {
        self.project_root.join(".asm-sources.json")
    }

    pub fn global_manifest_file(&self) -> PathBuf {
        self.config_dir.join("deployments.json")
    }

    pub fn project_manifest_file(&self, project_root: &Path) -> PathBuf {
        project_root.join(".asm-project.json")
    }

    pub fn default_sources_cache_dir(&self) -> PathBuf {
        self.config_dir.join("sources")
    }

    pub fn global_vault_dir(&self) -> PathBuf {
        self.config_dir.join("vault")
    }

    pub fn project_vault_dir(&self, project_root: &Path) -> PathBuf {
        project_root.join(".asm").join("vault")
    }

    pub fn global_backup_dir(&self) -> PathBuf {
        self.config_dir.join("backups")
    }

    pub fn project_backup_dir(&self, project_root: &Path) -> PathBuf {
        project_root.join(".asm").join("backups")
    }
}

fn resolve_config_dir() -> Result<PathBuf> {
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                return Ok(PathBuf::from(xdg).join("asm"));
            }
        }
        let home = dirs::home_dir().context("Could not determine home directory")?;
        Ok(home.join(".config").join("asm"))
    }
    #[cfg(target_os = "windows")]
    {
        let base = dirs::config_dir().context("Could not determine %APPDATA% directory")?;
        Ok(base.join("asm"))
    }
}

fn resolve_cache_dir(config_dir: &Path) -> Result<PathBuf> {
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
            if !xdg.trim().is_empty() {
                return Ok(PathBuf::from(xdg).join("asm"));
            }
        }
        if let Some(home) = dirs::home_dir() {
            return Ok(home.join(".cache").join("asm"));
        }
        Ok(config_dir.join("cache"))
    }
    #[cfg(target_os = "windows")]
    {
        let base = dirs::cache_dir().unwrap_or_else(|| config_dir.to_path_buf());
        Ok(base.join("asm"))
    }
}

/// Expand leading `~/` or `~` to the current user's home directory.
pub fn expand_tilde(raw: &str) -> PathBuf {
    if raw == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from(raw));
    }
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(raw)
}

/// Shorten a path by replacing the home directory prefix with `~` for display.
pub fn shorten_home(path: &Path) -> String {
    if let Some(home) = dirs::home_dir() {
        if let Ok(stripped) = path.strip_prefix(&home) {
            if stripped.as_os_str().is_empty() {
                return "~".to_string();
            }
            return format!("~/{}", stripped.display());
        }
    }
    path.display().to_string()
}

/// Atomically write bytes to `target` using a sibling temporary file and rename.
pub fn atomic_write(target: &Path, data: &[u8]) -> Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create parent directory {}", parent.display()))?;
    }
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path = target.with_file_name(format!(".{file_name}.{pid}.{nanos}.tmp"));

    let write_res = (|| -> Result<()> {
        let mut f = fs::File::create(&tmp_path)
            .with_context(|| format!("Failed to create temp file {}", tmp_path.display()))?;
        f.write_all(data)
            .with_context(|| format!("Failed to write temp file {}", tmp_path.display()))?;
        f.sync_all()
            .with_context(|| format!("Failed to sync temp file {}", tmp_path.display()))?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, target) {
        #[cfg(target_os = "windows")]
        {
            if target.exists() {
                let _ = fs::remove_file(target);
                if fs::rename(&tmp_path, target).is_ok() {
                    return Ok(());
                }
            }
        }
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| format!("Failed to replace {}", target.display()));
    }

    Ok(())
}
