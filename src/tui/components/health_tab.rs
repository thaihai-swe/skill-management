use crate::paths::shorten_home;
use crate::tui::app::{App, HealthItem};
use ratatui::layout::{Constraint, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState, Wrap};
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(t.border_active())
        .title(Span::styled(
            " HEALTH & MAINTENANCE — [Enter] Fix / Sync / Adopt, [h] Heal All, [v] Sync All ",
            t.title_active(),
        ));
    let inner = block.inner(area);

    let items = app.health_items();
    if items.is_empty() {
        f.render_widget(block, area);
        app.regions.list_rows = Rect::default();
        let msg = Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled(
                "✓ Everything looks healthy!",
                Style::default().fg(t.success).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                "No broken symlinks, no drifted Copy-mode deployments, and no unmanaged skills on disk.",
                t.muted(),
            )),
        ])
        .wrap(Wrap { trim: true });
        f.render_widget(msg, inner);
        return;
    }

    app.regions.list_rows = Rect {
        x: inner.x,
        y: inner.y.saturating_add(1),
        width: inner.width,
        height: inner.height.saturating_sub(1),
    };

    let header = Row::new(vec![
        Cell::from("Type"),
        Cell::from("Skill"),
        Cell::from("Agent"),
        Cell::from("Action"),
        Cell::from("Target Path"),
    ])
    .style(Style::default().fg(t.accent).add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = items
        .iter()
        .map(|item| match item {
            HealthItem::BrokenLink(b) => Row::new(vec![
                Cell::from(Span::styled("Broken Link", t.badge_broken())),
                Cell::from(b.skill_name.clone()),
                Cell::from(b.agent_id.clone()),
                Cell::from(if b.can_repoint { "Repoint" } else { "Clean up" }),
                Cell::from(shorten_home(&b.target_path)),
            ]),
            HealthItem::CopyDrift(d) => Row::new(vec![
                Cell::from(Span::styled("Copy Drift", t.badge_disabled())),
                Cell::from(d.skill_id.clone()),
                Cell::from(d.agent_id.clone()),
                Cell::from("Re-sync copy"),
                Cell::from(shorten_home(&d.target_path)),
            ]),
            HealthItem::Unmanaged(u) => Row::new(vec![
                Cell::from(Span::styled("Unmanaged", t.badge_global())),
                Cell::from(u.skill_name.clone()),
                Cell::from(u.agent_id.clone()),
                Cell::from("Adopt into source"),
                Cell::from(shorten_home(&u.path)),
            ]),
        })
        .collect();

    let widths = [
        Constraint::Length(13),
        Constraint::Length(22),
        Constraint::Length(16),
        Constraint::Length(18),
        Constraint::Min(20),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .block(block)
        .row_highlight_style(t.selected_row());
    let mut state = TableState::default();
    state.select(Some(app.selected_health_idx));
    f.render_stateful_widget(table, area, &mut state);
}
