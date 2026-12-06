use asm::cli::{dispatch, Cli};
use asm::config::{load_or_init, save};
use asm::paths::AppPaths;
use asm::tui::action::ActiveTab;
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
fn tabbed_tui_renders_and_executes_workflows_without_panic() {
    let tmp = TempDir::new().unwrap();
    let project_root = tmp.path().join("workspace");
    fs::create_dir_all(&project_root).unwrap();

    let paths = AppPaths::with_roots(
        tmp.path().join("cfg"),
        tmp.path().join("cache"),
        project_root.clone(),
    );

    let mut cfg = load_or_init(&paths).unwrap();
    cfg.agents.get_mut("universal-agent").unwrap().global_dir =
        tmp.path().join("g_universal").display().to_string();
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

    // Initial render
    terminal.draw(|f| draw(f, &mut app)).unwrap();

    // Add source via '+' (URI first, auto-alias or explicit alias)
    app.handle_key(key(KeyCode::Char('+')));
    terminal.draw(|f| draw(f, &mut app)).unwrap();
    for ch in src.to_str().unwrap().chars() {
        app.handle_key(key(KeyCode::Char(ch)));
    }
    app.handle_key(key(KeyCode::Tab)); // Alias
    for ch in "local".chars() {
        app.handle_key(key(KeyCode::Char(ch)));
    }
    app.handle_key(key(KeyCode::Tab)); // Scope
    app.handle_key(key(KeyCode::Tab)); // Submit
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.catalog.skills.len(), 1);

    // Search filter
    app.handle_key(key(KeyCode::Char('/')));
    app.handle_key(key(KeyCode::Char('a')));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.visible_skills().len(), 1);
    app.handle_key(key(KeyCode::Esc));

    // Press Enter on skill -> Skill Action Menu -> Enter -> Deploy Modal
    app.handle_key(key(KeyCode::Enter));
    terminal.draw(|f| draw(f, &mut app)).unwrap();
    app.handle_key(key(KeyCode::Enter)); // opens Deploy Modal
    terminal.draw(|f| draw(f, &mut app)).unwrap();
    for _ in 0..3 {
        app.handle_key(key(KeyCode::Down));
    }
    app.handle_key(key(KeyCode::Enter));
    assert!(project_root.join(".agents/skills/alpha-skill/SKILL.md").exists());

    // Toggle disabled via 'd'
    app.handle_key(key(KeyCode::Char('d')));
    assert!(!project_root.join(".agents/skills/alpha-skill").exists());

    // Switch through all 5 tabs and render
    for (tab_key, expected) in [
        ('2', ActiveTab::Sources),
        ('3', ActiveTab::Profiles),
        ('4', ActiveTab::Health),
        ('5', ActiveTab::Settings),
        ('1', ActiveTab::Skills),
    ] {
        app.handle_key(key(KeyCode::Char(tab_key)));
        assert_eq!(app.active_tab, expected);
        terminal.draw(|f| draw(f, &mut app)).unwrap();
    }

    // Settings tab: cycle theme to catppuccin
    app.handle_key(key(KeyCode::Char('5')));
    app.handle_key(key(KeyCode::Down));
    app.handle_key(key(KeyCode::Down));
    app.handle_key(key(KeyCode::Char(' ')));
    assert_eq!(app.config.settings.theme, "catppuccin");

    // Narrow responsive render
    app.handle_key(key(KeyCode::Char('1')));
    let narrow_backend = TestBackend::new(80, 24);
    let mut narrow_term = Terminal::new(narrow_backend).unwrap();
    narrow_term.draw(|f| draw(f, &mut app)).unwrap();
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
        "---\nname: lint-bot\ndescription: Lints code\ntags: [rust]\n---\n# Lint\nRun clippy.",
    )
    .unwrap();

    let run = |args: &[&str]| {
        let cli = Cli::try_parse_from(args).unwrap();
        dispatch(cli, &paths)
    };

    run(&["asm", "source", "add", "local", src.to_str().unwrap()]).unwrap();
    run(&["asm", "source", "list"]).unwrap();
    run(&["asm", "search", "clippy", "--json"]).unwrap();
    run(&["asm", "info", "lint-bot"]).unwrap();
    run(&["asm", "lint", "lint-bot"]).unwrap();
    run(&["asm", "new", "fresh-skill", "--dir", src.to_str().unwrap()]).unwrap();
    assert!(src.join("fresh-skill/SKILL.md").exists());

    run(&["asm", "install", "lint-bot", "--dry-run"]).unwrap();
    assert!(!project_root.join(".agents/skills/lint-bot").exists());

    run(&["asm", "install", "lint-bot", "--mode", "copy"]).unwrap();
    assert!(project_root.join(".agents/skills/lint-bot/SKILL.md").exists());

    run(&["asm", "profile", "save", "rust-core", "lint-bot"]).unwrap();
    run(&["asm", "profile", "list"]).unwrap();
    run(&["asm", "profile", "apply", "rust-core"]).unwrap();

    run(&["asm", "disable", "lint-bot"]).unwrap();
    assert!(!project_root.join(".agents/skills/lint-bot").exists());

    run(&["asm", "enable", "lint-bot"]).unwrap();
    assert!(project_root.join(".agents/skills/lint-bot/SKILL.md").exists());

    run(&["asm", "list", "--json"]).unwrap();
    run(&["asm", "diff"]).unwrap();
    run(&["asm", "doctor", "--json"]).unwrap();
    run(&["asm", "remove", "lint-bot"]).unwrap();
    assert!(!project_root.join(".agents/skills/lint-bot").exists());
}
