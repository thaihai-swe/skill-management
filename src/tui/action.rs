use ratatui::layout::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveTab {
    #[default]
    Skills,
    Sources,
    Profiles,
    Health,
    Settings,
}

impl ActiveTab {
    pub const ALL: [ActiveTab; 5] = [
        ActiveTab::Skills,
        ActiveTab::Sources,
        ActiveTab::Profiles,
        ActiveTab::Health,
        ActiveTab::Settings,
    ];

    pub fn number(self) -> u8 {
        match self {
            ActiveTab::Skills => 1,
            ActiveTab::Sources => 2,
            ActiveTab::Profiles => 3,
            ActiveTab::Health => 4,
            ActiveTab::Settings => 5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ActiveTab::Skills => "Skills",
            ActiveTab::Sources => "Sources",
            ActiveTab::Profiles => "Profiles",
            ActiveTab::Health => "Health",
            ActiveTab::Settings => "Settings",
        }
    }

    pub fn next(self) -> Self {
        match self {
            ActiveTab::Skills => ActiveTab::Sources,
            ActiveTab::Sources => ActiveTab::Profiles,
            ActiveTab::Profiles => ActiveTab::Health,
            ActiveTab::Health => ActiveTab::Settings,
            ActiveTab::Settings => ActiveTab::Skills,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            ActiveTab::Skills => ActiveTab::Settings,
            ActiveTab::Sources => ActiveTab::Skills,
            ActiveTab::Profiles => ActiveTab::Sources,
            ActiveTab::Health => ActiveTab::Profiles,
            ActiveTab::Settings => ActiveTab::Health,
        }
    }
}

/// Screen regions recorded during rendering for mouse hit-testing.
#[derive(Debug, Clone, Default)]
pub struct LayoutRegions {
    pub tab_bar: Rect,
    pub tab_rects: [Rect; 5],
    pub list_rows: Rect,
    pub preview_pane: Rect,
}

impl LayoutRegions {
    pub fn contains(rect: Rect, col: u16, row: u16) -> bool {
        col >= rect.x
            && col < rect.x.saturating_add(rect.width)
            && row >= rect.y
            && row < rect.y.saturating_add(rect.height)
    }
}
