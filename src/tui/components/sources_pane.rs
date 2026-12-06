use crate::core::SourceScope;
use crate::tui::app::{App, FocusPane};
use crate::tui::theme::Theme;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let active = app.focus == FocusPane::Sources;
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

    let mut items = Vec::with_capacity(app.registry.sources.len() + 1);
    items.push(ListItem::new(Line::from(vec![
        Span::styled("All Sources ", Style::default().fg(Theme::TEXT)),
        Span::styled(format!("({})", app.catalog.skills.len()), Theme::muted()),
    ])));

    for src in &app.registry.sources {
        let scope_tag = match src.scope {
            SourceScope::Global => Span::styled("[G] ", Theme::badge_global()),
            SourceScope::Project => Span::styled("[P] ", Theme::badge_project()),
        };
        let alias_style = if src.enabled {
            Style::default().fg(Theme::TEXT)
        } else {
            Theme::muted()
        };
        let mut spans = vec![scope_tag, Span::styled(src.alias.clone(), alias_style)];
        if !src.enabled {
            spans.push(Span::styled(" (off)", Theme::muted()));
        }
        items.push(ListItem::new(Line::from(spans)));
    }

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(Span::styled(" SOURCES [Tab] ", title_style));

    let list = List::new(items)
        .block(block)
        .highlight_style(Theme::selected_row())
        .highlight_symbol("▸ ");

    let mut state = ListState::default();
    state.select(Some(app.selected_source_idx));
    f.render_stateful_widget(list, area, &mut state);
}
