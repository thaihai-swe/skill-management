use crate::cli::{
    DoctorArgs, InfoArgs, InstallArgs, ListArgs, MigrateArgs, RemoveArgs, SearchArgs, ToggleArgs,
};
use crate::config::{load_or_init, Scope};
use crate::core::{detect_agents, scan_agent_directories, Catalog, SourceRegistry};
use crate::deploy::{
    deploy_skills, find_broken_links, heal_broken_links, migrate_skill, remove_skill,
    summarize_skill_status, toggle_skill, ConflictPolicy, DeploymentStore,
};
use crate::paths::{expand_tilde, shorten_home, AppPaths};
use anyhow::{bail, Result};
use std::path::PathBuf;

fn resolve_target_scope(global: bool, project: Option<PathBuf>, paths: &AppPaths) -> Scope {
    if global {
        Scope::Global
    } else if let Some(p) = project {
        Scope::Project(p)
    } else {
        Scope::Project(paths.project_root.clone())
    }
}

pub fn handle_install(args: InstallArgs, paths: &AppPaths) -> Result<()> {
    let config = load_or_init(paths)?;
    let registry = SourceRegistry::load(paths)?;
    let catalog = Catalog::build(&registry)?;
    let skill = catalog.resolve(&args.skill)?;

    let scope = resolve_target_scope(args.global, args.project, paths);
    let mut store = match &scope {
        Scope::Project(root) if *root != paths.project_root => {
            DeploymentStore::load_with_project(paths, root)?
        }
        _ => DeploymentStore::load(paths)?,
    };

    let mode = args
        .mode
        .map(Into::into)
        .unwrap_or(config.settings.default_deployment_mode);

    let agent_ids: Vec<String> = if args.agents.is_empty() {
        config
            .agents
            .iter()
            .filter(|(_, cfg)| cfg.enabled)
            .map(|(id, _)| id.clone())
            .collect()
    } else {
        args.agents
    };

    let policy = if args.backup_overwrite {
        ConflictPolicy::BackupAndOverwrite
    } else if args.skip_existing {
        ConflictPolicy::Skip
    } else {
        ConflictPolicy::Abort
    };

    let report = deploy_skills(
        paths,
        &config,
        &mut store,
        &[skill],
        mode,
        &scope,
        &agent_ids,
        policy,
    )?;

    for rec in &report.deployed {
        println!(
            "Deployed {} -> [{}] ({}, {})",
            rec.skill_id,
            rec.agent_id,
            rec.mode,
            shorten_home(&rec.target_path)
        );
    }
    for skipped in &report.skipped {
        println!("Skipped existing unmanaged file: {}", shorten_home(skipped));
    }
    for backup in &report.backups {
        println!("Backed up existing file to: {}", shorten_home(backup));
    }
    Ok(())
}

pub fn handle_remove(args: RemoveArgs, paths: &AppPaths) -> Result<()> {
    let registry = SourceRegistry::load(paths)?;
    let catalog = Catalog::build(&registry)?;
    let scope = resolve_target_scope(args.global, args.project, paths);
    let mut store = match &scope {
        Scope::Project(root) if *root != paths.project_root => {
            DeploymentStore::load_with_project(paths, root)?
        }
        _ => DeploymentStore::load(paths)?,
    };

    let (skill_id, skill_name) = match catalog.resolve(&args.skill) {
        Ok(s) => (s.qualified_id.clone(), s.name.clone()),
        Err(_) => (args.skill.clone(), args.skill.clone()),
    };

    let agents = if args.agents.is_empty() {
        None
    } else {
        Some(args.agents.as_slice())
    };
    let count = remove_skill(
        paths,
        &mut store,
        &skill_id,
        &skill_name,
        Some(&scope),
        agents,
    )?;
    if count == 0 {
        println!("No matching {} deployments found for '{}'.", scope.label(), args.skill);
    } else {
        println!("Removed {count} {} deployment(s) for '{}'.", scope.label(), args.skill);
    }
    Ok(())
}

