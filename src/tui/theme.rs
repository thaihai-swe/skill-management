use ratatui::style::{Color, Modifier, Style};

pub const THEME_NAMES: &[&str] = &["default", "catppuccin", "nord", "light"];

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub name: &'static str,
    pub accent: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub muted: Color,
    pub text: Color,
    pub surface: Color,
    pub header_bg: Color,
    pub selected_bg: Color,
}

impl ThemePalette {
    pub fn from_name(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "catppuccin" => Self {
                name: "catppuccin",
                accent: Color::Rgb(137, 180, 250),
                success: Color::Rgb(166, 227, 161),
                warning: Color::Rgb(249, 226, 175),
                danger: Color::Rgb(243, 139, 168),
                muted: Color::Rgb(127, 132, 156),
                text: Color::Rgb(205, 214, 244),
                surface: Color::Rgb(30, 30, 46),
                header_bg: Color::Rgb(24, 24, 37),
                selected_bg: Color::Rgb(49, 50, 68),
            },
            "nord" => Self {
                name: "nord",
                accent: Color::Rgb(136, 192, 208),
                success: Color::Rgb(163, 190, 140),
                warning: Color::Rgb(235, 203, 139),
                danger: Color::Rgb(191, 97, 106),
                muted: Color::Rgb(129, 161, 193),
                text: Color::Rgb(236, 239, 244),
                surface: Color::Rgb(46, 52, 64),
                header_bg: Color::Rgb(59, 66, 82),
                selected_bg: Color::Rgb(67, 76, 94),
            },
            "light" => Self {
                name: "light",
                accent: Color::Blue,
                success: Color::Green,
                warning: Color::Rgb(180, 110, 0),
                danger: Color::Red,
                muted: Color::DarkGray,
                text: Color::Black,
                surface: Color::Rgb(242, 244, 248),
                header_bg: Color::Rgb(225, 230, 240),
                selected_bg: Color::Rgb(200, 218, 245),
            },
            _ => Self {
                name: "default",
                accent: Color::Cyan,
                success: Color::Green,
                warning: Color::Yellow,
                danger: Color::Red,
                muted: Color::DarkGray,
                text: Color::White,
                surface: Color::Rgb(28, 32, 42),
                header_bg: Color::Rgb(24, 28, 38),
                selected_bg: Color::Rgb(42, 54, 78),
            },
        }
    }

    pub fn border_active(&self) -> Style {
        Style::default().fg(self.accent)
    }

    pub fn border_inactive(&self) -> Style {
        Style::default().fg(self.muted)
    }

    pub fn title_active(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn title_inactive(&self) -> Style {
        Style::default().fg(self.muted)
    }

    pub fn selected_row(&self) -> Style {
        Style::default()
            .bg(self.selected_bg)
            .fg(self.text)
            .add_modifier(Modifier::BOLD)
    }

    pub fn header_bar(&self) -> Style {
        Style::default().bg(self.header_bg).fg(self.text)
    }

    pub fn badge_global(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn badge_project(&self) -> Style {
        Style::default()
            .fg(self.success)
            .add_modifier(Modifier::BOLD)
    }

    pub fn badge_disabled(&self) -> Style {
        Style::default().fg(self.warning)
    }

    pub fn badge_broken(&self) -> Style {
        Style::default()
            .fg(self.danger)
            .add_modifier(Modifier::BOLD)
    }

    pub fn muted(&self) -> Style {
        Style::default().fg(self.muted)
    }
}
