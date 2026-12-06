use crate::tui::action::ActiveTab;
use crate::tui::app::App;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    let status_line = if app.search_active {
        Line::from(vec![
            Span::styled(
                " Search: ",
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{}▏", app.search_query), Style::default().fg(t.text)),
            Span::styled("   (Enter: keep, Esc: clear)", t.muted()),
        ])
    } else if let Some((msg, is_err)) = &app.status_message {
        let style = if *is_err {
            Style::default().fg(t.danger).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(t.success)
        };
        Line::from(Span::styled(format!(" {msg}"), style))
    } else {
        Line::from(Span::styled(
            " Tip: Use [1-5] or click tabs above • Arrow keys + [Enter] works everywhere",
            t.muted(),
        ))
    };

    f.render_widget(Paragraph::new(status_line), rows[0]);

    let hints = match app.active_tab {
        ActiveTab::Skills => Line::from(vec![
            hint("[Enter]", "Actions ", t.accent),
            hint("[Space]", "Check ", t.accent),
            hint("[/]", "Search ", t.accent),
            hint("[f]", "Filter ", t.accent),
            hint("[c]", "Source ", t.accent),
            hint("[+]", "Add Src ", t.accent),
            hint("[?]", "Help ", t.accent),
            hint("[q]", "Quit", t.accent),
        ]),
        ActiveTab::Sources => Line::from(vec![
            hint("[+ / n]", "Add Source ", t.accent),
            hint("[s]", "Sync All ", t.accent),
            hint("[Enter/Space]", "Enable/Disable ", t.accent),
            hint("[r]", "Remove ", t.accent),
            hint("[?]", "Help ", t.accent),
            hint("[q]", "Quit", t.accent),
        ]),
        ActiveTab::Profiles => Line::from(vec![
            hint("[n]", "New from Selection ", t.accent),
            hint("[Enter/a]", "Apply to Project ", t.accent),
            hint("[r]", "Delete ", t.accent),
            hint("[?]", "Help ", t.accent),
            hint("[q]", "Quit", t.accent),
        ]),
        ActiveTab::Health => Line::from(vec![
            hint("[Enter]", "Fix / Sync / Adopt Selected ", t.accent),
            hint("[h]", "Heal Broken Links ", t.accent),
            hint("[v]", "Sync All Copies ", t.accent),
            hint("[?]", "Help ", t.accent),
            hint("[q]", "Quit", t.accent),
        ]),
        ActiveTab::Settings => Line::from(vec![
            hint("[Space/Enter]", "Toggle / Cycle Setting ", t.accent),
            hint("[↑/↓]", "Navigate ", t.accent),
            hint("[?]", "Help ", t.accent),
            hint("[q]", "Quit", t.accent),
        ]),
    };

    f.render_widget(Paragraph::new(hints).style(t.header_bar()), rows[1]);
}

fn hint<'a>(key: &'a str, label: &'a str, color: ratatui::style::Color) -> Span<'a> {
    Span::styled(format!(" {key} {label}"), Style::default().fg(color))
}
