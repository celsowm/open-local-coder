use iced::border::Radius;
use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Shadow, Theme};

pub struct ThemePalette {
    pub bg_base: Color,
    pub bg_sidebar: Color,
    pub bg_editor: Color,
    pub bg_tab_bar: Color,
    pub bg_tab_active: Color,
    pub bg_tab_inactive: Color,
    pub bg_terminal: Color,
    pub bg_panel_hdr: Color,
    pub bg_palette: Color,
    pub bg_input: Color,
    pub border_subtle: Color,
    pub border_mid: Color,
    pub border_accent: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub text_dim: Color,
    pub text_white: Color,
    pub btn_normal: Color,
    pub btn_hover: Color,
    pub btn_pressed: Color,
    pub btn_danger_hover: Color,
}

impl ThemePalette {
    pub fn dark() -> Self {
        Self {
            bg_base: hex_color(0x191A22),
            bg_sidebar: hex_color(0x14161D),
            bg_editor: hex_color(0x1B1E28),
            bg_tab_bar: hex_color(0x171922),
            bg_tab_active: hex_color(0x202431),
            bg_tab_inactive: hex_color(0x171922),
            bg_terminal: hex_color(0x10131A),
            bg_panel_hdr: hex_color(0x222634),
            bg_palette: hex_color(0x242937),
            bg_input: hex_color(0x262B38),
            border_subtle: hex_color(0x303645),
            border_mid: hex_color(0x465066),
            border_accent: hex_color(0x007ACC),
            text_primary: hex_color(0xD9DEE8),
            text_muted: hex_color(0x97A0B3),
            text_dim: hex_color(0x667085),
            text_white: hex_color(0xFFFFFF),
            btn_normal: hex_color(0x2B3140),
            btn_hover: hex_color(0x364055),
            btn_pressed: hex_color(0x007ACC),
            btn_danger_hover: hex_color(0x8B1A1A),
        }
    }
}

pub fn palette() -> ThemePalette {
    ThemePalette::dark()
}

pub fn hex_color(hex: u32) -> Color {
    Color::from_rgb(
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
    )
}

fn flat_border() -> Border {
    Border {
        width: 0.0,
        color: Color::TRANSPARENT,
        radius: Radius::from(0.0),
    }
}

// ─── Container Styles ────────────────────────────────────────────────────────

/// Root application background
pub fn app_background_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_base)),
        text_color: Some(p.text_primary),
        border: flat_border(),
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Explorer / Inspector sidebar
pub fn sidebar_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_sidebar)),
        text_color: Some(p.text_primary),
        border: Border {
            width: 1.0,
            color: p.border_subtle,
            radius: Radius::from(0.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Sidebar section header (e.g. "EXPLORER", "GIT")
pub fn sidebar_header_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_panel_hdr)),
        text_color: Some(p.text_muted),
        border: Border {
            width: 1.0,
            color: p.border_subtle,
            radius: Radius::from(0.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Code editor body area
pub fn editor_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_editor)),
        text_color: Some(p.text_primary),
        border: Border {
            width: 1.0,
            color: p.border_subtle,
            radius: Radius::from(0.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Editor pane with focused blue accent on the left border
pub fn editor_focused_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_editor)),
        text_color: Some(p.text_primary),
        border: Border {
            width: 2.0,
            color: p.border_accent,
            radius: Radius::from(0.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Terminal background
pub fn terminal_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_terminal)),
        text_color: Some(p.text_primary),
        border: Border {
            width: 1.0,
            color: p.border_subtle,
            radius: Radius::from(0.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn menu_bar_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(0x14, 0x16, 0x1D))),
        text_color: Some(p.text_primary),
        border: Border {
            width: 1.0,
            color: p.border_subtle,
            radius: Radius::from(0.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn utility_strip_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(0x1C, 0x20, 0x2B))),
        text_color: Some(p.text_primary),
        border: Border {
            width: 1.0,
            color: p.border_subtle,
            radius: Radius::from(0.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn activity_bar_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(0x13, 0x16, 0x1E))),
        text_color: Some(p.text_primary),
        border: Border {
            width: 1.0,
            color: p.border_subtle,
            radius: Radius::from(0.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn menu_dropdown_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(0x20, 0x25, 0x33))),
        text_color: Some(p.text_primary),
        border: Border {
            width: 1.0,
            color: p.border_mid,
            radius: Radius::from(8.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
            offset: iced::Vector { x: 0.0, y: 3.0 },
            blur_radius: 12.0,
        },
        ..Default::default()
    }
}