pub fn handle_toggle(args: ToggleArgs, paths: &AppPaths, enable: bool) -> Result<()> {
    let registry = SourceRegistry::load(paths)?;
    let catalog = Catalog::build(&registry)?;
    let scope = resolve_target_scope(args.global, args.project, paths);
    let mut store = match &scope {
        Scope::Project(root) if *root != paths.project_root => {
            DeploymentStore::load_with_project(paths, root)?
        }
        _ => DeploymentStore::load(paths)?,
    };

    let (skill_id, skill_name) = match catalog.resolve(&args.skill) {
        Ok(s) => (s.qualified_id.clone(), s.name.clone()),
        Err(_) => (args.skill.clone(), args.skill.clone()),
    };

    let (now_enabled, count) = toggle_skill(
        paths,
        &mut store,
        &skill_id,
        &skill_name,
        Some(&scope),
        Some(enable),
    )?;
    let verb = if now_enabled { "Enabled" } else { "Disabled" };
    println!("{verb} {count} {} deployment(s) for '{}'.", scope.label(), skill_name);
    Ok(())
}

pub fn handle_migrate(args: MigrateArgs, paths: &AppPaths) -> Result<()> {
    let config = load_or_init(paths)?;
    let registry = SourceRegistry::load(paths)?;
    let catalog = Catalog::build(&registry)?;
    let mut store = DeploymentStore::load(paths)?;

    let from_scope = parse_scope_spec(&args.from, paths)?;
    let to_scope = parse_scope_spec(&args.to, paths)?;
    let (skill_id, skill_name) = match catalog.resolve(&args.skill) {
        Ok(s) => (s.qualified_id.clone(), s.name.clone()),
        Err(_) => (args.skill.clone(), args.skill.clone()),
    };

    let report = migrate_skill(
        paths,
        &config,
        &mut store,
        &catalog,
        &skill_id,
        &skill_name,
        &from_scope,
        &to_scope,
        ConflictPolicy::BackupAndOverwrite,
    )?;

    println!(
        "Migrated '{}' from {} to {} ({} target(s)).",
        skill_name,
        from_scope.label(),
        to_scope.label(),
        report.deployed.len()
    );
    Ok(())
}

fn parse_scope_spec(raw: &str, paths: &AppPaths) -> Result<Scope> {
    if raw.eq_ignore_ascii_case("global") {
        Ok(Scope::Global)
    } else if raw.eq_ignore_ascii_case("project") {
        Ok(Scope::Project(paths.project_root.clone()))
    } else if let Some(path_str) = raw.strip_prefix("project:") {
        Ok(Scope::Project(expand_tilde(path_str)))
    } else {
        bail!("Invalid scope '{raw}'. Expected 'global', 'project', or 'project:<path>'.");
    }
}

pub fn handle_list(args: ListArgs, paths: &AppPaths) -> Result<()> {
    let config = load_or_init(paths)?;
    let store = DeploymentStore::load(paths)?;

    let mut records: Vec<_> = if args.all {
        store.all_records().collect()
    } else if args.global {
        store.global.deployments.iter().collect()
    } else {
        store.project.deployments.iter().collect()
    };
    records.sort_by(|a, b| a.skill_name.cmp(&b.skill_name).then(a.agent_id.cmp(&b.agent_id)));

    if records.is_empty() {
        println!("No managed deployments found in selected scope.");
    } else {
        println!(
            "{:<24} {:<16} {:<8} {:<8} {:<9} PATH",
            "SKILL", "AGENT", "SCOPE", "MODE", "STATE"
        );
        for rec in &records {
            let state = if rec.enabled { "enabled" } else { "disabled" };
            println!(
                "{:<24} {:<16} {:<8} {:<8} {:<9} {}",
                rec.skill_id,
                rec.agent_id,
                rec.scope.label(),
                rec.mode.to_string(),
                state,
                shorten_home(&rec.target_path)
            );
        }
    }

    let disk_entries = scan_agent_directories(&config, &paths.project_root);
    let unmanaged: Vec<_> = disk_entries
        .into_iter()
        .filter(|d| !store.all_records().any(|r| r.target_path == d.path))
        .filter(|d| {
            args.all
                || (args.global && matches!(d.scope, Scope::Global))
                || (!args.global && matches!(d.scope, Scope::Project(_)))
        })
        .collect();

    if !unmanaged.is_empty() {
        println!("\nUnmanaged skills detected on disk:");
        for d in unmanaged {
            let kind = if d.broken_symlink {
                "broken-symlink"
            } else if d.is_symlink {
                "symlink"
            } else {
                "local"
            };
            println!(
                "  • {:<20} [{}] ({}, {}) {}",
                d.skill_name,
                d.agent_id,
                d.scope.label(),
                kind,
                shorten_home(&d.path)
            );
        }
    }

    Ok(())
}

