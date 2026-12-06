use crate::paths::expand_tilde;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub agents: BTreeMap<String, AgentConfig>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub profiles: BTreeMap<String, SkillProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct SkillProfile {
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<DeploymentMode>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<String>,
}

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Settings {
    #[serde(default)]
    pub default_deployment_mode: DeploymentMode,
    #[serde(default = "default_true")]
    pub confirm_destructive_actions: bool,
    #[serde(default = "default_sources_cache_dir")]
    pub sources_cache_dir: String,
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_true() -> bool {
    true
}

fn default_sources_cache_dir() -> String {
    "~/.config/asm/sources".to_string()
}

fn default_theme() -> String {
    "default".to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_deployment_mode: DeploymentMode::Symlink,
            confirm_destructive_actions: true,
            sources_cache_dir: default_sources_cache_dir(),
            theme: default_theme(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "lowercase")]
pub enum DeploymentMode {
    #[default]
    Symlink,
    Copy,
}

impl fmt::Display for DeploymentMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeploymentMode::Symlink => write!(f, "Symlink"),
            DeploymentMode::Copy => write!(f, "Copy"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "lowercase")]
pub enum PackagingMode {
    #[default]
    Directory,
    File,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(tag = "type", content = "path", rename_all = "snake_case")]
pub enum Scope {
    Global,
    Project(PathBuf),
}

impl Scope {
    pub fn label(&self) -> &'static str {
        match self {
            Scope::Global => "Global",
            Scope::Project(_) => "Project",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentConfig {
    pub display_name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub global_dir: String,
    pub project_dir: String,
    #[serde(default)]
    pub packaging: PackagingMode,
    #[serde(default = "default_target_file")]
    pub target_file: String,
}

fn default_target_file() -> String {
    "SKILL.md".to_string()
}

impl AgentConfig {
    pub fn target_dir(&self, scope: &Scope) -> PathBuf {
        match scope {
            Scope::Global => expand_tilde(&self.global_dir),
            Scope::Project(root) => root.join(&self.project_dir),
        }
    }

    pub fn skill_target_path(&self, scope: &Scope, skill_name: &str) -> PathBuf {
        let base = self.target_dir(scope);
        match self.packaging {
            PackagingMode::Directory => base.join(skill_name),
            PackagingMode::File => {
                let filename = self.target_file.replace("{skill_name}", skill_name);
                base.join(filename)
            }
        }
    }

    pub fn detect_presence(&self, project_root: &Path) -> bool {
        let global = expand_tilde(&self.global_dir);
        let project = project_root.join(&self.project_dir);
        global.exists()
            || global.parent().is_some_and(|p| p.exists())
            || project.exists()
            || project.parent().is_some_and(|p| p != project_root && p.exists())
    }
}
