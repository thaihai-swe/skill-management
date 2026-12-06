use asm::cli::{dispatch, Cli};
use asm::config::{load_or_init, save};
use asm::paths::AppPaths;
use asm::tui::app::App;
use asm::tui::ui::draw;
use clap::Parser;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::fs;
use tempfile::TempDir;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn tui_renders_and_handles_workflows_without_panic() {
    let tmp = TempDir::new().unwrap();
    let project_root = tmp.path().join("workspace");
    fs::create_dir_all(&project_root).unwrap();

    let paths = AppPaths::with_roots(
        tmp.path().join("cfg"),
        tmp.path().join("cache"),
        project_root.clone(),
    );

    let mut cfg = load_or_init(&paths).unwrap();
    cfg.agents.get_mut("claude-code").unwrap().global_dir =
        tmp.path().join("g_claude").display().to_string();
    save(&paths, &cfg).unwrap();

    let src = tmp.path().join("my-src");
    fs::create_dir_all(src.join("alpha-skill")).unwrap();
    fs::write(
        src.join("alpha-skill/SKILL.md"),
        "---\nname: alpha-skill\ndescription: Alpha test\ntags: [rust]\n---\n# Alpha\n\nBody text.",
    )
    .unwrap();

    let mut app = App::bootstrap(paths).unwrap();
    let backend = TestBackend::new(120, 36);
    let mut terminal = Terminal::new(backend).unwrap();

    terminal.draw(|f| draw(f, &app)).unwrap();

    app.handle_key(key(KeyCode::Char('+')));
    terminal.draw(|f| draw(f, &app)).unwrap();
    for ch in "local".chars() {
        app.handle_key(key(KeyCode::Char(ch)));
    }
    app.handle_key(key(KeyCode::Tab));
    for ch in src.to_str().unwrap().chars() {
        app.handle_key(key(KeyCode::Char(ch)));
    }
    app.handle_key(key(KeyCode::Tab));
    app.handle_key(key(KeyCode::Tab));
    app.handle_key(key(KeyCode::Enter));

    assert_eq!(app.catalog.skills.len(), 1);

    app.handle_key(key(KeyCode::Char('/')));
    app.handle_key(key(KeyCode::Char('a')));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.visible_skills().len(), 1);
    app.handle_key(key(KeyCode::Esc));

    app.handle_key(key(KeyCode::Char('?')));
    terminal.draw(|f| draw(f, &app)).unwrap();
    app.handle_key(key(KeyCode::Esc));

    app.handle_key(key(KeyCode::Enter));
    terminal.draw(|f| draw(f, &app)).unwrap();
    app.handle_key(key(KeyCode::Esc));

    app.handle_key(key(KeyCode::Char('a')));
    terminal.draw(|f| draw(f, &app)).unwrap();
    for _ in 0..6 {
        app.handle_key(key(KeyCode::Down));
    }
    app.handle_key(key(KeyCode::Enter));
    assert!(project_root.join(".claude/skills/alpha-skill/SKILL.md").exists());

    app.handle_key(key(KeyCode::Char('d')));
    assert!(!project_root.join(".claude/skills/alpha-skill").exists());

    terminal.draw(|f| draw(f, &app)).unwrap();
}

#[test]
fn cli_parses_and_executes_full_workflow() {
    let tmp = TempDir::new().unwrap();
    let project_root = tmp.path().join("cli-proj");
    fs::create_dir_all(&project_root).unwrap();
    let paths = AppPaths::with_roots(
        tmp.path().join("cfg"),
        tmp.path().join("cache"),
        project_root.clone(),
    );

    let src = tmp.path().join("cli-src");
    fs::create_dir_all(src.join("lint-bot")).unwrap();
    fs::write(
        src.join("lint-bot/SKILL.md"),
        "---\nname: lint-bot\ndescription: Lints code\n---\n# Lint\nRun clippy.",
    )
    .unwrap();

    let run = |args: &[&str]| {
        let cli = Cli::try_parse_from(args).unwrap();
        dispatch(cli, &paths)
    };

    run(&["asm", "source", "add", "local", src.to_str().unwrap()]).unwrap();
    run(&["asm", "source", "list"]).unwrap();
    run(&["asm", "search", "clippy"]).unwrap();
    run(&["asm", "info", "lint-bot"]).unwrap();
    run(&[
        "asm",
        "install",
        "lint-bot",
        "--mode",
        "copy",
        "--agent",
        "claude-code",
    ])
    .unwrap();
    assert!(project_root.join(".claude/skills/lint-bot/SKILL.md").exists());

    run(&["asm", "disable", "lint-bot"]).unwrap();
    assert!(!project_root.join(".claude/skills/lint-bot").exists());

    run(&["asm", "enable", "lint-bot"]).unwrap();
    assert!(project_root.join(".claude/skills/lint-bot/SKILL.md").exists());

    run(&["asm", "list"]).unwrap();
    run(&["asm", "doctor"]).unwrap();
    run(&["asm", "remove", "lint-bot"]).unwrap();
    assert!(!project_root.join(".claude/skills/lint-bot").exists());
}
