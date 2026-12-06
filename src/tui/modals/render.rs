use crate::config::DeploymentMode;
use crate::core::SourceScope;
use crate::paths::shorten_home;
use crate::tui::app::App;
use crate::tui::modals::state::{
    ActiveModal, AddSourceField, AddSourceModal, ConfirmModal, ConflictModal, DeployModal,
    DeployScopeChoice, DirBrowserModal, MigrateDirection, MigrateModal,
};
use crate::tui::theme::Theme;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

pub fn render_active_modal(f: &mut Frame, app: &App) {
    match &app.modal {
        ActiveModal::None => {}
        ActiveModal::Help => render_help(f),
        ActiveModal::Details => render_details(f, app),
        ActiveModal::AddSource(m) => render_add_source(f, m),
        ActiveModal::Deploy(m) => render_deploy(f, app, m),
        ActiveModal::Migrate(m) => render_migrate(f, app, m),
        ActiveModal::DirBrowser(b) => render_dir_browser(f, b),
        ActiveModal::Confirm(c) => render_confirm(f, c),
        ActiveModal::Conflict(c) => render_conflict(f, c),
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}

fn modal_block(title: &str, border_color: Color) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color))
        .style(Style::default().bg(Theme::SURFACE))
        .title(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(border_color)
                .add_modifier(Modifier::BOLD),
        ))
}

