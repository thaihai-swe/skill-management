use crate::config::{DeploymentMode, PackagingMode};
use crate::deploy::formatter::format_skill_content;
use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkOutcome {
    Symlink,
    Junction,
    CopyFallback,
}

pub fn deploy_to_target(
    source_dir: &Path,
    target_path: &Path,
    mode: DeploymentMode,
    packaging: PackagingMode,
) -> Result<LinkOutcome> {
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create target directory {}", parent.display()))?;
    }

    let source_entry = match packaging {
        PackagingMode::Directory => source_dir.to_path_buf(),
        PackagingMode::File => source_dir.join("SKILL.md"),
    };

    if !source_entry.exists() {
        bail!("Source entry does not exist: {}", source_entry.display());
    }

    match mode {
        DeploymentMode::Symlink => create_link(&source_entry, target_path, packaging),
        DeploymentMode::Copy => {
            copy_entry(&source_entry, target_path, packaging)?;
            Ok(LinkOutcome::CopyFallback)
        }
    }
}

pub fn create_link(
    source: &Path,
    target: &Path,
    packaging: PackagingMode,
) -> Result<LinkOutcome> {
    #[cfg(unix)]
    {
        let _ = packaging;
        std::os::unix::fs::symlink(source, target).with_context(|| {
            format!(
                "Failed to create symlink {} -> {}",
                target.display(),
                source.display()
            )
        })?;
        Ok(LinkOutcome::Symlink)
    }

    #[cfg(windows)]
    {
        match packaging {
            PackagingMode::Directory => {
                if std::os::windows::fs::symlink_dir(source, target).is_ok() {
                    return Ok(LinkOutcome::Symlink);
                }
                if create_windows_junction(source, target).is_ok() {
                    return Ok(LinkOutcome::Junction);
                }
                copy_entry(source, target, packaging)?;
                Ok(LinkOutcome::CopyFallback)
            }
            PackagingMode::File => {
                if std::os::windows::fs::symlink_file(source, target).is_ok() {
                    return Ok(LinkOutcome::Symlink);
                }
                copy_entry(source, target, packaging)?;
                Ok(LinkOutcome::CopyFallback)
            }
        }
    }
}

#[cfg(windows)]
fn create_windows_junction(source: &Path, target: &Path) -> Result<()> {
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(target)
        .arg(source)
        .output()
        .context("Failed to execute mklink /J")?;
    if !status.status.success() {
        bail!("mklink /J failed");
    }
    Ok(())
}

pub fn copy_entry(source: &Path, target: &Path, packaging: PackagingMode) -> Result<()> {
    match packaging {
        PackagingMode::File => {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let raw = fs::read_to_string(source).with_context(|| {
                format!("Failed to read {} for copy", source.display())
            })?;
            let formatted = format_skill_content(&raw, target);
            fs::write(target, formatted).with_context(|| {
                format!("Failed to write {} to {}", source.display(), target.display())
            })?;
            Ok(())
        }
        PackagingMode::Directory => copy_dir_recursive(source, target),
    }
}

pub fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)
        .with_context(|| format!("Failed to create destination directory {}", dst.display()))?;

    for entry in WalkDir::new(src).into_iter().filter_entry(|e| {
        e.path()
            .file_name()
            .and_then(|n| n.to_str())
            .is_none_or(|name| name != ".git")
    }) {
        let entry = entry?;
        let rel = entry.path().strip_prefix(src).unwrap_or(entry.path());
        if rel.as_os_str().is_empty() {
            continue;
        }
        let dest_path = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&dest_path)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = dest_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &dest_path)?;
        }
    }

    Ok(())
}

pub fn remove_target_entry(path: &Path) -> Result<()> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(());
    };

    if meta.file_type().is_symlink() {
        #[cfg(unix)]
        {
            fs::remove_file(path)
                .with_context(|| format!("Failed to unlink symlink {}", path.display()))?;
        }
        #[cfg(windows)]
        {
            if meta.is_dir() {
                fs::remove_dir(path)
                    .or_else(|_| fs::remove_file(path))
                    .with_context(|| format!("Failed to remove link {}", path.display()))?;
            } else {
                fs::remove_file(path)
                    .with_context(|| format!("Failed to remove symlink {}", path.display()))?;
            }
        }
        return Ok(());
    }

    if meta.is_dir() {
        fs::remove_dir_all(path)
            .with_context(|| format!("Failed to remove directory {}", path.display()))?;
    } else {
        fs::remove_file(path)
            .with_context(|| format!("Failed to remove file {}", path.display()))?;
    }
    Ok(())
}

pub fn move_entry(src: &Path, dst: &Path) -> Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create parent {}", parent.display()))?;
    }
    if dst.exists() || fs::symlink_metadata(dst).is_ok() {
        remove_target_entry(dst)?;
    }

    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }

    let meta = fs::symlink_metadata(src)
        .with_context(|| format!("Source entry missing during move: {}", src.display()))?;
    if meta.is_dir() {
        copy_dir_recursive(src, dst)?;
    } else {
        fs::copy(src, dst)?;
    }
    remove_target_entry(src)?;
    Ok(())
}

pub fn path_occupied(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

pub fn is_symlink_pointing_to(path: &Path, expected_source: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if !meta.file_type().is_symlink() {
        return false;
    }
    let Ok(link_target) = fs::read_link(path) else {
        return false;
    };
    let resolved_link = if link_target.is_absolute() {
        link_target
    } else if let Some(parent) = path.parent() {
        parent.join(link_target)
    } else {
        link_target
    };
    match (fs::canonicalize(&resolved_link), fs::canonicalize(expected_source)) {
        (Ok(a), Ok(b)) => a == b,
        _ => resolved_link == expected_source,
    }
}

pub fn backup_existing(existing: &Path, backup_root: &Path, agent_id: &str) -> Result<PathBuf> {
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    let name = existing
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("backup");
    let dest = backup_root.join(format!("{stamp}_{agent_id}_{name}"));
    move_entry(existing, &dest)?;
    Ok(dest)
}

/// Deterministic FNV-1a 64-bit fingerprint of a skill directory (or single file) for drift detection.
pub fn compute_fingerprint(path: &Path) -> Result<String> {
    let mut hash: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;

    let mut feed = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= b as u64;
            hash = hash.wrapping_mul(prime);
        }
    };

    if path.is_file() {
        let data = fs::read(path)?;
        feed(&data);
        return Ok(format!("{hash:016x}"));
    }

    let mut files: Vec<PathBuf> = WalkDir::new(path)
        .into_iter()
        .filter_entry(|e| {
            e.path()
                .file_name()
                .and_then(|n| n.to_str())
                .is_none_or(|name| name != ".git")
        })
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| e.path().to_path_buf())
        .collect();
    files.sort();

    for file in files {
        let rel = file.strip_prefix(path).unwrap_or(&file);
        feed(rel.to_string_lossy().as_bytes());
        feed(&[0]);
        if let Ok(data) = fs::read(&file) {
            feed(&data);
        }
        feed(&[0xff]);
    }

    Ok(format!("{hash:016x}"))
}
