use crate::tui::app::App;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(t.border_active())
        .title(Span::styled(
            " SETTINGS & AGENTS — [Space/Enter] Toggle or Cycle (auto-saves to config.json) ",
            t.title_active(),
        ));
    let inner = block.inner(area);
    app.regions.list_rows = inner;

    let mut items = vec![
        ListItem::new(Line::from(vec![
            Span::styled("Default Deployment Mode:   ", Style::default().fg(t.text)),
            Span::styled(
                format!("{}", app.config.settings.default_deployment_mode),
                Style::default().fg(t.success).add_modifier(Modifier::BOLD),
            ),
        ])),
        ListItem::new(Line::from(vec![
            Span::styled("Confirm Destructive Ops:   ", Style::default().fg(t.text)),
            Span::styled(
                format!("{}", app.config.settings.confirm_destructive_actions),
                Style::default().fg(t.warning).add_modifier(Modifier::BOLD),
            ),
        ])),
        ListItem::new(Line::from(vec![
            Span::styled("Color Theme:               ", Style::default().fg(t.text)),
            Span::styled(
                app.config.settings.theme.clone(),
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            ),
        ])),
    ];

    for id in app.agent_ids() {
        let agent = &app.config.agents[&id];
        let check = if agent.enabled { "[x]" } else { "[ ]" };
        let detected = app
            .agents_presence
            .get(&id)
            .is_some_and(|p| p.detected);
        let det_label = if detected { " (detected)" } else { "" };
        items.push(ListItem::new(Line::from(vec![
            Span::styled(
                format!("{check} {:<30} ", agent.display_name),
                if agent.enabled {
                    Style::default().fg(t.text)
                } else {
                    t.muted()
                },
            ),
            Span::styled(format!("project: {}{det_label}", agent.project_dir), t.muted()),
        ])));
    }

    let list = List::new(items)
        .block(block)
        .highlight_style(t.selected_row())
        .highlight_symbol("▸ ");
    let mut state = ListState::default();
    state.select(Some(app.selected_setting_idx));
    f.render_stateful_widget(list, area, &mut state);
}
