use asm::core::{Catalog, SourceKind, SourceRegistry, SourceScope};
use asm::paths::AppPaths;
use std::fs;
use std::process::Command;
use tempfile::TempDir;

#[test]
fn local_dir_source_lifecycle_is_non_destructive() {
    let tmp = TempDir::new().unwrap();
    let paths = AppPaths::with_roots(
        tmp.path().join("cfg"),
        tmp.path().join("cache"),
        tmp.path().join("proj"),
    );
    let user_skills = tmp.path().join("my-skills");
    fs::create_dir_all(user_skills.join("alpha")).unwrap();
    fs::write(user_skills.join("alpha/SKILL.md"), "# Alpha\nDesc").unwrap();

    let mut reg = SourceRegistry::load(&paths).unwrap();
    let cache = paths.default_sources_cache_dir();

    let entry = reg
        .add_source(
            &paths,
            &cache,
            "local-custom",
            user_skills.to_str().unwrap(),
            SourceScope::Global,
        )
        .unwrap();
    assert_eq!(entry.kind, SourceKind::LocalDir);

    assert!(reg
        .add_source(
            &paths,
            &cache,
            "local-custom",
            user_skills.to_str().unwrap(),
            SourceScope::Global
        )
        .is_err());

    reg.set_enabled(&paths, "local-custom", false).unwrap();
    let cat_disabled = Catalog::build(&reg).unwrap();
    assert!(cat_disabled.skills.is_empty());

    reg.set_enabled(&paths, "local-custom", true).unwrap();
    let cat_enabled = Catalog::build(&reg).unwrap();
    assert_eq!(cat_enabled.skills.len(), 1);

    reg.remove_source(&paths, &cache, "local-custom", Some(SourceScope::Global))
        .unwrap();
    assert!(user_skills.join("alpha/SKILL.md").exists());
}

#[test]
fn local_and_file_git_source_sync_pulls_upstream_updates() {
    let tmp = TempDir::new().unwrap();
    let paths = AppPaths::with_roots(
        tmp.path().join("cfg"),
        tmp.path().join("cache"),
        tmp.path().join("proj"),
    );
    let cache = paths.default_sources_cache_dir();

    let bare = tmp.path().join("upstream.git");
    let work = tmp.path().join("work");
    let status = Command::new("git")
        .args(["init", "--bare"])
        .arg(&bare)
        .output()
        .unwrap();
    assert!(status.status.success());

    let clone = Command::new("git")
        .arg("clone")
        .arg(&bare)
        .arg(&work)
        .output()
        .unwrap();
    assert!(clone.status.success());

    Command::new("git")
        .arg("-C")
        .arg(&work)
        .args(["config", "user.email", "test@example.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&work)
        .args(["config", "user.name", "Test"])
        .output()
        .unwrap();

    fs::create_dir_all(work.join("one")).unwrap();
    fs::write(work.join("one/SKILL.md"), "# One\nFirst skill").unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&work)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&work)
        .args(["commit", "-m", "init"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&work)
        .args(["push"])
        .output()
        .unwrap();

    let consumer = tmp.path().join("consumer-repo");
    Command::new("git")
        .arg("clone")
        .arg(&bare)
        .arg(&consumer)
        .output()
        .unwrap();

    let mut reg = SourceRegistry::load(&paths).unwrap();
    let entry = reg
        .add_source(
            &paths,
            &cache,
            "team",
            consumer.to_str().unwrap(),
            SourceScope::Project,
        )
        .unwrap();
    assert_eq!(entry.kind, SourceKind::LocalGit);

    fs::create_dir_all(work.join("two")).unwrap();
    fs::write(work.join("two/SKILL.md"), "# Two\nSecond skill").unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&work)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&work)
        .args(["commit", "-m", "add two"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&work)
        .args(["push"])
        .output()
        .unwrap();

    let report = reg.sync_source(&paths, "team").unwrap();
    assert!(report.updated);
    let catalog = Catalog::build(&reg).unwrap();
    assert_eq!(catalog.skills.len(), 2);
}
