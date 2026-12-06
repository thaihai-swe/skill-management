use crate::config::DeploymentMode;
use crate::core::SourceScope;
use crate::paths::shorten_home;
use crate::tui::app::App;
use crate::tui::modals::state::{
    ActiveModal, AddSourceField, AddSourceModal, ConfirmModal, ConflictModal, DeployModal,
    DeployScopeChoice, DirBrowserModal, MigrateDirection, MigrateModal, NewProfileModal,
    SkillMenuModal,
};
use crate::tui::theme::ThemePalette;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

pub fn render_active_modal(f: &mut Frame, app: &App) {
    let t = &app.theme;
    match &app.modal {
        ActiveModal::None => {}
        ActiveModal::Help => render_help(f, t),
        ActiveModal::Details => render_details(f, app),
        ActiveModal::SkillMenu(m) => render_skill_menu(f, t, m),
        ActiveModal::NewProfile(p) => render_new_profile(f, t, p),
        ActiveModal::AddSource(m) => render_add_source(f, t, m),
        ActiveModal::Deploy(m) => render_deploy(f, app, m),
        ActiveModal::Migrate(m) => render_migrate(f, t, m),
        ActiveModal::DirBrowser(b) => render_dir_browser(f, t, b),
        ActiveModal::Confirm(c) => render_confirm(f, t, c),
        ActiveModal::Conflict(c) => render_conflict(f, t, c),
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

fn modal_block(title: &str, border_color: Color, t: &ThemePalette) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color))
        .style(Style::default().bg(t.surface))
        .title(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(border_color)
                .add_modifier(Modifier::BOLD),
        ))
}

