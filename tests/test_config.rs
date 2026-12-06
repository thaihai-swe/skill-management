use asm::config::{load_or_init, save, AgentConfig, PackagingMode, Scope};
use asm::paths::AppPaths;
use tempfile::TempDir;

#[test]
fn first_run_creates_default_config_with_all_agents() {
    let tmp = TempDir::new().unwrap();
    let paths = AppPaths::with_roots(
        tmp.path().join("cfg"),
        tmp.path().join("cache"),
        tmp.path().join("project"),
    );

    let cfg = load_or_init(&paths).unwrap();
    assert!(paths.config_file().exists());
    assert_eq!(cfg.version, 1);
    assert!(cfg.agents.contains_key("universal-agent"));
    assert!(cfg.agents.contains_key("claude-code"));
    assert!(cfg.agents.contains_key("cursor"));
    assert!(cfg.agents.contains_key("gemini-cli"));
    assert!(cfg.agents.contains_key("custom-agent"));
    assert!(cfg.agents["universal-agent"].enabled);
    assert!(!cfg.agents["claude-code"].enabled);
    assert!(!cfg.agents["cursor"].enabled);
    assert!(!cfg.agents["gemini-cli"].enabled);
    assert!(!cfg.agents["custom-agent"].enabled);
}

#[test]
fn custom_agent_and_packaging_paths_resolve_correctly() {
    let tmp = TempDir::new().unwrap();
    let project_root = tmp.path().join("my-app");
    let paths = AppPaths::with_roots(
        tmp.path().join("cfg"),
        tmp.path().join("cache"),
        project_root.clone(),
    );

    let mut cfg = load_or_init(&paths).unwrap();
    cfg.agents.insert(
        "aider".to_string(),
        AgentConfig {
            display_name: "Aider".to_string(),
            enabled: true,
            global_dir: "~/.aider/skills".to_string(),
            project_dir: ".aider/conventions".to_string(),
            packaging: PackagingMode::File,
            target_file: "{skill_name}.md".to_string(),
        },
    );
    save(&paths, &cfg).unwrap();

    let reloaded = load_or_init(&paths).unwrap();
    let aider = &reloaded.agents["aider"];
    assert_eq!(
        aider.skill_target_path(&Scope::Project(project_root.clone()), "git-commit"),
        project_root.join(".aider/conventions/git-commit.md")
    );
    assert_eq!(
        reloaded.agents["cursor"]
            .skill_target_path(&Scope::Project(project_root.clone()), "git-commit"),
        project_root.join(".cursor/rules/git-commit.mdc")
    );
    assert_eq!(
        reloaded.agents["claude-code"]
            .skill_target_path(&Scope::Project(project_root.clone()), "git-commit"),
        project_root.join(".claude/skills/git-commit")
    );
}
