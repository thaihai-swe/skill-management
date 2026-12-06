use crate::tui::app::App;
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
            " SOURCES — [+] Add, [s] Sync All, [Enter/Space] Toggle, [r] Remove ",
            t.title_active(),
        ));
    let inner = block.inner(area);

    if app.registry.sources.is_empty() {
        f.render_widget(block, area);
        app.regions.list_rows = Rect::default();
        let msg = Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled("No sources registered.", t.muted())),
            Line::from(Span::styled(
                "Press [+] or [n] to add a local folder or Git repository.",
                Style::default().fg(t.text),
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
        Cell::from("Alias"),
        Cell::from("Scope"),
        Cell::from("Type"),
        Cell::from("State"),
        Cell::from("Location"),
    ])
    .style(Style::default().fg(t.accent).add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = app
        .registry
        .sources
        .iter()
        .map(|s| {
            let state = if s.enabled { "enabled" } else { "disabled" };
            let state_style = if s.enabled {
                t.badge_project()
            } else {
                t.badge_disabled()
            };
            Row::new(vec![
                Cell::from(s.alias.clone()),
                Cell::from(s.scope.label()),
                Cell::from(s.kind.label()),
                Cell::from(Span::styled(state, state_style)),
                Cell::from(s.uri.clone()),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(20),
        Constraint::Length(10),
        Constraint::Length(12),
        Constraint::Length(10),
        Constraint::Min(20),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .block(block)
        .row_highlight_style(t.selected_row());
    let mut state = TableState::default();
    state.select(Some(app.selected_source_idx));
    f.render_stateful_widget(table, area, &mut state);
}