fn render_skill_menu(f: &mut Frame, t: &ThemePalette, menu: &SkillMenuModal) {
    let area = centered_rect(54, 42, f.area());
    f.render_widget(Clear, area);

    let mut lines = vec![
        Line::from(Span::styled(
            format!("Choose an action for {}:", menu.title),
            t.muted(),
        )),
        Line::from(""),
    ];

    for (idx, label) in SkillMenuModal::ITEMS.iter().enumerate() {
        let selected = menu.cursor == idx;
        let ptr = if selected { "▸ " } else { "  " };
        let style = if selected {
            Style::default()
                .fg(if idx == 4 { t.danger } else { t.accent })
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(t.text)
        };
        lines.push(Line::from(Span::styled(format!("{ptr}{label}"), style)));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Up/Down: choose  •  Enter: run  •  Esc: cancel",
        t.muted(),
    )));

    let p = Paragraph::new(lines)
        .block(modal_block("Skill Actions", t.accent, t))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_new_profile(f: &mut Frame, t: &ThemePalette, p_modal: &NewProfileModal) {
    let area = centered_rect(58, 36, f.area());
    f.render_widget(Clear, area);

    let mut lines = vec![
        Line::from(Span::styled(
            format!("Saving {} skill(s) into a reusable profile:", p_modal.skill_ids.len()),
            t.muted(),
        )),
        Line::from(Span::styled(
            p_modal.skill_ids.join(", "),
            Style::default().fg(t.accent),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("Profile Name: ", Style::default().fg(t.text)),
            Span::styled(format!("{}▏", p_modal.name), Style::default().fg(t.success)),
        ]),
        Line::from(""),
        Line::from(Span::styled("Enter: save  •  Esc: cancel", t.muted())),
    ];
    if let Some(err) = &p_modal.error {
        lines.push(Line::from(Span::styled(
            format!("Error: {err}"),
            Style::default().fg(t.danger),
        )));
    }

    let p = Paragraph::new(lines)
        .block(modal_block("New Skill Profile", t.accent, t))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_help(f: &mut Frame, t: &ThemePalette) {
    let area = centered_rect(70, 74, f.area());
    f.render_widget(Clear, area);

    let rows = vec![
        ("1 - 5 / Tab / Click", "Switch between Skills, Sources, Profiles, Health, and Settings"),
        ("↑ / ↓ or j / k", "Move cursor in the active list"),
        ("Enter", "Open Skill Action Menu (or activate item in current tab)"),
        ("Space", "Check/uncheck skill for multi-select (in [1] Skills)"),
        ("/", "Search skills by name, tag, description, or source"),
        ("f / c", "Cycle status filter / Cycle source filter (in [1] Skills)"),
        ("+ / F2 / F3", "Add a new source (F3: quick-load ./fixtures/skills)"),
        ("a / d / m / r", "Quick shortcuts: Deploy, Toggle, Migrate, Remove"),
        ("PgUp / PgDn", "Scroll SKILL.md markdown preview"),
        ("? / q / Ctrl+c", "Show this help / Quit"),
    ];

    let lines: Vec<Line> = rows
        .into_iter()
        .map(|(k, desc)| {
            Line::from(vec![
                Span::styled(
                    format!("{k:<22}"),
                    Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
                ),
                Span::styled(desc, Style::default().fg(t.text)),
            ])
        })
        .collect();

    let p = Paragraph::new(lines)
        .block(modal_block("Controls & Shortcuts (Esc to close)", t.accent, t))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_details(f: &mut Frame, app: &App) {
    let t = &app.theme;
    let area = centered_rect(72, 74, f.area());
    f.render_widget(Clear, area);

    let Some(skill) = app.highlighted_skill() else {
        return;
    };
    let mut lines = vec![
        Line::from(vec![
            Span::styled("Skill ID:     ", t.muted()),
            Span::styled(&skill.qualified_id, Style::default().fg(t.accent)),
        ]),
        Line::from(vec![
            Span::styled("Source Path:  ", t.muted()),
            Span::styled(shorten_home(&skill.dir_path), Style::default().fg(t.text)),
        ]),
        Line::from(vec![
            Span::styled("Description:  ", t.muted()),
            Span::styled(&skill.metadata.description, Style::default().fg(t.text)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Managed Deployments:",
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        )),
    ];

    let records = app.store.records_for_skill(&skill.qualified_id, &skill.name);
    if records.is_empty() {
        lines.push(Line::from(Span::styled("  (none)", t.muted())));
    } else {
        for rec in records {
            let status = if rec.enabled { "ENABLED" } else { "DISABLED" };
            let status_style = if rec.enabled {
                t.badge_project()
            } else {
                t.badge_disabled()
            };
            lines.push(Line::from(vec![
                Span::styled(format!("  • {:<16} ", rec.agent_id), Style::default().fg(t.text)),
                Span::styled(format!("[{:<7}] ", rec.scope.label()), t.badge_global()),
                Span::styled(format!("[{:<7}] ", rec.mode), t.muted()),
                Span::styled(format!("{status:<9} "), status_style),
                Span::styled(shorten_home(&rec.target_path), t.muted()),
            ]));
        }
    }

    let p = Paragraph::new(lines)
        .block(modal_block("Skill Details (Esc / Enter to close)", t.accent, t))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_add_source(f: &mut Frame, t: &ThemePalette, m: &AddSourceModal) {
    let area = centered_rect(64, 50, f.area());
    f.render_widget(Clear, area);

    let field_style = |active: bool| {
        if active {
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(t.text)
        }
    };
    let cursor = |active: bool| if active { "▸ " } else { "  " };

    let mut lines = vec![
        Line::from(Span::styled(
            "Register a Local Folder, Local Git Repo, or Remote Git URL:",
            t.muted(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                format!("{}Path / URL:   ", cursor(m.field == AddSourceField::Uri)),
                field_style(m.field == AddSourceField::Uri),
            ),
            Span::styled(
                if m.uri.is_empty() {
                    "<./fixtures/skills or https://github.com/...>".to_string()
                } else {
                    m.uri.clone()
                },
                if m.uri.is_empty() {
                    t.muted()
                } else {
                    Style::default().fg(t.text)
                },
            ),
        ]),
        Line::from(vec![
            Span::styled(
                format!("{}Alias:        ", cursor(m.field == AddSourceField::Alias)),
                field_style(m.field == AddSourceField::Alias),
            ),
            Span::styled(
                if m.alias.is_empty() {
                    "<auto-suggested from path/URL if blank>".to_string()
                } else {
                    m.alias.clone()
                },
                if m.alias.is_empty() {
                    t.muted()
                } else {
                    Style::default().fg(t.text)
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
                Style::default().fg(t.text),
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
            t.muted(),
        )),
    ];

    if let Some(err) = &m.error {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("Error: {err}"),
            Style::default().fg(t.danger),
        )));
    }

    let p = Paragraph::new(lines)
        .block(modal_block("Add Skill Source", t.accent, t))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_deploy(f: &mut Frame, app: &App, m: &DeployModal) {
    let t = &app.theme;
    let area = centered_rect(68, 72, f.area());
    f.render_widget(Clear, area);

    let row_style = |idx: usize| {
        if m.cursor == idx {
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(t.text)
        }
    };
    let ptr = |idx: usize| if m.cursor == idx { "▸ " } else { "  " };

    let mut lines = vec![
        Line::from(vec![
            Span::styled("Deploying: ", t.muted()),
            Span::styled(
                m.skill_ids.join(", "),
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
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
            Span::styled("          Target Root: ", t.muted()),
            Span::styled(dir_label, Style::default().fg(t.success)),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Target Agents (Space to toggle, configure more in [5] Settings):",
        t.muted(),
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
        let dest = shorten_home(&agent.target_dir(&resolved_scope));
        lines.push(Line::from(vec![
            Span::styled(format!("{}{checked} ", ptr(row_idx)), row_style(row_idx)),
            Span::styled(format!("{:<28}", agent.display_name), row_style(row_idx)),
            Span::styled(dest, t.muted()),
        ]));
    }

    let confirm_idx = m.confirm_row();
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("{}[ Confirm & Deploy ]", ptr(confirm_idx)),
        if m.cursor == confirm_idx {
            Style::default().fg(t.success).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(t.text)
        },
    )));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Up/Down: move  •  Space: toggle  •  Enter: browse/deploy  •  Esc: cancel",
        t.muted(),
    )));

    let p = Paragraph::new(lines)
        .block(modal_block("Deploy Skill(s)", t.accent, t))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_migrate(f: &mut Frame, t: &ThemePalette, m: &MigrateModal) {
    let area = centered_rect(64, 42, f.area());
    f.render_widget(Clear, area);

    let mut lines = vec![
        Line::from(vec![
            Span::styled("Skill: ", t.muted()),
            Span::styled(&m.skill_name, Style::default().fg(t.accent)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                if m.cursor == 0 { "▸ Direction: " } else { "  Direction: " },
                if m.cursor == 0 {
                    t.title_active()
                } else {
                    Style::default().fg(t.text)
                },
            ),
            Span::styled(m.direction.label(), Style::default().fg(t.warning)),
        ]),
    ];

    if m.direction == MigrateDirection::CurrentProjectToSelectedProject {
        let target = m
            .custom_project_dir
            .as_deref()
            .map(shorten_home)
            .unwrap_or_else(|| "<Press Enter on Direction to browse>".to_string());
        lines.push(Line::from(vec![
            Span::styled("  Destination: ", t.muted()),
            Span::styled(target, Style::default().fg(t.success)),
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
            t.badge_project()
        } else {
            Style::default().fg(t.text)
        },
    )));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Space/Arrows: switch direction  •  Enter: browse or confirm  •  Esc: cancel",
        t.muted(),
    )));

    let p = Paragraph::new(lines)
        .block(modal_block("Migrate Skill Scope", t.accent, t))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_dir_browser(f: &mut Frame, t: &ThemePalette, b: &DirBrowserModal) {
    let area = centered_rect(68, 70, f.area());
    f.render_widget(Clear, area);

    let block = modal_block(
        &format!("Select Project Directory: {}", shorten_home(&b.current_dir)),
        t.accent,
        t,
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
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("dir");
            ListItem::new(format!("📁 {name}"))
        })
        .collect();

    let list = List::new(items)
        .highlight_style(t.selected_row())
        .highlight_symbol("▸ ");
    let mut state = ListState::default();
    if !b.entries.is_empty() {
        state.select(Some(b.selected));
    }
    f.render_stateful_widget(list, chunks[0], &mut state);

    let footer = Paragraph::new(Line::from(Span::styled(
        "Enter: open folder  •  Backspace/h: parent  •  Space/s: select current folder  •  Esc: back",
        t.muted(),
    )));
    f.render_widget(footer, chunks[1]);
}