/// Tab strip background
pub fn tab_bar_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_tab_bar)),
        text_color: Some(p.text_muted),
        border: Border {
            width: 1.0,
            color: p.border_subtle,
            radius: Radius::from(0.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Blue status bar at the very bottom
pub fn status_bar_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.border_accent)),
        text_color: Some(p.text_white),
        border: flat_border(),
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Command-palette overlay
pub fn palette_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_palette)),
        text_color: Some(p.text_primary),
        border: Border {
            width: 1.0,
            color: p.border_mid,
            radius: Radius::from(6.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
            offset: iced::Vector { x: 0.0, y: 4.0 },
            blur_radius: 16.0,
        },
        ..Default::default()
    }
}

/// Panel section header inside inspector/terminal (small label bar)
pub fn panel_header_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(Background::Color(p.bg_panel_hdr)),
        text_color: Some(p.text_muted),
        border: Border {
            width: 1.0,
            color: p.border_subtle,
            radius: Radius::from(0.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

// ─── Button Styles ───────────────────────────────────────────────────────────

/// Active editor/document tab
pub fn active_tab_style(_theme: &Theme, _status: button::Status) -> button::Style {
    let p = palette();
    button::Style {
        background: Some(Background::Color(p.bg_tab_active)),
        text_color: p.text_white,
        border: Border {
            width: 1.0,
            color: p.border_subtle,
            radius: Radius::from(0.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Inactive editor tab
pub fn inactive_tab_style(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let (bg_color, text) = match status {
        button::Status::Hovered => (
            Some(Background::Color(Color::from_rgb8(0x28, 0x28, 0x2F))),
            p.text_primary,
        ),
        _ => (Some(Background::Color(p.bg_tab_inactive)), p.text_muted),
    };
    button::Style {
        background: bg_color,
        text_color: text,
        border: Border {
            width: 0.0,
            color: Color::TRANSPARENT,
            radius: Radius::from(0.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Close "×" button on a tab — colourless until hovered
pub fn tab_close_style(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let (bg_color, text) = match status {
        button::Status::Hovered => (
            Some(Background::Color(p.btn_danger_hover)),
            Color::from_rgb8(0xFF, 0x6B, 0x6B),
        ),
        _ => (None, p.text_dim),
    };
    button::Style {
        background: bg_color,
        text_color: text,
        border: flat_border(),
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// File-tree / explorer row  — no background until hovered
pub fn explorer_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let (background, text_color) = match status {
        button::Status::Hovered => (
            Some(Background::Color(Color::from_rgb8(0x25, 0x25, 0x2E))),
            p.text_white,
        ),
        button::Status::Pressed => (
            Some(Background::Color(Color::from_rgb8(0x0E, 0x4D, 0x8A))),
            p.text_white,
        ),
        _ => (None, p.text_primary),
    };

    button::Style {
        background,
        text_color,
        border: flat_border(),
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Generic toolbar action button
pub fn toolbar_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let background = match status {
        button::Status::Hovered => Some(Background::Color(p.btn_hover)),
        button::Status::Pressed => Some(Background::Color(p.btn_pressed)),
        _ => Some(Background::Color(p.btn_normal)),
    };

    button::Style {
        background,
        text_color: p.text_primary,
        border: Border {
            width: 1.0,
            color: p.border_subtle,
            radius: Radius::from(6.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn menu_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let background = match status {
        button::Status::Hovered => Some(Background::Color(Color::from_rgb8(0x2A, 0x31, 0x40))),
        _ => None,
    };

    button::Style {
        background,
        text_color: p.text_primary,
        border: flat_border(),
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn menu_button_active_style(_theme: &Theme, _status: button::Status) -> button::Style {
    let p = palette();
    button::Style {
        background: Some(Background::Color(Color::from_rgb8(0x2A, 0x31, 0x40))),
        text_color: p.text_white,
        border: flat_border(),
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn menu_item_style(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let background = match status {
        button::Status::Hovered => Some(Background::Color(p.border_accent)),
        button::Status::Pressed => Some(Background::Color(Color::from_rgb8(0x00, 0x67, 0xB3))),
        _ => None,
    };
    let text_color = match status {
        button::Status::Hovered | button::Status::Pressed => p.text_white,
        _ => p.text_primary,
    };

    button::Style {
        background,
        text_color,
        border: Border {
            width: 0.0,
            color: Color::TRANSPARENT,
            radius: Radius::from(5.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn activity_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let background = match status {
        button::Status::Hovered => Some(Background::Color(Color::from_rgb8(0x20, 0x25, 0x33))),
        _ => None,
    };

    button::Style {
        background,
        text_color: p.text_muted,
        border: Border {
            width: 0.0,
            color: Color::TRANSPARENT,
            radius: Radius::from(6.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn activity_button_active_style(_theme: &Theme, _status: button::Status) -> button::Style {
    let p = palette();
    button::Style {
        background: Some(Background::Color(Color::from_rgb8(0x20, 0x25, 0x33))),
        text_color: p.text_white,
        border: Border {
            width: 2.0,
            color: p.border_accent,
            radius: Radius::from(6.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Accent (blue) action button — for primary Git actions, "Load", etc.
pub fn accent_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let background = match status {
        button::Status::Hovered => Some(Background::Color(Color::from_rgb8(0x1A, 0x86, 0xD0))),
        button::Status::Pressed => Some(Background::Color(Color::from_rgb8(0x00, 0x5F, 0xA3))),
        _ => Some(Background::Color(p.border_accent)),
    };

    button::Style {
        background,
        text_color: p.text_white,
        border: Border {
            width: 0.0,
            color: Color::TRANSPARENT,
            radius: Radius::from(4.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Danger / destructive action button (Discard, Drop)
pub fn danger_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let background = match status {
        button::Status::Hovered => Some(Background::Color(Color::from_rgb8(0xA8, 0x20, 0x20))),
        button::Status::Pressed => Some(Background::Color(Color::from_rgb8(0x6E, 0x10, 0x10))),
        _ => Some(Background::Color(p.btn_danger_hover)),
    };

    button::Style {
        background,
        text_color: Color::from_rgb8(0xFF, 0xAF, 0xAF),
        border: Border {
            width: 1.0,
            color: Color::from_rgb8(0xA8, 0x20, 0x20),
            radius: Radius::from(4.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Panel palette command row button
pub fn palette_item_style(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let (background, text_color) = match status {
        button::Status::Hovered => (
            Some(Background::Color(Color::from_rgb8(0x35, 0x35, 0x42))),
            p.text_white,
        ),
        button::Status::Pressed => (Some(Background::Color(p.btn_pressed)), p.text_white),
        _ => (None, p.text_primary),
    };

    button::Style {
        background,
        text_color,
        border: Border {
            width: 0.0,
            color: Color::TRANSPARENT,
            radius: Radius::from(3.0),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

// ─── Text Input Style ────────────────────────────────────────────────────────

pub fn text_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let p = palette();
    let border_color = match status {
        text_input::Status::Focused { .. } => p.border_accent,
        text_input::Status::Hovered => p.border_mid,
        _ => p.border_subtle,
    };

    text_input::Style {
        background: Background::Color(p.bg_input),
        border: Border {
            width: 1.0,
            color: border_color,
            radius: Radius::from(4.0),
        },
        icon: p.text_muted,
        placeholder: p.text_dim,
        value: p.text_primary,
        selection: Color::from_rgb8(0x26, 0x4F, 0x78),
    }
}
