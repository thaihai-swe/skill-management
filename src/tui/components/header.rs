use crate::paths::shorten_home;
use crate::tui::action::ActiveTab;
use crate::tui::app::App;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

const SPINNER: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub fn render(f: &mut Frame, area: Rect, app: &mut App) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    // Row 1: App title, active project, stack, sync spinner
    let t = &app.theme;
    let project_display = shorten_home(&app.paths.project_root);
    let mut top_spans = vec![
        Span::styled(
            " [asm] ",
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled("Skill Manager", Style::default().fg(t.text).add_modifier(Modifier::BOLD)),
        Span::styled("  │  ", t.muted()),
        Span::styled("Project: ", t.muted()),
        Span::styled(project_display, Style::default().fg(t.success)),
    ];

    if !app.project_tags.is_empty() {
        top_spans.push(Span::styled("  │  ", t.muted()));
        top_spans.push(Span::styled(
            format!("Stack: {}", app.project_tags.join(", ")),
            Style::default().fg(t.warning),
        ));
    }

    if app.is_syncing() {
        let frame = SPINNER[app.sync_tick % SPINNER.len()];
        top_spans.push(Span::styled("  │  ", t.muted()));
        top_spans.push(Span::styled(
            format!("{frame} Syncing..."),
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        ));
    }

    f.render_widget(Paragraph::new(Line::from(top_spans)).style(t.header_bar()), rows[0]);

    // Row 2: Clickable Tab Bar
    app.regions.tab_bar = rows[1];
    let health_count = app.broken_links.len() + app.drifted_copies.len() + app.unmanaged_skills.len();
    let mut tab_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(14),
            Constraint::Length(15),
            Constraint::Length(16),
            Constraint::Length(18),
            Constraint::Length(16),
            Constraint::Min(0),
        ])
        .split(rows[1])
        .to_vec();
    tab_chunks.truncate(5);

    for (i, tab) in ActiveTab::ALL.iter().enumerate() {
        let rect = tab_chunks[i];
        app.regions.tab_rects[i] = rect;
        let selected = app.active_tab == *tab;
        let label = match tab {
            ActiveTab::Health if health_count > 0 => {
                format!(" [{}] {} ({}) ", tab.number(), tab.label(), health_count)
            }
            ActiveTab::Sources => {
                format!(" [{}] {} ({}) ", tab.number(), tab.label(), app.registry.sources.len())
            }
            _ => format!(" [{}] {} ", tab.number(), tab.label()),
        };

        let style = if selected {
            Style::default()
                .bg(t.accent)
                .fg(ratatui::style::Color::Black)
                .add_modifier(Modifier::BOLD)
        } else if *tab == ActiveTab::Health && !app.broken_links.is_empty() {
            Style::default().bg(t.header_bg).fg(t.danger).add_modifier(Modifier::BOLD)
        } else {
            Style::default().bg(t.header_bg).fg(t.muted)
        };
        f.render_widget(Paragraph::new(label).style(style), rect);
    }

    // Fill remainder of tab bar
    let rem_x = tab_chunks[4].x.saturating_add(tab_chunks[4].width);
    if rem_x < rows[1].x.saturating_add(rows[1].width) {
        let rem_rect = Rect {
            x: rem_x,
            y: rows[1].y,
            width: rows[1].x + rows[1].width - rem_x,
            height: 1,
        };
        f.render_widget(Paragraph::new("").style(t.header_bar()), rem_rect);
    }
}