fn render_confirm(f: &mut Frame, t: &ThemePalette, c: &ConfirmModal) {
    let area = centered_rect(60, 42, f.area());
    f.render_widget(Clear, area);

    let mut lines: Vec<Line> = c
        .summary_lines
        .iter()
        .map(|l| Line::from(Span::styled(l.clone(), Style::default().fg(t.text))))
        .collect();
    lines.push(Line::from(""));

    let yes_style = if c.selected_yes {
        Style::default()
            .fg(t.danger)
            .add_modifier(Modifier::BOLD | Modifier::REVERSED)
    } else {
        Style::default().fg(t.danger)
    };
    let no_style = if !c.selected_yes {
        Style::default()
            .fg(t.text)
            .add_modifier(Modifier::BOLD | Modifier::REVERSED)
    } else {
        t.muted()
    };

    lines.push(Line::from(vec![
        Span::styled("  [ Yes (y) ]  ", yes_style),
        Span::raw("   "),
        Span::styled("  [ No (n) ]  ", no_style),
    ]));

    let p = Paragraph::new(lines)
        .block(modal_block(&c.title, t.warning, t))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

fn render_conflict(f: &mut Frame, t: &ThemePalette, c: &ConflictModal) {
    let area = centered_rect(68, 56, f.area());
    f.render_widget(Clear, area);

    let mut lines = vec![
        Line::from(Span::styled(
            "Unmanaged file(s) already exist at target destination(s):",
            Style::default().fg(t.warning).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
    ];

    for conflict in c.conflicts.iter().take(6) {
        lines.push(Line::from(vec![
            Span::styled(format!("• [{}] ", conflict.agent_id), t.badge_global()),
            Span::styled(shorten_home(&conflict.target_path), Style::default().fg(t.text)),
        ]));
    }
    if c.conflicts.len() > 6 {
        lines.push(Line::from(Span::styled(
            format!("  ...and {} more", c.conflicts.len() - 6),
            t.muted(),
        )));
    }

    lines.push(Line::from(""));
    let opts = ["Backup & Overwrite", "Skip Existing", "Abort"];
    let mut btn_spans = Vec::new();
    for (idx, label) in opts.iter().enumerate() {
        let style = if c.selected_option == idx {
            Style::default()
                .fg(t.accent)
                .add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else {
            Style::default().fg(t.text)
        };
        btn_spans.push(Span::styled(format!("  [ {label} ]  "), style));
        btn_spans.push(Span::raw(" "));
    }
    lines.push(Line::from(btn_spans));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Left/Right/Tab: choose action  •  Enter: apply  •  Esc: abort",
        t.muted(),
    )));

    let p = Paragraph::new(lines)
        .block(modal_block("Overwrite Protection Alert", t.warning, t))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}
