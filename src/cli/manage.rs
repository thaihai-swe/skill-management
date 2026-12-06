use crate::cli::{
    AdoptArgs, DiffArgs, DoctorArgs, InfoArgs, InstallArgs, LintArgs, ListArgs, MigrateArgs,
    NewArgs, ProfileArgs, ProfileCommand, RemoveArgs, SearchArgs, ToggleArgs,
};
use crate::config::{
    load_or_init, resolve_sources_cache_dir, save as save_config, Scope, SkillProfile,
};
use crate::core::{
    detect_agents, lint_skill, scaffold_skill, scan_agent_directories, Catalog, SourceRegistry,
    SourceScope,
};
use crate::deploy::{
    adopt_unmanaged_skill, deploy_skills, find_broken_links, find_drifted_copies,
    find_unmanaged_disk_skills, heal_broken_links, migrate_skill, remove_skill,
    summarize_skill_status, sync_drifted_copies, toggle_skill, ConflictPolicy, DeploymentStore,
};
use crate::paths::{expand_tilde, shorten_home, AppPaths};
use anyhow::{bail, Context, Result};
use serde_json::json;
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

    if args.dry_run {
        println!("[dry-run] Would deploy '{}' ({mode}, {}):", skill.qualified_id, scope.label());
        for aid in &agent_ids {
            if let Some(agent) = config.agents.get(aid) {
                let target = agent.skill_target_path(&scope, &skill.name);
                println!("  • [{aid}] -> {}", shorten_home(&target));
            }
        }
        return Ok(());
    }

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

    if args.dry_run {
        let matching: Vec<_> = store
            .all_records()
            .filter(|r| (r.skill_id == skill_id || r.skill_name == skill_name) && r.scope == scope)
            .collect();
        println!("[dry-run] Would remove {} deployment(s):", matching.len());
        for r in matching {
            println!("  • [{}] {}", r.agent_id, shorten_home(&r.target_path));
        }
        return Ok(());
    }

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

    if args.dry_run {
        println!(
            "[dry-run] Would migrate '{}' from {} to {}",
            skill_name,
            from_scope.label(),
            to_scope.label()
        );
        return Ok(());
    }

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

    if args.json {
        println!("{}", serde_json::to_string_pretty(&records)?);
        return Ok(());
    }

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
    if args.json {
        let payload: Vec<_> = matches
            .iter()
            .map(|s| {
                let sum = summarize_skill_status(s, &store);
                json!({
                    "id": s.qualified_id,
                    "name": s.name,
                    "source": s.source_alias,
                    "description": s.metadata.description,
                    "tags": s.metadata.tags,
                    "status": sum.scope_label(),
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&payload)?);
        return Ok(());
    }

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
    let broken = find_broken_links(&config, &store, &catalog, &paths.project_root);

    if args.json {
        let agents_json: Vec<_> = presence
            .values()
            .map(|p| {
                json!({
                    "id": p.id,
                    "display_name": p.display_name,
                    "enabled": p.enabled,
                    "detected": p.detected,
                })
            })
            .collect();
        let broken_json: Vec<_> = broken
            .iter()
            .map(|b| {
                json!({
                    "skill_name": b.skill_name,
                    "agent_id": b.agent_id,
                    "scope": b.scope.label(),
                    "target_path": b.target_path,
                    "can_repoint": b.can_repoint,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "agents": agents_json,
                "broken_links": broken_json,
            }))?
        );
        return Ok(());
    }

    println!("Configured Agents:");
    for p in presence.values() {
        println!(
            "  - {:<28} enabled={:<5} detected={:<5}",
            p.display_name, p.enabled, p.detected
        );
    }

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
        if args.dry_run {
            println!("\n[dry-run] Would heal {} broken symlink(s).", broken.len());
        } else {
            let (repointed, cleaned) = heal_broken_links(paths, &config, &mut store, &catalog)?;
            println!("\nHealed: {repointed} repointed, {cleaned} cleaned up.");
        }
    } else {
        println!("\nRun `asm doctor --heal` to repoint or clean up broken symlinks.");
    }

    Ok(())
}

pub fn handle_new(args: NewArgs, paths: &AppPaths) -> Result<()> {
    let parent = args.dir.unwrap_or_else(|| paths.project_root.clone());
    let created = scaffold_skill(&parent, &args.name)?;
    println!("Created skill template at {}", shorten_home(&created));
    Ok(())
}

pub fn handle_lint(args: LintArgs, paths: &AppPaths) -> Result<()> {
    let direct = PathBuf::from(&args.target);
    let target_dir = if direct.join("SKILL.md").is_file() {
        direct
    } else {
        let registry = SourceRegistry::load(paths)?;
        let catalog = Catalog::build(&registry)?;
        catalog.resolve(&args.target)?.dir_path.clone()
    };

    let report = lint_skill(&target_dir)?;
    println!(
        "Skill '{}' (frontmatter={}, ~{} tokens)",
        report.name, report.has_frontmatter, report.approx_tokens
    );
    if report.warnings.is_empty() {
        println!("  ✓ No issues found.");
    } else {
        for w in report.warnings {
            println!("  ! {w}");
        }
    }
    Ok(())
}

