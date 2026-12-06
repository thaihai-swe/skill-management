use crate::tui::app::App;
use crate::tui::components::{footer, header, preview_pane, skills_table, sources_pane};
use crate::tui::modals::render_active_modal;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::Frame;

pub fn draw(f: &mut Frame, app: &App) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(5),
            Constraint::Length(2),
        ])
        .split(f.area());

    header::render(f, root[0], app);

    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(22),
            Constraint::Percentage(44),
            Constraint::Percentage(34),
        ])
        .split(root[1]);

    sources_pane::render(f, panes[0], app);
    skills_table::render(f, panes[1], app);
    preview_pane::render(f, panes[2], app);

    footer::render(f, root[2], app);

    render_active_modal(f, app);
}
