use asm::core::{parse_skill_markdown, scan_source_dir, Catalog, Skill, SourceScope};
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

#[test]
fn parses_fixture_frontmatter_and_header_fallback() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let git_commit_dir = manifest_dir.join("fixtures/skills/git-commit");
    let code_review_dir = manifest_dir.join("fixtures/skills/code-review");

    let git_skill =
        Skill::from_dir(git_commit_dir, "fixtures", SourceScope::Global).unwrap();
    assert_eq!(git_skill.name, "git-commit");
    assert_eq!(git_skill.metadata.version.as_deref(), Some("1.0.0"));
    assert_eq!(git_skill.metadata.author.as_deref(), Some("asm-team"));
    assert_eq!(
        git_skill.metadata.tags,
        vec!["git", "workflow", "productivity"]
    );

    let review_skill =
        Skill::from_dir(code_review_dir, "fixtures", SourceScope::Global).unwrap();
    assert_eq!(review_skill.name, "code-review");
    assert!(review_skill.metadata.description.contains("Code Reviewer"));
    assert!(review_skill
        .metadata
        .description
        .contains("security, performance, and best practices"));
}

#[test]
fn parses_crlf_and_partial_frontmatter_gracefully() {
    let raw = "---\r\ntags: [\"rust\"]\r\n---\r\n# My Tool\r\n\r\nHelps with Rust builds.\r\n";
    let (meta, body) = parse_skill_markdown(raw, "rust-tool");
    assert_eq!(meta.name, "rust-tool");
    assert_eq!(meta.tags, vec!["rust"]);
    assert!(meta.description.contains("Helps with Rust builds"));
    assert!(body.starts_with("# My Tool"));
}

#[test]
fn scanner_respects_excluded_dirs_and_skillignore() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::create_dir_all(root.join("valid-skill")).unwrap();
    fs::write(
        root.join("valid-skill/SKILL.md"),
        "---\nname: valid-skill\ndescription: Good\n---\nBody\n",
    )
    .unwrap();

    fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
    fs::write(root.join("node_modules/pkg/SKILL.md"), "# Ignored").unwrap();
    fs::create_dir_all(root.join("target/debug-skill")).unwrap();
    fs::write(root.join("target/debug-skill/SKILL.md"), "# Ignored").unwrap();

    fs::write(root.join(".skillignore"), "draft-*\nprivate/\n").unwrap();
    fs::create_dir_all(root.join("draft-wip")).unwrap();
    fs::write(root.join("draft-wip/SKILL.md"), "# Draft").unwrap();
    fs::create_dir_all(root.join("private/secret")).unwrap();
    fs::write(root.join("private/secret/SKILL.md"), "# Secret").unwrap();

    let found = scan_source_dir(root, "local", SourceScope::Global).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "valid-skill");
}

#[test]
fn catalog_disambiguates_duplicate_names_and_fuzzy_searches() {
    let tmp = TempDir::new().unwrap();
    let s1 = tmp.path().join("s1/commit");
    let s2 = tmp.path().join("s2/commit");
    let s3 = tmp.path().join("s2/sql-opt");
    fs::create_dir_all(&s1).unwrap();
    fs::create_dir_all(&s2).unwrap();
    fs::create_dir_all(&s3).unwrap();

    fs::write(
        s1.join("SKILL.md"),
        "---\nname: commit\ndescription: Official commit\ntags: [git]\n---\n",
    )
    .unwrap();
    fs::write(
        s2.join("SKILL.md"),
        "---\nname: commit\ndescription: Forked commit\ntags: [git]\n---\n",
    )
    .unwrap();
    fs::write(
        s3.join("SKILL.md"),
        "---\nname: sql-opt\ndescription: Tunes postgres queries\ntags: [database, sql]\n---\n",
    )
    .unwrap();

    let skills = vec![
        Skill::from_dir(s1, "official", SourceScope::Global).unwrap(),
        Skill::from_dir(s2, "my-fork", SourceScope::Global).unwrap(),
        Skill::from_dir(s3, "my-fork", SourceScope::Global).unwrap(),
    ];

    let catalog = Catalog::from_skills(skills);
    assert_eq!(catalog.skills[0].display_name, "official/commit");
    assert_eq!(catalog.skills[1].display_name, "my-fork/commit");
    assert_eq!(catalog.skills[2].display_name, "sql-opt");

    assert!(catalog.resolve("commit").is_err());
    assert_eq!(
        catalog.resolve("my-fork/commit").unwrap().source_alias,
        "my-fork"
    );
    assert_eq!(catalog.resolve("sql-opt").unwrap().name, "sql-opt");

    let sql_hits = catalog.search(None, "postgres");
    assert_eq!(sql_hits.len(), 1);
    assert_eq!(sql_hits[0].name, "sql-opt");
}
