use crate::tui::app::{App, FocusPane};
use crate::tui::theme::Theme;
use ratatui::layout::{Constraint, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, Borders, Cell, Row, Table, TableState};
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let active = app.focus == FocusPane::Skills;
    let border_style = if active {
        Theme::border_active()
    } else {
        Theme::border_inactive()
    };
    let title_style = if active {
        Theme::title_active()
    } else {
        Theme::title_inactive()
    };

    let visible = app.visible_skills();
    let title = format!(
        " SKILLS ({}) [Filter: {} (f)] ",
        visible.len(),
        app.status_filter.label()
    );

    let header = Row::new(vec![
        Cell::from(" "),
        Cell::from("Skill"),
        Cell::from("Source"),
        Cell::from("Scope"),
        Cell::from("Mode"),
    ])
    .style(
        Style::default()
            .fg(Theme::ACCENT)
            .add_modifier(Modifier::BOLD),
    );

    let rows: Vec<Row> = visible
        .iter()
        .map(|(skill, summary)| {
            let checked = if app.checked_skills.contains(&skill.qualified_id) {
                "[x]"
            } else {
                "[ ]"
            };
            let scope_text = summary.scope_label();
            let scope_style = if summary.broken_links > 0 {
                Theme::badge_broken()
            } else if summary.is_deployed_project() {
                Theme::badge_project()
            } else if summary.is_deployed_global() {
                Theme::badge_global()
            } else if summary.is_disabled_only() {
                Theme::badge_disabled()
            } else {
                Theme::muted()
            };

            let mode_text = summary.mode_label();

            Row::new(vec![
                Cell::from(checked),
                Cell::from(skill.display_name.clone()),
                Cell::from(skill.source_alias.clone()),
                Cell::from(Span::styled(scope_text, scope_style)),
                Cell::from(Span::styled(mode_text, Theme::muted())),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(4),
        Constraint::Percentage(40),
        Constraint::Percentage(22),
        Constraint::Length(11),
        Constraint::Length(10),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(border_style)
                .title(Span::styled(title, title_style)),
        )
        .row_highlight_style(Theme::selected_row());

    let mut state = TableState::default();
    if !visible.is_empty() {
        state.select(Some(app.selected_skill_idx));
    }
    f.render_stateful_widget(table, area, &mut state);
}