pub fn handle_diff(args: DiffArgs, paths: &AppPaths) -> Result<()> {
    let mut store = DeploymentStore::load(paths)?;
    let drifted = find_drifted_copies(&store);

    let filtered: Vec<_> = drifted
        .into_iter()
        .filter(|d| {
            args.skill
                .as_deref()
                .is_none_or(|s| d.skill_id == s || d.skill_name == s)
        })
        .collect();

    if filtered.is_empty() {
        println!("All Copy-mode deployments are up to date.");
        return Ok(());
    }

    for d in &filtered {
        println!(
            "Drifted: {} [{}] ({}) -> {}",
            d.skill_id,
            d.agent_id,
            d.scope.label(),
            shorten_home(&d.target_path)
        );
    }

    if args.sync {
        let n = sync_drifted_copies(paths, &mut store, args.skill.as_deref())?;
        println!("Re-synced {n} drifted deployment(s).");
    } else {
        println!("\nRun `asm diff --sync` to update drifted copies from upstream sources.");
    }
    Ok(())
}

pub fn handle_adopt(args: AdoptArgs, paths: &AppPaths) -> Result<()> {
    let config = load_or_init(paths)?;
    let mut store = DeploymentStore::load(paths)?;
    let unmanaged = find_unmanaged_disk_skills(&config, &store, &paths.project_root);

    if unmanaged.is_empty() {
        println!("No unmanaged skills detected on disk.");
        return Ok(());
    }

    let adopt_dir = args
        .source_dir
        .unwrap_or_else(|| paths.config_dir.join("adopted-skills"));
    std::fs::create_dir_all(&adopt_dir)?;

    let mut registry = SourceRegistry::load(paths)?;
    if registry.get("adopted").is_none() {
        let cache_dir = resolve_sources_cache_dir(paths, &config);
        registry.add_source(
            paths,
            &cache_dir,
            "adopted",
            adopt_dir.to_str().context("Invalid adopt dir")?,
            SourceScope::Global,
        )?;
    }

    let mut count = 0usize;
    for entry in unmanaged {
        match adopt_unmanaged_skill(paths, &config, &mut store, &entry, "adopted", &adopt_dir) {
            Ok(rec) => {
                println!(
                    "Adopted '{}' [{}] -> {}",
                    rec.skill_name,
                    rec.agent_id,
                    shorten_home(&rec.source_dir)
                );
                count += 1;
            }
            Err(e) => eprintln!("Skipped '{}': {e}", entry.skill_name),
        }
    }
    println!("Adopted {count} skill(s) into source 'adopted'.");
    Ok(())
}

pub fn handle_profile(args: ProfileArgs, paths: &AppPaths) -> Result<()> {
    let mut config = load_or_init(paths)?;
    match args.action {
        ProfileCommand::List => {
            if config.profiles.is_empty() {
                println!("No profiles saved. Use `asm profile save <name> <skill1> ...`.");
                return Ok(());
            }
            for (name, p) in &config.profiles {
                println!(
                    "{:<18} ({} skills)  {}  [{}]",
                    name,
                    p.skills.len(),
                    p.description,
                    p.skills.join(", ")
                );
            }
        }
        ProfileCommand::Save {
            name,
            skills,
            description,
        } => {
            let desc = description.unwrap_or_else(|| format!("Profile with {} skill(s)", skills.len()));
            config.profiles.insert(
                name.clone(),
                SkillProfile {
                    description: desc,
                    skills,
                    mode: Some(config.settings.default_deployment_mode),
                    agents: Vec::new(),
                },
            );
            save_config(paths, &config)?;
            println!("Saved profile '{name}'.");
        }
        ProfileCommand::Apply { name, global } => {
            let prof = config
                .profiles
                .get(&name)
                .cloned()
                .with_context(|| format!("Profile '{name}' not found"))?;
            let registry = SourceRegistry::load(paths)?;
            let catalog = Catalog::build(&registry)?;
            let mut store = DeploymentStore::load(paths)?;
            let scope = if global {
                Scope::Global
            } else {
                Scope::Project(paths.project_root.clone())
            };
            let mode = prof.mode.unwrap_or(config.settings.default_deployment_mode);
            let agents: Vec<String> = if prof.agents.is_empty() {
                config
                    .agents
                    .iter()
                    .filter(|(_, c)| c.enabled)
                    .map(|(id, _)| id.clone())
                    .collect()
            } else {
                prof.agents
            };
            let mut resolved = Vec::new();
            for s in &prof.skills {
                resolved.push(catalog.resolve(s)?);
            }
            let report = deploy_skills(
                paths,
                &config,
                &mut store,
                &resolved,
                mode,
                &scope,
                &agents,
                ConflictPolicy::BackupAndOverwrite,
            )?;
            println!(
                "Applied profile '{}' ({} target(s) deployed).",
                name,
                report.deployed.len()
            );
        }
        ProfileCommand::Remove { name } => {
            if config.profiles.remove(&name).is_some() {
                save_config(paths, &config)?;
                println!("Removed profile '{name}'.");
            } else {
                bail!("Profile '{name}' not found");
            }
        }
    }
    Ok(())
}
