use crate::tui::app::App;
use crate::tui::theme::Theme;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    let search_line = if app.search_active {
        Line::from(vec![
            Span::styled(
                " Search: ",
                Style::default()
                    .fg(Theme::ACCENT)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{}▏", app.search_query),
                Style::default().fg(Theme::TEXT),
            ),
            Span::styled("   (Enter: keep, Esc: clear)", Theme::muted()),
        ])
    } else if !app.search_query.is_empty() {
        Line::from(vec![
            Span::styled(" Filter: ", Style::default().fg(Theme::WARNING)),
            Span::styled(app.search_query.clone(), Style::default().fg(Theme::TEXT)),
            Span::styled("   ([Esc] clear, [/] edit)", Theme::muted()),
        ])
    } else if let Some((msg, is_err)) = &app.status_message {
        let style = if *is_err {
            Style::default().fg(Theme::DANGER).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Theme::SUCCESS)
        };
        Line::from(Span::styled(format!(" {msg}"), style))
    } else {
        Line::from(Span::styled(
            " Search: press [/] to fuzzy-filter by name, tags, description, or source",
            Theme::muted(),
        ))
    };

    f.render_widget(Paragraph::new(search_line), rows[0]);

    let hints = Line::from(vec![
        hint("[?]", "Help "),
        hint("[/]", "Search "),
        hint("[Space]", "Select "),
        hint("[a]", "Deploy "),
        hint("[d]", "Toggle "),
        hint("[r]", "Remove "),
        hint("[m]", "Migrate "),
        hint("[s]", "Sync "),
        hint("[+]", "Add Src "),
        hint("[q]", "Quit"),
    ]);

    f.render_widget(Paragraph::new(hints).style(Theme::header_bar()), rows[1]);
}

fn hint<'a>(key: &'a str, label: &'a str) -> Span<'a> {
    Span::styled(
        format!(" {key} {label}"),
        Style::default().fg(Theme::ACCENT),
    )
}
