use crate::tui::action::ActiveTab;
use crate::tui::app::App;
use crate::tui::components::{
    footer, header, health_tab, profiles_tab, settings_tab, skills_tab, sources_tab,
};
use crate::tui::modals::render_active_modal;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::Frame;

pub fn draw(f: &mut Frame, app: &mut App) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(6),
            Constraint::Length(2),
        ])
        .split(f.area());

    header::render(f, root[0], app);

    match app.active_tab {
        ActiveTab::Skills => skills_tab::render(f, root[1], app),
        ActiveTab::Sources => sources_tab::render(f, root[1], app),
        ActiveTab::Profiles => profiles_tab::render(f, root[1], app),
        ActiveTab::Health => health_tab::render(f, root[1], app),
        ActiveTab::Settings => settings_tab::render(f, root[1], app),
    }

    footer::render(f, root[2], app);
    render_active_modal(f, app);
}
