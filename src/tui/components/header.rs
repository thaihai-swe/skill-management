use crate::paths::shorten_home;
use crate::tui::app::App;
use crate::tui::theme::Theme;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let project_display = shorten_home(&app.paths.project_root);
    let active_agents: usize = app
        .agents_presence
        .values()
        .filter(|a| a.enabled && a.detected)
        .count();
    let total_enabled: usize = app.agents_presence.values().filter(|a| a.enabled).count();

    let mut spans = vec![
        Span::styled(
            " [asm] ",
            Style::default()
                .fg(Theme::ACCENT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "Universal AI Agent Skill Manager",
            Style::default().fg(Theme::TEXT).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  │  ", Theme::muted()),
        Span::styled("Project: ", Theme::muted()),
        Span::styled(project_display, Style::default().fg(Theme::SUCCESS)),
        Span::styled("  │  ", Theme::muted()),
        Span::styled(
            format!("Agents: {active_agents}/{total_enabled} detected"),
            Style::default().fg(Theme::TEXT),
        ),
    ];

    if !app.broken_links.is_empty() {
        spans.push(Span::styled("  │  ", Theme::muted()));
        spans.push(Span::styled(
            format!("[!] {} Broken Link(s) [h]", app.broken_links.len()),
            Theme::badge_broken(),
        ));
    }

    let header = Paragraph::new(Line::from(spans)).style(Theme::header_bar());
    f.render_widget(header, area);
}