fn render_help(f: &mut Frame) {
    let area = centered_rect(68, 72, f.area());
    f.render_widget(Clear, area);

    let rows = vec![
        ("Tab / Shift+Tab", "Cycle focus across Sources, Skills, and Preview panes"),
        ("j / k or Up / Down", "Move cursor in active pane (or scroll Preview)"),
        ("Space", "Toggle multi-select checkbox on highlighted skill"),
        ("Enter", "Inspect skill details (Skills) or toggle source (Sources)"),
        ("a", "Open Deploy Modal (Mode, Scope, Target Agents)"),
        ("d", "Non-destructively Enable / Disable selected skill(s)"),
        ("r / Delete", "Remove/Undeploy skill(s) or unregister source"),
        ("m", "Migrate skill scope (Global <-> Project <-> Project)"),
        ("s", "Sync all enabled remote/local Git sources"),
        ("+ / n / F2", "Add a new Local or Git skill source"),
        ("f", "Cycle status filter (All / Global / Project / Unused / Disabled)"),
        ("/", "Live fuzzy search (Esc clears filter)"),
        ("h", "Detect and heal/repoint broken symlinks"),
        ("PgUp / PgDn / Ctrl+u/d", "Scroll SKILL.md markdown preview"),
        ("? / q / Ctrl+c", "Show this help / Quit application"),
    ];

    let lines: Vec<Line> = rows
        .into_iter()
        .map(|(k, desc)| {
            Line::from(vec![
                Span::styled(
                    format!("{k:<24}"),
                    Style::default()
                        .fg(Theme::ACCENT)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(desc, Style::default().fg(Theme::TEXT)),
            ])
        })
        .collect();

    let p = Paragraph::new(lines)
        .block(modal_block("Keyboard Shortcuts & Controls (Esc to close)", Theme::ACCENT))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_details(f: &mut Frame, app: &App) {
    let area = centered_rect(72, 74, f.area());
    f.render_widget(Clear, area);

    let Some(skill) = app.highlighted_skill() else {
        return;
    };
    let mut lines = vec![
        Line::from(vec![
            Span::styled("Skill ID:     ", Theme::muted()),
            Span::styled(&skill.qualified_id, Style::default().fg(Theme::ACCENT)),
        ]),
        Line::from(vec![
            Span::styled("Source Path:  ", Theme::muted()),
            Span::styled(shorten_home(&skill.dir_path), Style::default().fg(Theme::TEXT)),
        ]),
        Line::from(vec![
            Span::styled("Description:  ", Theme::muted()),
            Span::styled(&skill.metadata.description, Style::default().fg(Theme::TEXT)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Managed Deployments:",
            Style::default()
                .fg(Theme::ACCENT)
                .add_modifier(Modifier::BOLD),
        )),
    ];

    let records = app.store.records_for_skill(&skill.qualified_id, &skill.name);
    if records.is_empty() {
        lines.push(Line::from(Span::styled("  (none)", Theme::muted())));
    } else {
        for rec in records {
            let status = if rec.enabled { "ENABLED" } else { "DISABLED" };
            let status_style = if rec.enabled {
                Theme::badge_project()
            } else {
                Theme::badge_disabled()
            };
            lines.push(Line::from(vec![
                Span::styled(format!("  • {:<16} ", rec.agent_id), Style::default().fg(Theme::TEXT)),
                Span::styled(format!("[{:<7}] ", rec.scope.label()), Theme::badge_global()),
                Span::styled(format!("[{:<7}] ", rec.mode), Theme::muted()),
                Span::styled(format!("{status:<9} "), status_style),
                Span::styled(shorten_home(&rec.target_path), Theme::muted()),
            ]));
        }
    }

    let p = Paragraph::new(lines)
        .block(modal_block("Skill Details (Esc / Enter to close)", Theme::ACCENT))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_add_source(f: &mut Frame, m: &AddSourceModal) {
    let area = centered_rect(64, 48, f.area());
    f.render_widget(Clear, area);

    let field_style = |active: bool| {
        if active {
            Style::default()
                .fg(Theme::ACCENT)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Theme::TEXT)
        }
    };

    let cursor = |active: bool| if active { "▸ " } else { "  " };

    let mut lines = vec![
        Line::from(Span::styled(
            "Register a Local Folder, Local Git Repo, or Remote Git URL:",
            Theme::muted(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                format!("{}Alias:        ", cursor(m.field == AddSourceField::Alias)),
                field_style(m.field == AddSourceField::Alias),
            ),
            Span::styled(
                if m.alias.is_empty() {
                    "<e.g. official>".to_string()
                } else {
                    m.alias.clone()
                },
                if m.alias.is_empty() {
                    Theme::muted()
                } else {
                    Style::default().fg(Theme::TEXT)
                },
            ),
        ]),
        Line::from(vec![
            Span::styled(
                format!("{}Path / URL:   ", cursor(m.field == AddSourceField::Uri)),
                field_style(m.field == AddSourceField::Uri),
            ),
            Span::styled(
                if m.uri.is_empty() {
                    "<./skills or https://github.com/...>".to_string()
                } else {
                    m.uri.clone()
                },
                if m.uri.is_empty() {
                    Theme::muted()
                } else {
                    Style::default().fg(Theme::TEXT)
                },
            ),
        ]),
        Line::from(vec![
            Span::styled(
                format!("{}Scope:        ", cursor(m.field == AddSourceField::Scope)),
                field_style(m.field == AddSourceField::Scope),
            ),
            Span::styled(
                format!(
                    "{} Global    {} Project",
                    if m.scope == SourceScope::Global { "(•)" } else { "( )" },
                    if m.scope == SourceScope::Project { "(•)" } else { "( )" },
                ),
                Style::default().fg(Theme::TEXT),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            format!("{}[ Add Source ]", cursor(m.field == AddSourceField::Submit)),
            field_style(m.field == AddSourceField::Submit),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "Tab/Arrows: move  •  Space: toggle scope  •  Enter: submit  •  Esc: cancel",
            Theme::muted(),
        )),
    ];

    if let Some(err) = &m.error {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("Error: {err}"),
            Style::default().fg(Theme::DANGER),
        )));
    }

    let p = Paragraph::new(lines)
        .block(modal_block("Add Skill Source", Theme::ACCENT))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_deploy(f: &mut Frame, app: &App, m: &DeployModal) {
    let area = centered_rect(68, 72, f.area());
    f.render_widget(Clear, area);

    let row_style = |idx: usize| {
        if m.cursor == idx {
            Style::default()
                .fg(Theme::ACCENT)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Theme::TEXT)
        }
    };
    let ptr = |idx: usize| if m.cursor == idx { "▸ " } else { "  " };

    let mut lines = vec![
        Line::from(vec![
            Span::styled("Deploying: ", Theme::muted()),
            Span::styled(
                m.skill_ids.join(", "),
                Style::default()
                    .fg(Theme::ACCENT)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(format!("{}Mode:   ", ptr(0)), row_style(0)),
            Span::styled(
                format!(
                    "{} Symlink    {} Copy",
                    if m.mode == DeploymentMode::Symlink { "(•)" } else { "( )" },
                    if m.mode == DeploymentMode::Copy { "(•)" } else { "( )" }
                ),
                row_style(0),
            ),
        ]),
        Line::from(vec![
            Span::styled(format!("{}Scope:  ", ptr(1)), row_style(1)),
            Span::styled(
                format!(
                    "{} Global   {} Current Project   {} Selected Project...",
                    if m.scope_choice == DeployScopeChoice::Global { "(•)" } else { "( )" },
                    if m.scope_choice == DeployScopeChoice::CurrentProject { "(•)" } else { "( )" },
                    if m.scope_choice == DeployScopeChoice::SelectedProject { "(•)" } else { "( )" },
                ),
                row_style(1),
            ),
        ]),
    ];

    if m.scope_choice == DeployScopeChoice::SelectedProject {
        let dir_label = m
            .custom_project_dir
            .as_deref()
            .map(shorten_home)
            .unwrap_or_else(|| "<Press Enter on Scope row to browse>".to_string());
        lines.push(Line::from(vec![
            Span::styled("          Target Root: ", Theme::muted()),
            Span::styled(dir_label, Style::default().fg(Theme::SUCCESS)),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Target Agents (Space to toggle):",
        Theme::muted(),
    )));

    let resolved_scope = m.resolved_scope(&app.paths.project_root);
    for (i, agent_id) in m.agent_ids.iter().enumerate() {
        let row_idx = 2 + i;
        let checked = if m.selected_agents.contains(agent_id) {
            "[x]"
        } else {
            "[ ]"
        };
        let agent = &app.config.agents[agent_id];
        let detected = app
            .agents_presence
            .get(agent_id)
            .is_some_and(|p| p.detected);
        let badge = if detected { " (detected)" } else { "" };
        let dest = shorten_home(&agent.target_dir(&resolved_scope));
        lines.push(Line::from(vec![
            Span::styled(format!("{}{checked} ", ptr(row_idx)), row_style(row_idx)),
            Span::styled(format!("{:<26}", agent.display_name), row_style(row_idx)),
            Span::styled(format!("{dest}{badge}"), Theme::muted()),
        ]));
    }

    let confirm_idx = m.confirm_row();
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("{}[ Confirm & Deploy ]", ptr(confirm_idx)),
        if m.cursor == confirm_idx {
            Style::default()
                .fg(Theme::SUCCESS)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Theme::TEXT)
        },
    )));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Up/Down: move  •  Space/Left/Right: toggle  •  Enter: browse/deploy  •  Esc: cancel",
        Theme::muted(),
    )));

    let p = Paragraph::new(lines)
        .block(modal_block("Deploy Skill(s)", Theme::ACCENT))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_migrate(f: &mut Frame, _app: &App, m: &MigrateModal) {
    let area = centered_rect(64, 42, f.area());
    f.render_widget(Clear, area);

    let mut lines = vec![
        Line::from(vec![
            Span::styled("Skill: ", Theme::muted()),
            Span::styled(&m.skill_name, Style::default().fg(Theme::ACCENT)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                if m.cursor == 0 { "▸ Direction: " } else { "  Direction: " },
                if m.cursor == 0 {
                    Theme::title_active()
                } else {
                    Style::default().fg(Theme::TEXT)
                },
            ),
            Span::styled(m.direction.label(), Style::default().fg(Theme::WARNING)),
        ]),
    ];

    if m.direction == MigrateDirection::CurrentProjectToSelectedProject {
        let target = m
            .custom_project_dir
            .as_deref()
            .map(shorten_home)
            .unwrap_or_else(|| "<Press Enter on Direction to browse>".to_string());
        lines.push(Line::from(vec![
            Span::styled("  Destination: ", Theme::muted()),
            Span::styled(target, Style::default().fg(Theme::SUCCESS)),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        if m.cursor == 1 {
            "▸ [ Confirm Migration ]"
        } else {
            "  [ Confirm Migration ]"
        },
        if m.cursor == 1 {
            Theme::badge_project()
        } else {
            Style::default().fg(Theme::TEXT)
        },
    )));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Space/Arrows: switch direction  •  Enter: browse or confirm  •  Esc: cancel",
        Theme::muted(),
    )));

    let p = Paragraph::new(lines)
        .block(modal_block("Migrate Skill Scope", Theme::ACCENT))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_dir_browser(f: &mut Frame, b: &DirBrowserModal) {
    let area = centered_rect(68, 70, f.area());
    f.render_widget(Clear, area);

    let block = modal_block(
        &format!("Select Project Directory: {}", shorten_home(&b.current_dir)),
        Theme::ACCENT,
    );
    let inner = block.inner(area);
    f.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(2)])
        .split(inner);

    let items: Vec<ListItem> = b
        .entries
        .iter()
        .map(|p| {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("dir");
            ListItem::new(format!("📁 {name}"))
        })
        .collect();

    let list = List::new(items)
        .highlight_style(Theme::selected_row())
        .highlight_symbol("▸ ");
    let mut state = ListState::default();
    if !b.entries.is_empty() {
        state.select(Some(b.selected));
    }
    f.render_stateful_widget(list, chunks[0], &mut state);

    let footer = Paragraph::new(Line::from(Span::styled(
        "Enter: open folder  •  Backspace/h: parent  •  Space/s: select current folder  •  Esc: back",
        Theme::muted(),
    )));
    f.render_widget(footer, chunks[1]);
}

