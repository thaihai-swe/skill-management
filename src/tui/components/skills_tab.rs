use crate::tui::app::App;
use crate::tui::markdown::render_markdown;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState, Wrap};
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &mut App) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(4)])
        .split(area);

    render_filter_bar(f, rows[0], app);

    if area.width < 95 {
        let panes = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
            .split(rows[1]);
        render_skills_list(f, panes[0], app);
        render_preview(f, panes[1], app);
    } else {
        let panes = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
            .split(rows[1]);
        render_skills_list(f, panes[0], app);
        render_preview(f, panes[1], app);
    }
}

fn render_filter_bar(f: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let source_label = app.active_source_filter().unwrap_or("All Sources");
    let search_label = if app.search_query.is_empty() {
        "press / to type".to_string()
    } else {
        app.search_query.clone()
    };

    let line = Line::from(vec![
        Span::styled(" Source [c]: ", t.muted()),
        Span::styled(
            format!("{source_label} "),
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │  Filter [f]: ", t.muted()),
        Span::styled(
            format!("{} ", app.status_filter.label()),
            Style::default().fg(t.warning).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │  Search [/]: ", t.muted()),
        Span::styled(
            search_label,
            if app.search_query.is_empty() {
                t.muted()
            } else {
                Style::default().fg(t.text).add_modifier(Modifier::BOLD)
            },
        ),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

fn render_skills_list(f: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let visible_count = app.visible_skills().len();
    let title = format!(" SKILLS ({visible_count}) — [Enter] Actions, [Space] Multi-select ");

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(t.border_active())
        .title(Span::styled(title, t.title_active()));
    let inner = block.inner(area);

    if app.registry.sources.is_empty() {
        f.render_widget(block, area);
        app.regions.list_rows = Rect::default();
        let has_fixtures = app.paths.project_root.join("fixtures/skills").is_dir();
        let mut lines = vec![
            Line::from(""),
            Line::from(Span::styled(
                "No skill sources registered yet.",
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(vec![
                Span::styled("  1. Press [+] ", Style::default().fg(t.accent)),
                Span::styled("to add a local folder or Git repo URL", Style::default().fg(t.text)),
            ]),
        ];
        if has_fixtures {
            lines.push(Line::from(vec![
                Span::styled("  2. Press [F3] ", Style::default().fg(t.success)),
                Span::styled("to load ./fixtures/skills right away", Style::default().fg(t.text)),
            ]));
        }
        lines.push(Line::from(vec![
            Span::styled("  3. Press [5] ", Style::default().fg(t.warning)),
            Span::styled("to enable/configure target agents", Style::default().fg(t.text)),
        ]));
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
        return;
    }

    app.regions.list_rows = Rect {
        x: inner.x,
        y: inner.y.saturating_add(1),
        width: inner.width,
        height: inner.height.saturating_sub(1),
    };

    let visible = app.visible_skills();
    let header = Row::new(vec![
        Cell::from(" "),
        Cell::from("Skill"),
        Cell::from("Source"),
        Cell::from("Status"),
        Cell::from("Mode"),
    ])
    .style(Style::default().fg(t.accent).add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = visible
        .iter()
        .map(|(skill, summary)| {
            let checked = if app.checked_skills.contains(&skill.qualified_id) {
                "[x]"
            } else {
                "[ ]"
            };
            let star = if app.is_skill_recommended(skill) {
                "★ "
            } else {
                ""
            };
            let drifted = app
                .drifted_copies
                .iter()
                .any(|d| d.skill_id == skill.qualified_id);
            let scope_text = if drifted && summary.broken_links == 0 {
                format!("{} Δ", summary.scope_label())
            } else {
                summary.scope_label()
            };
            let scope_style = if summary.broken_links > 0 {
                t.badge_broken()
            } else if drifted {
                Style::default().fg(t.warning).add_modifier(Modifier::BOLD)
            } else if summary.is_deployed_project() {
                t.badge_project()
            } else if summary.is_deployed_global() {
                t.badge_global()
            } else if summary.is_disabled_only() {
                t.badge_disabled()
            } else {
                t.muted()
            };

            Row::new(vec![
                Cell::from(checked),
                Cell::from(format!("{star}{}", skill.display_name)),
                Cell::from(skill.source_alias.clone()),
                Cell::from(Span::styled(scope_text, scope_style)),
                Cell::from(Span::styled(summary.mode_label(), t.muted())),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(4),
        Constraint::Percentage(40),
        Constraint::Percentage(22),
        Constraint::Length(12),
        Constraint::Length(10),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .block(block)
        .row_highlight_style(t.selected_row());

    let mut state = TableState::default();
    if !visible.is_empty() {
        state.select(Some(app.selected_skill_idx));
    }
    f.render_stateful_widget(table, area, &mut state);
}

fn render_preview(f: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    app.regions.preview_pane = area;

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(t.border_inactive())
        .title(Span::styled(" PREVIEW [PgUp/PgDn] ", t.title_inactive()));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let Some(skill) = app.highlighted_skill() else {
        let empty = Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled("Select a skill to inspect its SKILL.md.", t.muted())),
        ])
        .wrap(Wrap { trim: true });
        f.render_widget(empty, inner);
        return;
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(5), Constraint::Min(1)])
        .split(inner);

    let tags_str = if skill.metadata.tags.is_empty() {
        "-".to_string()
    } else {
        skill.metadata.tags.join(", ")
    };
    let version = skill.metadata.version.as_deref().unwrap_or("-");
    let author = skill.metadata.author.as_deref().unwrap_or("-");

    let meta_lines = vec![
        Line::from(vec![
            Span::styled(
                skill.metadata.name.clone(),
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("  v{version}  by {author}"), t.muted()),
        ]),
        Line::from(Span::styled(
            skill.metadata.description.clone(),
            Style::default().fg(t.text),
        )),
        Line::from(vec![
            Span::styled("Tags: ", t.muted()),
            Span::styled(tags_str, Style::default().fg(t.warning)),
        ]),
        Line::from(Span::styled(
            "[Enter] Action Menu  •  [a] Deploy  •  [d] Toggle  •  [m] Migrate  •  [r] Remove",
            Style::default().fg(t.accent),
        )),
        Line::from(Span::styled("─".repeat(inner.width as usize), t.muted())),
    ];

    f.render_widget(
        Paragraph::new(meta_lines).wrap(Wrap { trim: true }),
        chunks[0],
    );

    let md_lines = render_markdown(&skill.raw_content);
    let md_widget = Paragraph::new(md_lines)
        .wrap(Wrap { trim: false })
        .scroll((app.preview_scroll, 0));
    f.render_widget(md_widget, chunks[1]);
}
