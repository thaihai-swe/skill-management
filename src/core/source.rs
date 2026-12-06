use crate::paths::{atomic_write, expand_tilde, AppPaths};
use anyhow::{bail, Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum SourceScope {
    Global,
    Project,
}

impl SourceScope {
    pub fn label(&self) -> &'static str {
        match self {
            SourceScope::Global => "Global",
            SourceScope::Project => "Project",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    LocalDir,
    LocalGit,
    RemoteGit,
}

impl SourceKind {
    pub fn label(&self) -> &'static str {
        match self {
            SourceKind::LocalDir => "Local Dir",
            SourceKind::LocalGit => "Local Git",
            SourceKind::RemoteGit => "Remote Git",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SourceEntry {
    pub alias: String,
    pub uri: String,
    pub kind: SourceKind,
    pub scope: SourceScope,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub local_path: PathBuf,
    #[serde(default)]
    pub last_synced: Option<DateTime<Utc>>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct SourceManifestFile {
    #[serde(default = "default_version")]
    version: u32,
    #[serde(default)]
    sources: Vec<SourceEntry>,
}

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone)]
pub struct SyncReport {
    pub alias: String,
    pub updated: bool,
    pub skipped: bool,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct SourceRegistry {
    pub sources: Vec<SourceEntry>,
}

impl SourceRegistry {
    pub fn load(paths: &AppPaths) -> Result<Self> {
        let mut sources = Vec::new();
        let global_file = paths.global_sources_file();
        if global_file.exists() {
            let mut global_entries = read_manifest(&global_file)?;
            for entry in &mut global_entries {
                entry.scope = SourceScope::Global;
            }
            sources.extend(global_entries);
        }

        let project_file = paths.project_sources_file();
        if project_file.exists() {
            let mut project_entries = read_manifest(&project_file)?;
            for entry in &mut project_entries {
                entry.scope = SourceScope::Project;
            }
            sources.extend(project_entries);
        }

        Ok(Self { sources })
    }

    pub fn save_scope(&self, paths: &AppPaths, scope: SourceScope) -> Result<()> {
        let filtered: Vec<SourceEntry> = self
            .sources
            .iter()
            .filter(|s| s.scope == scope)
            .cloned()
            .collect();
        let target = match scope {
            SourceScope::Global => paths.global_sources_file(),
            SourceScope::Project => paths.project_sources_file(),
        };
        if scope == SourceScope::Project && filtered.is_empty() && !target.exists() {
            return Ok(());
        }
        let doc = SourceManifestFile {
            version: 1,
            sources: filtered,
        };
        let json = serde_json::to_string_pretty(&doc).context("Failed to serialize sources")?;
        atomic_write(&target, format!("{json}\n").as_bytes())
    }

    pub fn get(&self, alias: &str) -> Option<&SourceEntry> {
        self.sources
            .iter()
            .find(|s| s.alias == alias && s.scope == SourceScope::Project)
            .or_else(|| self.sources.iter().find(|s| s.alias == alias))
    }

    pub fn add_source(
        &mut self,
        paths: &AppPaths,
        cache_dir: &Path,
        alias: &str,
        uri_or_path: &str,
        scope: SourceScope,
    ) -> Result<SourceEntry> {
        validate_alias(alias)?;
        let raw_uri = uri_or_path.trim();
        if raw_uri.is_empty() {
            bail!("Source path or URL cannot be empty");
        }

        if self
            .sources
            .iter()
            .any(|s| s.alias == alias && s.scope == scope)
        {
            bail!(
                "Source '{alias}' already exists in {} scope",
                scope.label()
            );
        }

        let entry = if is_remote_git_url(raw_uri) {
            let clone_dest = cache_dir.join(alias);
            if clone_dest.exists() {
                if clone_dest.join(".git").exists() {
                    git_pull_ff(&clone_dest)?;
                } else {
                    bail!(
                        "Cache directory {} already exists and is not a git repository",
                        clone_dest.display()
                    );
                }
            } else {
                if let Some(parent) = clone_dest.parent() {
                    fs::create_dir_all(parent).with_context(|| {
                        format!("Failed to create cache dir {}", parent.display())
                    })?;
                }
                git_clone(raw_uri, &clone_dest)?;
            }
            SourceEntry {
                alias: alias.to_string(),
                uri: raw_uri.to_string(),
                kind: SourceKind::RemoteGit,
                scope,
                enabled: true,
                local_path: clone_dest,
                last_synced: Some(Utc::now()),
            }
        } else {
            let expanded = expand_tilde(raw_uri);
            let resolved = if expanded.is_absolute() {
                expanded
            } else {
                paths.project_root.join(expanded)
            };
            if !resolved.exists() || !resolved.is_dir() {
                bail!("Directory does not exist: {}", resolved.display());
            }
            let canonical = fs::canonicalize(&resolved).unwrap_or(resolved);
            let kind = if canonical.join(".git").exists() {
                SourceKind::LocalGit
            } else {
                SourceKind::LocalDir
            };
            SourceEntry {
                alias: alias.to_string(),
                uri: canonical.display().to_string(),
                kind,
                scope,
                enabled: true,
                local_path: canonical,
                last_synced: None,
            }
        };

        self.sources.push(entry.clone());
        self.save_scope(paths, scope)?;
        Ok(entry)
    }

    pub fn remove_source(
        &mut self,
        paths: &AppPaths,
        cache_dir: &Path,
        alias: &str,
        scope: Option<SourceScope>,
    ) -> Result<SourceEntry> {
        let idx = match scope {
            Some(sc) => self
                .sources
                .iter()
                .position(|s| s.alias == alias && s.scope == sc),
            None => self
                .sources
                .iter()
                .position(|s| s.alias == alias && s.scope == SourceScope::Project)
                .or_else(|| self.sources.iter().position(|s| s.alias == alias)),
        }
        .with_context(|| format!("Source '{alias}' not found"))?;

        let removed = self.sources.remove(idx);
        self.save_scope(paths, removed.scope)?;

        if removed.kind == SourceKind::RemoteGit
            && removed.local_path.starts_with(cache_dir)
            && removed.local_path.exists()
        {
            let _ = fs::remove_dir_all(&removed.local_path);
        }

        Ok(removed)
    }

    pub fn set_enabled(&mut self, paths: &AppPaths, alias: &str, enabled: bool) -> Result<()> {
        let entry = self
            .sources
            .iter_mut()
            .find(|s| s.alias == alias)
            .with_context(|| format!("Source '{alias}' not found"))?;
        entry.enabled = enabled;
        let scope = entry.scope;
        self.save_scope(paths, scope)
    }

    pub fn sync_source(&mut self, paths: &AppPaths, alias: &str) -> Result<SyncReport> {
        let idx = self
            .sources
            .iter()
            .position(|s| s.alias == alias)
            .with_context(|| format!("Source '{alias}' not found"))?;

        let report = sync_entry(&mut self.sources[idx]);
        let scope = self.sources[idx].scope;
        self.save_scope(paths, scope)?;
        report
    }

    pub fn sync_all(&mut self, paths: &AppPaths) -> Vec<Result<SyncReport>> {
        let mut results = Vec::new();
        let mut touched_global = false;
        let mut touched_project = false;

        for entry in &mut self.sources {
            if !entry.enabled {
                continue;
            }
            let res = sync_entry(entry);
            if res.is_ok() {
                match entry.scope {
                    SourceScope::Global => touched_global = true,
                    SourceScope::Project => touched_project = true,
                }
            }
            results.push(res);
        }

        if touched_global {
            let _ = self.save_scope(paths, SourceScope::Global);
        }
        if touched_project {
            let _ = self.save_scope(paths, SourceScope::Project);
        }
        results
    }
}

fn sync_entry(entry: &mut SourceEntry) -> Result<SyncReport> {
    match entry.kind {
        SourceKind::LocalDir => Ok(SyncReport {
            alias: entry.alias.clone(),
            updated: false,
            skipped: true,
            message: "Local directory (live)".to_string(),
        }),
        SourceKind::LocalGit | SourceKind::RemoteGit => {
            if !entry.local_path.exists() {
                if entry.kind == SourceKind::RemoteGit {
                    git_clone(&entry.uri, &entry.local_path)?;
                    entry.last_synced = Some(Utc::now());
                    return Ok(SyncReport {
                        alias: entry.alias.clone(),
                        updated: true,
                        skipped: false,
                        message: "Re-cloned remote repository".to_string(),
                    });
                }
                bail!(
                    "Local git repository missing: {}",
                    entry.local_path.display()
                );
            }
            let changed = git_pull_ff(&entry.local_path)?;
            entry.last_synced = Some(Utc::now());
            Ok(SyncReport {
                alias: entry.alias.clone(),
                updated: changed,
                skipped: false,
                message: if changed {
                    "Updated from upstream".to_string()
                } else {
                    "Already up to date".to_string()
                },
            })
        }
    }
}

fn read_manifest(path: &Path) -> Result<Vec<SourceEntry>> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("Failed to read sources file {}", path.display()))?;
    let parsed: SourceManifestFile = serde_json::from_str(&raw)
        .with_context(|| format!("Invalid JSON in sources file {}", path.display()))?;
    Ok(parsed.sources)
}

pub fn validate_alias(alias: &str) -> Result<()> {
    let trimmed = alias.trim();
    if trimmed.is_empty() {
        bail!("Source alias cannot be empty");
    }
    if trimmed != alias {
        bail!("Source alias cannot contain leading/trailing whitespace");
    }
    if !alias
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        bail!("Source alias '{alias}' may only contain letters, numbers, '-', '_', and '.'");
    }
    Ok(())
}

pub fn is_remote_git_url(uri: &str) -> bool {
    let lower = uri.to_ascii_lowercase();
    lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("ssh://")
        || lower.starts_with("git://")
        || lower.starts_with("git@")
        || (lower.ends_with(".git") && !Path::new(uri).exists())
}

fn git_clone(uri: &str, dest: &Path) -> Result<()> {
    let output = Command::new("git")
        .args(["clone", "--depth", "1", uri])
        .arg(dest)
        .output()
        .with_context(|| format!("Failed to execute git clone for {uri}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("git clone failed for {uri}: {}", stderr.trim());
    }
    Ok(())
}

fn git_pull_ff(repo_dir: &Path) -> Result<bool> {
    let fetch = Command::new("git")
        .arg("-C")
        .arg(repo_dir)
        .args(["fetch", "--quiet"])
        .output()
        .with_context(|| format!("Failed to run git fetch in {}", repo_dir.display()))?;
    if !fetch.status.success() {
        let stderr = String::from_utf8_lossy(&fetch.stderr);
        bail!("git fetch failed: {}", stderr.trim());
    }

    let before_head = Command::new("git")
        .arg("-C")
        .arg(repo_dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .map(|o| o.stdout);

    let pull = Command::new("git")
        .arg("-C")
        .arg(repo_dir)
        .args(["pull", "--ff-only", "--quiet"])
        .output()
        .with_context(|| format!("Failed to run git pull in {}", repo_dir.display()))?;
    if !pull.status.success() {
        let stderr = String::from_utf8_lossy(&pull.stderr);
        bail!("git pull --ff-only failed: {}", stderr.trim());
    }

    let after_head = Command::new("git")
        .arg("-C")
        .arg(repo_dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .map(|o| o.stdout);

    Ok(before_head != after_head)
}
