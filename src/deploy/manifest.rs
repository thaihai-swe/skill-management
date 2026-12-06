use crate::config::{DeploymentMode, PackagingMode, Scope};
use crate::paths::{atomic_write, AppPaths};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeploymentRecord {
    pub skill_id: String,
    pub skill_name: String,
    pub source_alias: String,
    pub source_dir: PathBuf,
    pub agent_id: String,
    pub scope: Scope,
    pub mode: DeploymentMode,
    pub packaging: PackagingMode,
    pub target_path: PathBuf,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault_path: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_hash: Option<String>,
    pub deployed_at: DateTime<Utc>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ManifestFile {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub deployments: Vec<DeploymentRecord>,
}

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone, Default)]
pub struct DeploymentStore {
    pub global: ManifestFile,
    pub project: ManifestFile,
    pub project_root: PathBuf,
}

impl DeploymentStore {
    pub fn load(paths: &AppPaths) -> Result<Self> {
        let global = read_manifest_or_default(&paths.global_manifest_file())?;
        let project = read_manifest_or_default(&paths.project_manifest_file(&paths.project_root))?;
        Ok(Self {
            global,
            project,
            project_root: paths.project_root.clone(),
        })
    }

    pub fn load_with_project(paths: &AppPaths, project_root: &Path) -> Result<Self> {
        let global = read_manifest_or_default(&paths.global_manifest_file())?;
        let project = read_manifest_or_default(&paths.project_manifest_file(project_root))?;
        Ok(Self {
            global,
            project,
            project_root: project_root.to_path_buf(),
        })
    }

    pub fn save_global(&self, paths: &AppPaths) -> Result<()> {
        write_manifest(&paths.global_manifest_file(), &self.global)
    }

    pub fn save_project(&self, paths: &AppPaths, project_root: &Path) -> Result<()> {
        let file = paths.project_manifest_file(project_root);
        if self.project.deployments.is_empty() && !file.exists() {
            return Ok(());
        }
        write_manifest(&file, &self.project)
    }

    pub fn all_records(&self) -> impl Iterator<Item = &DeploymentRecord> {
        self.global
            .deployments
            .iter()
            .chain(self.project.deployments.iter())
    }

    pub fn upsert(&mut self, record: DeploymentRecord) {
        let list = match &record.scope {
            Scope::Global => &mut self.global.deployments,
            Scope::Project(_) => &mut self.project.deployments,
        };
        if let Some(existing) = list
            .iter_mut()
            .find(|r| r.target_path == record.target_path || (r.skill_id == record.skill_id && r.agent_id == record.agent_id))
        {
            *existing = record;
        } else {
            list.push(record);
        }
    }

    pub fn records_for_skill(&self, skill_id: &str, skill_name: &str) -> Vec<&DeploymentRecord> {
        self.all_records()
            .filter(|r| r.skill_id == skill_id || r.skill_name == skill_name)
            .collect()
    }
}

pub fn read_manifest_or_default(path: &Path) -> Result<ManifestFile> {
    if !path.exists() {
        return Ok(ManifestFile {
            version: 1,
            deployments: Vec::new(),
        });
    }
    let raw = fs::read_to_string(path)
        .with_context(|| format!("Failed to read manifest {}", path.display()))?;
    let parsed: ManifestFile = serde_json::from_str(&raw)
        .with_context(|| format!("Invalid JSON in manifest {}", path.display()))?;
    Ok(parsed)
}

pub fn write_manifest(path: &Path, manifest: &ManifestFile) -> Result<()> {
    let json = serde_json::to_string_pretty(manifest).context("Failed to serialize manifest")?;
    atomic_write(path, format!("{json}\n").as_bytes())
}

pub fn vault_entry_path(
    paths: &AppPaths,
    scope: &Scope,
    agent_id: &str,
    skill_name: &str,
    target_path: &Path,
) -> PathBuf {
    let vault_root = match scope {
        Scope::Global => paths.global_vault_dir(),
        Scope::Project(root) => paths.project_vault_dir(root),
    };
    let leaf = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(skill_name);
    vault_root.join(agent_id).join(skill_name).join(leaf)
}