pub fn handle_search(args: SearchArgs, paths: &AppPaths) -> Result<()> {
    let registry = SourceRegistry::load(paths)?;
    let catalog = Catalog::build(&registry)?;
    let store = DeploymentStore::load(paths)?;

    let matches = catalog.search(args.source.as_deref(), &args.query);
    if matches.is_empty() {
        println!("No skills matched '{}'.", args.query);
        return Ok(());
    }

    for skill in matches {
        let summary = summarize_skill_status(skill, &store);
        println!(
            "{:<26} [{}]  {}  {}",
            skill.display_name,
            summary.scope_label(),
            skill.source_alias,
            skill.metadata.description
        );
    }
    Ok(())
}

pub fn handle_info(args: InfoArgs, paths: &AppPaths) -> Result<()> {
    let registry = SourceRegistry::load(paths)?;
    let catalog = Catalog::build(&registry)?;
    let store = DeploymentStore::load(paths)?;
    let skill = catalog.resolve(&args.skill)?;

    println!("Name:        {}", skill.metadata.name);
    println!("ID:          {}", skill.qualified_id);
    println!("Source:      {} ({})", skill.source_alias, skill.source_scope.label());
    println!("Version:     {}", skill.metadata.version.as_deref().unwrap_or("-"));
    println!("Author:      {}", skill.metadata.author.as_deref().unwrap_or("-"));
    println!(
        "Tags:        {}",
        if skill.metadata.tags.is_empty() {
            "-".to_string()
        } else {
            skill.metadata.tags.join(", ")
        }
    );
    println!("Description: {}", skill.metadata.description);
    println!("Path:        {}", shorten_home(&skill.dir_path));

    let records = store.records_for_skill(&skill.qualified_id, &skill.name);
    if !records.is_empty() {
        println!("\nDeployments:");
        for r in records {
            let state = if r.enabled { "enabled" } else { "disabled" };
            println!(
                "  - [{}] {} {} ({}) -> {}",
                r.agent_id,
                r.scope.label(),
                r.mode,
                state,
                shorten_home(&r.target_path)
            );
        }
    }
    Ok(())
}

pub fn handle_doctor(args: DoctorArgs, paths: &AppPaths) -> Result<()> {
    let config = load_or_init(paths)?;
    let registry = SourceRegistry::load(paths)?;
    let catalog = Catalog::build(&registry)?;
    let mut store = DeploymentStore::load(paths)?;

    let presence = detect_agents(&config, &paths.project_root);
    println!("Configured Agents:");
    for p in presence.values() {
        println!(
            "  - {:<28} enabled={:<5} detected={:<5}",
            p.display_name, p.enabled, p.detected
        );
    }

    let broken = find_broken_links(&config, &store, &catalog, &paths.project_root);
    if broken.is_empty() {
        println!("\nNo broken symlinks found.");
        return Ok(());
    }

    println!("\nBroken Symlinks ({}):", broken.len());
    for issue in &broken {
        println!(
            "  [!] {} [{}] ({}) -> {} (can_repoint={})",
            issue.skill_name,
            issue.agent_id,
            issue.scope.label(),
            shorten_home(&issue.target_path),
            issue.can_repoint
        );
    }

    if args.heal {
        let (repointed, cleaned) = heal_broken_links(paths, &config, &mut store, &catalog)?;
        println!("\nHealed: {repointed} repointed, {cleaned} cleaned up.");
    } else {
        println!("\nRun `asm doctor --heal` to repoint or clean up broken symlinks.");
    }

    Ok(())
}
