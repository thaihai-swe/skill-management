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
            " PROFILES — [n] Save Selection, [Enter] Apply to Project, [r] Delete ",
            t.title_active(),
        ));
    let inner = block.inner(area);

    let names = app.profile_names();
    if names.is_empty() {
        f.render_widget(block, area);
        app.regions.list_rows = Rect::default();
        let msg = Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled("No saved profiles yet.", t.muted())),
            Line::from(Span::styled(
                "Go to [1] Skills, select/check skills with [Space], then press [3] -> [n] to save a reusable bundle.",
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
        Cell::from("Profile"),
        Cell::from("Skills"),
        Cell::from("Description"),
        Cell::from("Included Skills"),
    ])
    .style(Style::default().fg(t.accent).add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = names
        .iter()
        .map(|name| {
            let p = &app.config.profiles[name];
            Row::new(vec![
                Cell::from(name.clone()),
                Cell::from(format!("{}", p.skills.len())),
                Cell::from(p.description.clone()),
                Cell::from(p.skills.join(", ")),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(20),
        Constraint::Length(8),
        Constraint::Percentage(30),
        Constraint::Min(20),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .block(block)
        .row_highlight_style(t.selected_row());
    let mut state = TableState::default();
    state.select(Some(app.selected_profile_idx));
    f.render_stateful_widget(table, area, &mut state);
}
