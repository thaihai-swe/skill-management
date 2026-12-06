use crate::config::{AgentConfig, Config, PackagingMode, Scope};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AgentPresence {
    pub id: String,
    pub display_name: String,
    pub enabled: bool,
    pub detected: bool,
    pub global_dir: PathBuf,
    pub project_dir: PathBuf,
}

#[derive(Debug, Clone)]
pub struct DiscoveredDiskEntry {
    pub agent_id: String,
    pub scope: Scope,
    pub skill_name: String,
    pub path: PathBuf,
    pub is_symlink: bool,
    pub broken_symlink: bool,
    pub symlink_target: Option<PathBuf>,
}

pub fn detect_agents(config: &Config, project_root: &Path) -> BTreeMap<String, AgentPresence> {
    let mut map = BTreeMap::new();
    for (id, agent) in &config.agents {
        let global_dir = agent.target_dir(&Scope::Global);
        let project_dir = agent.target_dir(&Scope::Project(project_root.to_path_buf()));
        let detected = agent.detect_presence(project_root);
        map.insert(
            id.clone(),
            AgentPresence {
                id: id.clone(),
                display_name: agent.display_name.clone(),
                enabled: agent.enabled,
                detected,
                global_dir,
                project_dir,
            },
        );
    }
    map
}

pub fn scan_agent_directories(config: &Config, project_root: &Path) -> Vec<DiscoveredDiskEntry> {
    let mut entries = Vec::new();
    let scopes = [Scope::Global, Scope::Project(project_root.to_path_buf())];

    for (agent_id, agent) in &config.agents {
        for scope in &scopes {
            let dir = agent.target_dir(scope);
            if !dir.is_dir() {
                continue;
            }
            let Ok(read_dir) = fs::read_dir(&dir) else {
                continue;
            };
            for item in read_dir.flatten() {
                let path = item.path();
                if let Some(entry) = inspect_entry(agent_id, agent, scope, &path) {
                    entries.push(entry);
                }
            }
        }
    }

    entries
}

fn inspect_entry(
    agent_id: &str,
    agent: &AgentConfig,
    scope: &Scope,
    path: &Path,
) -> Option<DiscoveredDiskEntry> {
    let file_name = path.file_name()?.to_str()?;
    if file_name.starts_with('.') {
        return None;
    }

    let sym_meta = fs::symlink_metadata(path).ok()?;
    let is_symlink = sym_meta.file_type().is_symlink();
    let symlink_target = if is_symlink {
        fs::read_link(path).ok()
    } else {
        None
    };
    let broken_symlink = is_symlink && !path.exists();

    let skill_name = match agent.packaging {
        PackagingMode::Directory => {
            if !broken_symlink && !path.is_dir() {
                return None;
            }
            if !broken_symlink && !path.join("SKILL.md").is_file() {
                return None;
            }
            file_name.to_string()
        }
        PackagingMode::File => {
            if !broken_symlink && !path.is_file() {
                return None;
            }
            extract_skill_name_from_template(&agent.target_file, file_name)?
        }
    };

    Some(DiscoveredDiskEntry {
        agent_id: agent_id.to_string(),
        scope: scope.clone(),
        skill_name,
        path: path.to_path_buf(),
        is_symlink,
        broken_symlink,
        symlink_target,
    })
}

fn extract_skill_name_from_template(template: &str, file_name: &str) -> Option<String> {
    if let Some((prefix, suffix)) = template.split_once("{skill_name}") {
        if file_name.starts_with(prefix) && file_name.ends_with(suffix) {
            let start = prefix.len();
            let end = file_name.len().saturating_sub(suffix.len());
            if start < end {
                return Some(file_name[start..end].to_string());
            }
        }
        None
    } else if file_name == template {
        Some(file_name.to_string())
    } else {
        None
    }
}

pub fn is_broken_link(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(meta) => meta.file_type().is_symlink() && !path.exists(),
        Err(_) => false,
    }
}

/// Infer project technology tags from marker files in `project_root`.
pub fn detect_project_tags(project_root: &Path) -> Vec<String> {
    let mut tags = Vec::new();
    if project_root.join("Cargo.toml").is_file() {
        tags.push("rust".to_string());
    }
    if project_root.join("package.json").is_file() {
        tags.push("javascript".to_string());
        tags.push("node".to_string());
        if project_root.join("tsconfig.json").is_file() {
            tags.push("typescript".to_string());
        }
    }
    if project_root.join("pyproject.toml").is_file()
        || project_root.join("requirements.txt").is_file()
    {
        tags.push("python".to_string());
    }
    if project_root.join("go.mod").is_file() {
        tags.push("go".to_string());
    }
    if project_root.join("Dockerfile").is_file()
        || project_root.join("docker-compose.yml").is_file()
    {
        tags.push("docker".to_string());
    }
    if project_root.join(".git").exists() {
        tags.push("git".to_string());
    }
    tags
}
