use asm::config::{load_or_init, save, DeploymentMode, Scope};
use asm::core::{Catalog, SourceRegistry, SourceScope};
use asm::deploy::{
    deploy_skills, find_broken_links, heal_broken_links, migrate_skill, remove_skill,
    toggle_skill, ConflictPolicy, DeploymentStore,
};
use asm::paths::AppPaths;
use std::fs;
use tempfile::TempDir;

fn setup_env() -> (TempDir, AppPaths, SourceRegistry, Catalog) {
    let tmp = TempDir::new().unwrap();
    let project_root = tmp.path().join("project-a");
    fs::create_dir_all(&project_root).unwrap();

    let paths = AppPaths::with_roots(
        tmp.path().join("cfg"),
        tmp.path().join("cache"),
        project_root,
    );

    let mut cfg = load_or_init(&paths).unwrap();
    cfg.agents.get_mut("claude-code").unwrap().global_dir =
        tmp.path().join("global_claude").display().to_string();
    cfg.agents.get_mut("cursor").unwrap().global_dir =
        tmp.path().join("global_cursor").display().to_string();
    cfg.agents.get_mut("universal-agent").unwrap().global_dir =
        tmp.path().join("global_universal").display().to_string();
    cfg.agents.get_mut("gemini-cli").unwrap().global_dir =
        tmp.path().join("global_gemini").display().to_string();
    save(&paths, &cfg).unwrap();

    let skills_src = tmp.path().join("src_skills");
    fs::create_dir_all(skills_src.join("git-commit")).unwrap();
    fs::write(
        skills_src.join("git-commit/SKILL.md"),
        "---\nname: git-commit\ndescription: Commit helper\n---\n# Commit\nUse conventional commits.",
    )
    .unwrap();
    fs::write(
        skills_src.join("git-commit/helper.txt"),
        "auxiliary asset",
    )
    .unwrap();

    let mut reg = SourceRegistry::load(&paths).unwrap();
    let cache = paths.default_sources_cache_dir();
    reg.add_source(
        &paths,
        &cache,
        "official",
        skills_src.to_str().unwrap(),
        SourceScope::Global,
    )
    .unwrap();
    let catalog = Catalog::build(&reg).unwrap();
    (tmp, paths, reg, catalog)
}

#[test]
fn symlink_and_copy_deploy_toggle_vault_and_remove() {
    let (_tmp, paths, _reg, catalog) = setup_env();
    let cfg = load_or_init(&paths).unwrap();
    let mut store = DeploymentStore::load(&paths).unwrap();
    let skill = catalog.resolve("git-commit").unwrap();
    let project_scope = Scope::Project(paths.project_root.clone());

    let agents = vec!["claude-code".to_string(), "cursor".to_string()];
    let report = deploy_skills(
        &paths,
        &cfg,
        &mut store,
        &[skill],
        DeploymentMode::Symlink,
        &project_scope,
        &agents,
        ConflictPolicy::Abort,
    )
    .unwrap();
    assert_eq!(report.deployed.len(), 2);

    let claude_target = paths.project_root.join(".claude/skills/git-commit");
    let cursor_target = paths.project_root.join(".cursor/rules/git-commit.mdc");
    assert!(claude_target.join("SKILL.md").exists());
    assert!(cursor_target.exists());

    let (now_enabled, count) = toggle_skill(
        &paths,
        &mut store,
        &skill.qualified_id,
        &skill.name,
        Some(&project_scope),
        None,
    )
    .unwrap();
    assert!(!now_enabled);
    assert_eq!(count, 2);
    assert!(!claude_target.exists());
    assert!(!cursor_target.exists());
    assert_eq!(store.project.deployments.len(), 2);
    assert!(store.project.deployments.iter().all(|r| !r.enabled));
    assert!(skill.skill_md_path.exists());

    let (now_enabled, _) = toggle_skill(
        &paths,
        &mut store,
        &skill.qualified_id,
        &skill.name,
        Some(&project_scope),
        None,
    )
    .unwrap();
    assert!(now_enabled);
    assert!(claude_target.join("SKILL.md").exists());
    assert!(cursor_target.exists());

    let copy_rep = deploy_skills(
        &paths,
        &cfg,
        &mut store,
        &[skill],
        DeploymentMode::Copy,
        &Scope::Global,
        &agents,
        ConflictPolicy::Abort,
    )
    .unwrap();
    assert_eq!(copy_rep.deployed.len(), 2);
    let global_claude = cfg.agents["claude-code"].skill_target_path(&Scope::Global, "git-commit");
    assert!(global_claude.join("helper.txt").exists());

    let (global_en, _) = toggle_skill(
        &paths,
        &mut store,
        &skill.qualified_id,
        &skill.name,
        Some(&Scope::Global),
        None,
    )
    .unwrap();
    assert!(!global_en);
    assert!(!global_claude.exists());
    assert!(store
        .global
        .deployments
        .iter()
        .all(|r| !r.enabled && r.vault_path.as_ref().is_some_and(|v| v.exists())));

    assert!(claude_target.join("SKILL.md").exists());

    let (global_en, _) = toggle_skill(
        &paths,
        &mut store,
        &skill.qualified_id,
        &skill.name,
        Some(&Scope::Global),
        None,
    )
    .unwrap();
    assert!(global_en);
    assert!(global_claude.join("helper.txt").exists());

    let removed = remove_skill(
        &paths,
        &mut store,
        &skill.qualified_id,
        &skill.name,
        Some(&project_scope),
        None,
    )
    .unwrap();
    assert_eq!(removed, 2);
    assert!(!claude_target.exists());
    assert!(skill.skill_md_path.exists());
}

