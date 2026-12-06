use crate::config::{Config, DeploymentMode, PackagingMode, Scope};
use crate::core::{is_broken_link, scan_agent_directories, Catalog, DiscoveredDiskEntry, Skill};
use crate::deploy::fs_ops::{
    backup_existing, compute_fingerprint, deploy_to_target, is_symlink_pointing_to, move_entry,
    path_occupied, remove_target_entry, LinkOutcome,
};
use crate::deploy::manifest::{vault_entry_path, DeploymentRecord, DeploymentStore};
use crate::paths::AppPaths;
use anyhow::{bail, Context, Result};
use chrono::Utc;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    Ask,
    Abort,
    BackupAndOverwrite,
    Skip,
}

#[derive(Debug, Clone)]
pub struct UnmanagedConflict {
    pub skill_id: String,
    pub agent_id: String,
    pub scope: Scope,
    pub target_path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct DeployReport {
    pub deployed: Vec<DeploymentRecord>,
    pub skipped: Vec<PathBuf>,
    pub backups: Vec<PathBuf>,
    pub conflicts: Vec<UnmanagedConflict>,
}

impl DeployReport {
    pub fn empty() -> Self {
        Self {
            deployed: Vec::new(),
            skipped: Vec::new(),
            backups: Vec::new(),
            conflicts: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillStatusSummary {
    pub global_enabled: usize,
    pub global_disabled: usize,
    pub project_enabled: usize,
    pub project_disabled: usize,
    pub broken_links: usize,
    pub primary_mode: Option<DeploymentMode>,
}

impl SkillStatusSummary {
    pub fn is_unused(&self) -> bool {
        self.global_enabled == 0
            && self.global_disabled == 0
            && self.project_enabled == 0
            && self.project_disabled == 0
    }

    pub fn is_deployed_global(&self) -> bool {
        self.global_enabled > 0
    }

    pub fn is_deployed_project(&self) -> bool {
        self.project_enabled > 0
    }

    pub fn is_disabled_only(&self) -> bool {
        self.global_enabled == 0
            && self.project_enabled == 0
            && (self.global_disabled > 0 || self.project_disabled > 0)
    }

    pub fn scope_label(&self) -> String {
        if self.broken_links > 0 {
            return "[!] Broken".to_string();
        }
        match (
            self.global_enabled > 0,
            self.project_enabled > 0,
            self.global_disabled + self.project_disabled > 0,
        ) {
            (true, true, _) => "Both".to_string(),
            (true, false, _) => "Global".to_string(),
            (false, true, _) => "Project".to_string(),
            (false, false, true) => "Disabled".to_string(),
            (false, false, false) => "--".to_string(),
        }
    }

    pub fn mode_label(&self) -> String {
        match self.primary_mode {
            Some(m) => format!("[{m}]"),
            None => "--".to_string(),
        }
    }
}

pub fn summarize_skill_status(skill: &Skill, store: &DeploymentStore) -> SkillStatusSummary {
    let mut summary = SkillStatusSummary {
        global_enabled: 0,
        global_disabled: 0,
        project_enabled: 0,
        project_disabled: 0,
        broken_links: 0,
        primary_mode: None,
    };

    for rec in store.all_records() {
        if rec.skill_id != skill.qualified_id && rec.skill_name != skill.name {
            continue;
        }
        if summary.primary_mode.is_none() || rec.enabled {
            summary.primary_mode = Some(rec.mode);
        }
        if rec.enabled && rec.mode == DeploymentMode::Symlink && is_broken_link(&rec.target_path) {
            summary.broken_links += 1;
        }
        match &rec.scope {
            Scope::Global => {
                if rec.enabled {
                    summary.global_enabled += 1;
                } else {
                    summary.global_disabled += 1;
                }
            }
            Scope::Project(_) => {
                if rec.enabled {
                    summary.project_enabled += 1;
                } else {
                    summary.project_disabled += 1;
                }
            }
        }
    }

    summary
}

pub fn preflight_conflicts(
    skills: &[&Skill],
    config: &Config,
    store: &DeploymentStore,
    scope: &Scope,
    agent_ids: &[String],
) -> Vec<UnmanagedConflict> {
    let mut conflicts = Vec::new();
    for skill in skills {
        for agent_id in agent_ids {
            let Some(agent) = config.agents.get(agent_id) else {
                continue;
            };
            let target_path = agent.skill_target_path(scope, &skill.name);
            if path_occupied(&target_path)
                && !is_managed_target(store, &target_path, &skill.dir_path, agent.packaging)
            {
                conflicts.push(UnmanagedConflict {
                    skill_id: skill.qualified_id.clone(),
                    agent_id: agent_id.clone(),
                    scope: scope.clone(),
                    target_path,
                });
            }
        }
    }
    conflicts
}

fn is_managed_target(
    store: &DeploymentStore,
    target_path: &Path,
    skill_dir: &Path,
    packaging: PackagingMode,
) -> bool {
    if store.all_records().any(|r| r.target_path == target_path) {
        return true;
    }
    let expected_src = match packaging {
        PackagingMode::Directory => skill_dir.to_path_buf(),
        PackagingMode::File => skill_dir.join("SKILL.md"),
    };
    is_symlink_pointing_to(target_path, &expected_src)
}

#[allow(clippy::too_many_arguments)]
pub fn deploy_skills(
    paths: &AppPaths,
    config: &Config,
    store: &mut DeploymentStore,
    skills: &[&Skill],
    mode: DeploymentMode,
    scope: &Scope,
    agent_ids: &[String],
    conflict_policy: ConflictPolicy,
) -> Result<DeployReport> {
    if agent_ids.is_empty() {
        bail!("No target agents selected");
    }

    if conflict_policy == ConflictPolicy::Ask || conflict_policy == ConflictPolicy::Abort {
        let conflicts = preflight_conflicts(skills, config, store, scope, agent_ids);
        if !conflicts.is_empty() {
            if conflict_policy == ConflictPolicy::Abort {
                let first = &conflicts[0].target_path;
                bail!("Aborted: unmanaged target already exists at {}", first.display());
            }
            return Ok(DeployReport {
                deployed: Vec::new(),
                skipped: Vec::new(),
                backups: Vec::new(),
                conflicts,
            });
        }
    }

    let mut report = DeployReport::empty();
    let backup_root = match scope {
        Scope::Global => paths.global_backup_dir(),
        Scope::Project(root) => paths.project_backup_dir(root),
    };

    for skill in skills {
        for agent_id in agent_ids {
            let agent = config
                .agents
                .get(agent_id)
                .with_context(|| format!("Unknown agent '{agent_id}' in config.json"))?;

            let target_path = agent.skill_target_path(scope, &skill.name);
            let managed = is_managed_target(store, &target_path, &skill.dir_path, agent.packaging);

            if path_occupied(&target_path) {
                if managed {
                    remove_target_entry(&target_path)?;
                } else {
                    match conflict_policy {
                        ConflictPolicy::Skip => {
                            report.skipped.push(target_path);
                            continue;
                        }
                        ConflictPolicy::BackupAndOverwrite => {
                            let backup_dest = backup_existing(&target_path, &backup_root, agent_id)?;
                            report.backups.push(backup_dest);
                        }
                        ConflictPolicy::Abort => {
                            bail!(
                                "Aborted: unmanaged file exists at {}",
                                target_path.display()
                            );
                        }
                        ConflictPolicy::Ask => {
                            report.conflicts.push(UnmanagedConflict {
                                skill_id: skill.qualified_id.clone(),
                                agent_id: agent_id.clone(),
                                scope: scope.clone(),
                                target_path,
                            });
                            continue;
                        }
                    }
                }
            }

            let outcome = deploy_to_target(&skill.dir_path, &target_path, mode, agent.packaging)?;
            let effective_mode = match outcome {
                LinkOutcome::CopyFallback => DeploymentMode::Copy,
                LinkOutcome::Symlink | LinkOutcome::Junction => mode,
            };

            let source_hash = compute_fingerprint(&skill.dir_path).ok();
            let record = DeploymentRecord {
                skill_id: skill.qualified_id.clone(),
                skill_name: skill.name.clone(),
                source_alias: skill.source_alias.clone(),
                source_dir: skill.dir_path.clone(),
                agent_id: agent_id.clone(),
                scope: scope.clone(),
                mode: effective_mode,
                packaging: agent.packaging,
                target_path,
                enabled: true,
                vault_path: None,
                source_hash,
                deployed_at: Utc::now(),
            };

            store.upsert(record.clone());
            report.deployed.push(record);
        }
    }

    save_scope_manifest(paths, store, scope)?;
    Ok(report)
}

pub fn toggle_skill(
    paths: &AppPaths,
    store: &mut DeploymentStore,
    skill_id: &str,
    skill_name: &str,
    scope_filter: Option<&Scope>,
    force_enable: Option<bool>,
) -> Result<(bool, usize)> {
    let any_enabled = store
        .all_records()
        .filter(|r| matches_record(r, skill_id, skill_name, scope_filter))
        .any(|r| r.enabled);

    let target_enable = force_enable.unwrap_or(!any_enabled);
    let mut changed = 0usize;
    let mut touched_global = false;
    let mut touched_projects: Vec<PathBuf> = Vec::new();

    for rec in store
        .global
        .deployments
        .iter_mut()
        .chain(store.project.deployments.iter_mut())
    {
        if !matches_record(rec, skill_id, skill_name, scope_filter) {
            continue;
        }
        if rec.enabled == target_enable {
            continue;
        }

        if target_enable {
            enable_record(rec)?;
        } else {
            disable_record(paths, rec)?;
        }

        changed += 1;
        match &rec.scope {
            Scope::Global => touched_global = true,
            Scope::Project(root) => {
                if !touched_projects.contains(root) {
                    touched_projects.push(root.clone());
                }
            }
        }
    }

    if changed == 0 {
        bail!("No matching deployments found for '{skill_name}' to toggle");
    }

    if touched_global {
        store.save_global(paths)?;
    }
    for root in touched_projects {
        store.save_project(paths, &root)?;
    }

    Ok((target_enable, changed))
}

fn matches_record(
    rec: &DeploymentRecord,
    skill_id: &str,
    skill_name: &str,
    scope_filter: Option<&Scope>,
) -> bool {
    let id_match = rec.skill_id == skill_id || rec.skill_name == skill_name;
    let scope_match = match scope_filter {
        None => true,
        Some(Scope::Global) => matches!(rec.scope, Scope::Global),
        Some(Scope::Project(p)) => matches!(&rec.scope, Scope::Project(rp) if rp == p),
    };
    id_match && scope_match
}

fn disable_record(paths: &AppPaths, rec: &mut DeploymentRecord) -> Result<()> {
    match rec.mode {
        DeploymentMode::Symlink => {
            remove_target_entry(&rec.target_path)?;
            rec.enabled = false;
        }
        DeploymentMode::Copy => {
            let vault = vault_entry_path(
                paths,
                &rec.scope,
                &rec.agent_id,
                &rec.skill_name,
                &rec.target_path,
            );
            if path_occupied(&rec.target_path) {
                move_entry(&rec.target_path, &vault)?;
                rec.vault_path = Some(vault);
            }
            rec.enabled = false;
        }
    }
    Ok(())
}

fn enable_record(rec: &mut DeploymentRecord) -> Result<()> {
    match rec.mode {
        DeploymentMode::Symlink => {
            if path_occupied(&rec.target_path) {
                remove_target_entry(&rec.target_path)?;
            }
            deploy_to_target(
                &rec.source_dir,
                &rec.target_path,
                DeploymentMode::Symlink,
                rec.packaging,
            )?;
            rec.enabled = true;
        }
        DeploymentMode::Copy => {
            if let Some(vault) = rec.vault_path.clone() {
                if path_occupied(&vault) {
                    move_entry(&vault, &rec.target_path)?;
                } else if rec.source_dir.exists() {
                    deploy_to_target(
                        &rec.source_dir,
                        &rec.target_path,
                        DeploymentMode::Copy,
                        rec.packaging,
                    )?;
                } else {
                    bail!(
                        "Cannot re-enable '{}': vault entry and source directory are both missing",
                        rec.skill_name
                    );
                }
            } else {
                deploy_to_target(
                    &rec.source_dir,
                    &rec.target_path,
                    DeploymentMode::Copy,
                    rec.packaging,
                )?;
            }
            rec.vault_path = None;
            rec.enabled = true;
        }
    }
    Ok(())
}

pub fn remove_skill(
    paths: &AppPaths,
    store: &mut DeploymentStore,
    skill_id: &str,
    skill_name: &str,
    scope_filter: Option<&Scope>,
    agent_filter: Option<&[String]>,
) -> Result<usize> {
    let mut removed = 0usize;

    let should_remove = |rec: &DeploymentRecord| -> bool {
        if !matches_record(rec, skill_id, skill_name, scope_filter) {
            return false;
        }
        match agent_filter {
            Some(ids) if !ids.is_empty() => ids.contains(&rec.agent_id),
            _ => true,
        }
    };

    let mut i = 0;
    let mut touched_global = false;
    while i < store.global.deployments.len() {
        if should_remove(&store.global.deployments[i]) {
            let rec = store.global.deployments.remove(i);
            cleanup_record_files(&rec)?;
            removed += 1;
            touched_global = true;
        } else {
            i += 1;
        }
    }

    let mut j = 0;
    let mut touched_project = false;
    while j < store.project.deployments.len() {
        if should_remove(&store.project.deployments[j]) {
            let rec = store.project.deployments.remove(j);
            cleanup_record_files(&rec)?;
            removed += 1;
            touched_project = true;
        } else {
            j += 1;
        }
    }

    if touched_global {
        store.save_global(paths)?;
    }
    if touched_project {
        let project_root = store.project_root.clone();
        store.save_project(paths, &project_root)?;
    }

    Ok(removed)
}

fn cleanup_record_files(rec: &DeploymentRecord) -> Result<()> {
    if path_occupied(&rec.target_path) {
        remove_target_entry(&rec.target_path)?;
    }
    if let Some(vault) = &rec.vault_path {
        if path_occupied(vault) {
            remove_target_entry(vault)?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn migrate_skill(
    paths: &AppPaths,
    config: &Config,
    store: &mut DeploymentStore,
    catalog: &Catalog,
    skill_id: &str,
    skill_name: &str,
    from_scope: &Scope,
    to_scope: &Scope,
    conflict_policy: ConflictPolicy,
) -> Result<DeployReport> {
    if from_scope == to_scope {
        bail!("Source and destination scopes are identical");
    }

    let source_records: Vec<DeploymentRecord> = store
        .all_records()
        .filter(|r| matches_record(r, skill_id, skill_name, Some(from_scope)))
        .cloned()
        .collect();

    if source_records.is_empty() {
        bail!(
            "No existing {} deployments found for '{skill_name}'",
            from_scope.label()
        );
    }

    let mut target_store = match to_scope {
        Scope::Project(dest_root) if *dest_root != store.project_root => {
            DeploymentStore::load_with_project(paths, dest_root)?
        }
        _ => store.clone(),
    };

    let skill_opt = catalog.resolve(skill_id).or_else(|_| catalog.resolve(skill_name)).ok();
    let mode = source_records[0].mode;
    let agent_ids: Vec<String> = source_records.iter().map(|r| r.agent_id.clone()).collect();

    let report = if let Some(skill) = skill_opt {
        deploy_skills(
            paths,
            config,
            &mut target_store,
            &[skill],
            mode,
            to_scope,
            &agent_ids,
            conflict_policy,
        )?
    } else {
        let first = &source_records[0];
        if !first.source_dir.exists() {
            bail!(
                "Cannot migrate '{skill_name}': source directory {} is missing",
                first.source_dir.display()
            );
        }
        let synthetic = Skill {
            name: first.skill_name.clone(),
            qualified_id: first.skill_id.clone(),
            display_name: first.skill_name.clone(),
            source_alias: first.source_alias.clone(),
            source_scope: crate::core::SourceScope::Global,
            metadata: Default::default(),
            dir_path: first.source_dir.clone(),
            skill_md_path: first.source_dir.join("SKILL.md"),
            raw_content: String::new(),
            body_content: String::new(),
        };
        deploy_skills(
            paths,
            config,
            &mut target_store,
            &[&synthetic],
            mode,
            to_scope,
            &agent_ids,
            conflict_policy,
        )?
    };

    if matches!(to_scope, Scope::Global) || matches!(to_scope, Scope::Project(p) if *p == store.project_root) {
        *store = target_store;
    }

    Ok(report)
}

#[derive(Debug, Clone)]
pub struct BrokenLinkIssue {
    pub skill_id: Option<String>,
    pub skill_name: String,
    pub agent_id: String,
    pub scope: Scope,
    pub target_path: PathBuf,
    pub can_repoint: bool,
}

pub fn find_broken_links(
    config: &Config,
    store: &DeploymentStore,
    catalog: &Catalog,
    project_root: &Path,
) -> Vec<BrokenLinkIssue> {
    let mut issues = Vec::new();

    for rec in store.all_records() {
        if rec.enabled && rec.mode == DeploymentMode::Symlink && is_broken_link(&rec.target_path) {
            let can_repoint = catalog
                .resolve(&rec.skill_id)
                .or_else(|_| catalog.resolve(&rec.skill_name))
                .is_ok();
            issues.push(BrokenLinkIssue {
                skill_id: Some(rec.skill_id.clone()),
                skill_name: rec.skill_name.clone(),
                agent_id: rec.agent_id.clone(),
                scope: rec.scope.clone(),
                target_path: rec.target_path.clone(),
                can_repoint,
            });
        }
    }

    for disk in scan_agent_directories(config, project_root) {
        if disk.broken_symlink && !issues.iter().any(|i| i.target_path == disk.path) {
            let can_repoint = catalog.resolve(&disk.skill_name).is_ok();
            issues.push(BrokenLinkIssue {
                skill_id: None,
                skill_name: disk.skill_name,
                agent_id: disk.agent_id,
                scope: disk.scope,
                target_path: disk.path,
                can_repoint,
            });
        }
    }

    issues
}

pub fn heal_broken_links(
    paths: &AppPaths,
    config: &Config,
    store: &mut DeploymentStore,
    catalog: &Catalog,
) -> Result<(usize, usize)> {
    let project_root = store.project_root.clone();
    let issues = find_broken_links(config, store, catalog, &project_root);
    let mut repointed = 0usize;
    let mut cleaned = 0usize;
    let mut touched_global = false;
    let mut touched_project = false;

    for issue in issues {
        remove_target_entry(&issue.target_path)?;

        let matched_skill = issue
            .skill_id
            .as_deref()
            .and_then(|id| catalog.resolve(id).ok())
            .or_else(|| catalog.resolve(&issue.skill_name).ok());

        if let Some(skill) = matched_skill {
            let packaging = config
                .agents
                .get(&issue.agent_id)
                .map(|a| a.packaging)
                .unwrap_or(PackagingMode::Directory);

            deploy_to_target(
                &skill.dir_path,
                &issue.target_path,
                DeploymentMode::Symlink,
                packaging,
            )?;

            if let Some(rec) = store
                .global
                .deployments
                .iter_mut()
                .chain(store.project.deployments.iter_mut())
                .find(|r| r.target_path == issue.target_path)
            {
                rec.source_dir = skill.dir_path.clone();
                rec.skill_id = skill.qualified_id.clone();
                rec.deployed_at = Utc::now();
            }
            repointed += 1;
        } else {
            store
                .global
                .deployments
                .retain(|r| r.target_path != issue.target_path);
            store
                .project
                .deployments
                .retain(|r| r.target_path != issue.target_path);
            cleaned += 1;
        }

        match issue.scope {
            Scope::Global => touched_global = true,
            Scope::Project(_) => touched_project = true,
        }
    }

    if touched_global {
        store.save_global(paths)?;
    }
    if touched_project {
        store.save_project(paths, &project_root)?;
    }

    Ok((repointed, cleaned))
}

fn save_scope_manifest(paths: &AppPaths, store: &DeploymentStore, scope: &Scope) -> Result<()> {
    match scope {
        Scope::Global => store.save_global(paths),
        Scope::Project(root) => store.save_project(paths, root),
    }
}

#[derive(Debug, Clone)]
pub struct CopyDrift {
    pub skill_id: String,
    pub skill_name: String,
    pub agent_id: String,
    pub scope: Scope,
    pub target_path: PathBuf,
    pub source_dir: PathBuf,
}

/// Detect `Copy`-mode deployments whose upstream source directory has changed since deployment.
pub fn find_drifted_copies(store: &DeploymentStore) -> Vec<CopyDrift> {
    let mut drifted = Vec::new();
    for rec in store.all_records() {
        if !rec.enabled || rec.mode != DeploymentMode::Copy {
            continue;
        }
        let Some(recorded_hash) = &rec.source_hash else {
            continue;
        };
        if !rec.source_dir.exists() {
            continue;
        }
        if let Ok(current_hash) = compute_fingerprint(&rec.source_dir) {
            if &current_hash != recorded_hash {
                drifted.push(CopyDrift {
                    skill_id: rec.skill_id.clone(),
                    skill_name: rec.skill_name.clone(),
                    agent_id: rec.agent_id.clone(),
                    scope: rec.scope.clone(),
                    target_path: rec.target_path.clone(),
                    source_dir: rec.source_dir.clone(),
                });
            }
        }
    }
    drifted
}

/// Re-copy drifted `Copy`-mode deployments from their upstream source directories.
pub fn sync_drifted_copies(
    paths: &AppPaths,
    store: &mut DeploymentStore,
    skill_filter: Option<&str>,
) -> Result<usize> {
    let mut synced = 0usize;
    let mut touched_global = false;
    let mut touched_project = false;

    for rec in store
        .global
        .deployments
        .iter_mut()
        .chain(store.project.deployments.iter_mut())
    {
        if !rec.enabled || rec.mode != DeploymentMode::Copy {
            continue;
        }
        if let Some(filter) = skill_filter {
            if rec.skill_id != filter && rec.skill_name != filter {
                continue;
            }
        }
        let Some(recorded_hash) = &rec.source_hash else {
            continue;
        };
        if !rec.source_dir.exists() {
            continue;
        }
        let current_hash = compute_fingerprint(&rec.source_dir)?;
        if &current_hash != recorded_hash {
            if path_occupied(&rec.target_path) {
                remove_target_entry(&rec.target_path)?;
            }
            deploy_to_target(
                &rec.source_dir,
                &rec.target_path,
                DeploymentMode::Copy,
                rec.packaging,
            )?;
            rec.source_hash = Some(current_hash);
            rec.deployed_at = Utc::now();
            synced += 1;
            match rec.scope {
                Scope::Global => touched_global = true,
                Scope::Project(_) => touched_project = true,
            }
        }
    }

    if touched_global {
        store.save_global(paths)?;
    }
    if touched_project {
        let root = store.project_root.clone();
        store.save_project(paths, &root)?;
    }
    Ok(synced)
}

/// Find unmanaged skills on disk that are not yet tracked in `store`.
pub fn find_unmanaged_disk_skills(
    config: &Config,
    store: &DeploymentStore,
    project_root: &Path,
) -> Vec<DiscoveredDiskEntry> {
    scan_agent_directories(config, project_root)
        .into_iter()
        .filter(|d| !d.broken_symlink && !store.all_records().any(|r| r.target_path == d.path))
        .collect()
}

/// Adopt an unmanaged skill on disk into `dest_source_dir/<skill_name>` and replace it with a managed symlink.
pub fn adopt_unmanaged_skill(
    paths: &AppPaths,
    config: &Config,
    store: &mut DeploymentStore,
    entry: &DiscoveredDiskEntry,
    source_alias: &str,
    dest_source_dir: &Path,
) -> Result<DeploymentRecord> {
    let agent = config
        .agents
        .get(&entry.agent_id)
        .with_context(|| format!("Unknown agent '{}'", entry.agent_id))?;

    let target_skill_dir = dest_source_dir.join(&entry.skill_name);
    if target_skill_dir.exists() {
        bail!(
            "Destination skill already exists in source: {}",
            target_skill_dir.display()
        );
    }

    std::fs::create_dir_all(&target_skill_dir)?;
    match agent.packaging {
        PackagingMode::Directory => {
            crate::deploy::fs_ops::copy_dir_recursive(&entry.path, &target_skill_dir)?;
        }
        PackagingMode::File => {
            std::fs::copy(&entry.path, target_skill_dir.join("SKILL.md"))?;
        }
    }

    remove_target_entry(&entry.path)?;
    let _ = deploy_to_target(
        &target_skill_dir,
        &entry.path,
        DeploymentMode::Symlink,
        agent.packaging,
    )?;

    let source_hash = compute_fingerprint(&target_skill_dir).ok();
    let record = DeploymentRecord {
        skill_id: format!("{source_alias}/{}", entry.skill_name),
        skill_name: entry.skill_name.clone(),
        source_alias: source_alias.to_string(),
        source_dir: target_skill_dir,
        agent_id: entry.agent_id.clone(),
        scope: entry.scope.clone(),
        mode: DeploymentMode::Symlink,
        packaging: agent.packaging,
        target_path: entry.path.clone(),
        enabled: true,
        vault_path: None,
        source_hash,
        deployed_at: Utc::now(),
    };
    store.upsert(record.clone());
    save_scope_manifest(paths, store, &entry.scope)?;
    Ok(record)
}