fn render_confirm(f: &mut Frame, c: &ConfirmModal) {
    let area = centered_rect(60, 42, f.area());
    f.render_widget(Clear, area);

    let mut lines: Vec<Line> = c
        .summary_lines
        .iter()
        .map(|l| Line::from(Span::styled(l.clone(), Style::default().fg(Theme::TEXT))))
        .collect();
    lines.push(Line::from(""));

    let yes_style = if c.selected_yes {
        Style::default()
            .fg(Theme::DANGER)
            .add_modifier(Modifier::BOLD | Modifier::REVERSED)
    } else {
        Style::default().fg(Theme::DANGER)
    };
    let no_style = if !c.selected_yes {
        Style::default()
            .fg(Theme::TEXT)
            .add_modifier(Modifier::BOLD | Modifier::REVERSED)
    } else {
        Theme::muted()
    };

    lines.push(Line::from(vec![
        Span::styled("  [ Yes (y) ]  ", yes_style),
        Span::raw("   "),
        Span::styled("  [ No (n) ]  ", no_style),
    ]));

    let p = Paragraph::new(lines)
        .block(modal_block(&c.title, Theme::WARNING))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_conflict(f: &mut Frame, c: &ConflictModal) {
    let area = centered_rect(68, 56, f.area());
    f.render_widget(Clear, area);

    let mut lines = vec![
        Line::from(Span::styled(
            "Unmanaged file(s) already exist at target destination(s):",
            Style::default()
                .fg(Theme::WARNING)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
    ];

    for conflict in c.conflicts.iter().take(6) {
        lines.push(Line::from(vec![
            Span::styled(format!("• [{}] ", conflict.agent_id), Theme::badge_global()),
            Span::styled(shorten_home(&conflict.target_path), Style::default().fg(Theme::TEXT)),
        ]));
    }
    if c.conflicts.len() > 6 {
        lines.push(Line::from(Span::styled(
            format!("  ...and {} more", c.conflicts.len() - 6),
            Theme::muted(),
        )));
    }

    lines.push(Line::from(""));
    let opts = ["Backup & Overwrite", "Skip Existing", "Abort"];
    let mut btn_spans = Vec::new();
    for (idx, label) in opts.iter().enumerate() {
        let style = if c.selected_option == idx {
            Style::default()
                .fg(Theme::ACCENT)
                .add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else {
            Style::default().fg(Theme::TEXT)
        };
        btn_spans.push(Span::styled(format!("  [ {label} ]  "), style));
        btn_spans.push(Span::raw(" "));
    }
    lines.push(Line::from(btn_spans));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Left/Right/Tab: choose action  •  Enter: apply  •  Esc: abort",
        Theme::muted(),
    )));

    let p = Paragraph::new(lines)
        .block(modal_block("Overwrite Protection Alert", Theme::WARNING))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}