#[test]
fn unmanaged_overwrite_guard_supports_ask_backup_and_skip() {
    let (_tmp, paths, _reg, catalog) = setup_env();
    let cfg = load_or_init(&paths).unwrap();
    let mut store = DeploymentStore::load(&paths).unwrap();
    let skill = catalog.resolve("git-commit").unwrap();
    let project_scope = Scope::Project(paths.project_root.clone());

    let unmanaged_file = paths.project_root.join(".cursor/rules/git-commit.mdc");
    fs::create_dir_all(unmanaged_file.parent().unwrap()).unwrap();
    fs::write(&unmanaged_file, "user hand-written rule").unwrap();

    let ask_rep = deploy_skills(
        &paths,
        &cfg,
        &mut store,
        &[skill],
        DeploymentMode::Copy,
        &project_scope,
        &["cursor".to_string()],
        ConflictPolicy::Ask,
    )
    .unwrap();
    assert_eq!(ask_rep.conflicts.len(), 1);
    assert_eq!(
        fs::read_to_string(&unmanaged_file).unwrap(),
        "user hand-written rule"
    );

    let skip_rep = deploy_skills(
        &paths,
        &cfg,
        &mut store,
        &[skill],
        DeploymentMode::Copy,
        &project_scope,
        &["cursor".to_string()],
        ConflictPolicy::Skip,
    )
    .unwrap();
    assert_eq!(skip_rep.skipped.len(), 1);
    assert_eq!(
        fs::read_to_string(&unmanaged_file).unwrap(),
        "user hand-written rule"
    );

    let bak_rep = deploy_skills(
        &paths,
        &cfg,
        &mut store,
        &[skill],
        DeploymentMode::Copy,
        &project_scope,
        &["cursor".to_string()],
        ConflictPolicy::BackupAndOverwrite,
    )
    .unwrap();
    assert_eq!(bak_rep.backups.len(), 1);
    assert_eq!(
        fs::read_to_string(&bak_rep.backups[0]).unwrap(),
        "user hand-written rule"
    );
    assert!(fs::read_to_string(&unmanaged_file)
        .unwrap()
        .contains("Commit helper"));
}

#[test]
fn broken_symlink_detection_and_auto_healing_and_migration() {
    let (tmp, paths, _reg, catalog) = setup_env();
    let cfg = load_or_init(&paths).unwrap();
    let mut store = DeploymentStore::load(&paths).unwrap();
    let skill = catalog.resolve("git-commit").unwrap();

    let project_b = tmp.path().join("project-b");
    fs::create_dir_all(&project_b).unwrap();

    deploy_skills(
        &paths,
        &cfg,
        &mut store,
        &[skill],
        DeploymentMode::Symlink,
        &Scope::Global,
        &["claude-code".to_string()],
        ConflictPolicy::Abort,
    )
    .unwrap();

    let mig_rep = migrate_skill(
        &paths,
        &cfg,
        &mut store,
        &catalog,
        &skill.qualified_id,
        &skill.name,
        &Scope::Global,
        &Scope::Project(project_b.clone()),
        ConflictPolicy::Abort,
    )
    .unwrap();
    assert_eq!(mig_rep.deployed.len(), 1);
    assert!(project_b.join(".claude/skills/git-commit/SKILL.md").exists());

    let broken_path = paths.project_root.join(".claude/skills/git-commit");
    fs::create_dir_all(broken_path.parent().unwrap()).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(tmp.path().join("nonexistent-src"), &broken_path).unwrap();

    #[cfg(unix)]
    {
        let issues = find_broken_links(&cfg, &store, &catalog, &paths.project_root);
        assert_eq!(issues.len(), 1);
        assert!(issues[0].can_repoint);

        let (repointed, cleaned) =
            heal_broken_links(&paths, &cfg, &mut store, &catalog).unwrap();
        assert_eq!(repointed, 1);
        assert_eq!(cleaned, 0);
        assert!(broken_path.join("SKILL.md").exists());
    }
}
