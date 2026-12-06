use crate::tui::app::{App, FocusPane};
use crate::tui::markdown::render_markdown;
use crate::tui::theme::Theme;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let active = app.focus == FocusPane::Preview;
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

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(Span::styled(" PREVIEW [PgUp/PgDn] ", title_style));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let Some(skill) = app.highlighted_skill() else {
        let empty = Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled("No skill selected.", Theme::muted())),
            Line::from(Span::styled(
                "Press [+] to add a local folder or Git source.",
                Theme::muted(),
            )),
        ]);
        f.render_widget(empty, inner);
        return;
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(4), Constraint::Min(1)])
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
                Style::default()
                    .fg(Theme::ACCENT)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("  v{version}"), Theme::muted()),
            Span::styled(format!("  by {author}"), Theme::muted()),
        ]),
        Line::from(Span::styled(
            skill.metadata.description.clone(),
            Style::default().fg(Theme::TEXT),
        )),
        Line::from(vec![
            Span::styled("Tags: ", Theme::muted()),
            Span::styled(tags_str, Style::default().fg(Theme::WARNING)),
        ]),
        Line::from(Span::styled("─".repeat(inner.width as usize), Theme::muted())),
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
