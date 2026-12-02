use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Font, Shadow, Theme};

pub const JETBRAINS_MONO_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
pub const JETBRAINS_MONO: Font = Font::with_name("JetBrains Mono");

const fn rgba8(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

const fn rgb8(r: u8, g: u8, b: u8) -> Color {
    rgba8(r, g, b, 1.0)
}

// Tokens cromáticos (Frosted Glass Notification Bubble)
pub const CANVAS_GLASS: Color = rgba8(11, 12, 14, 0.88);
pub const SURFACE_ELEVATED: Color = rgba8(22, 25, 31, 0.92);
pub const BORDER_HAIRLINE: Color = rgba8(255, 255, 255, 0.12);
pub const TEXT_PRIMARY: Color = rgb8(243, 244, 246);
pub const TEXT_MUTED: Color = rgb8(139, 146, 165);

pub const ACCENT_FOCUS: Color = rgb8(245, 158, 11);
pub const ACCENT_FLOW: Color = rgb8(139, 92, 246);
pub const ACCENT_BREAK: Color = rgb8(16, 185, 129);
pub const ACCENT_FRICTION: Color = rgb8(239, 68, 68);

pub fn glass_window_style(radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(CANVAS_GLASS)),
        border: Border {
            color: BORDER_HAIRLINE,
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
    }
}

pub fn elevated_card_style(radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(SURFACE_ELEVATED)),
        border: Border {
            color: BORDER_HAIRLINE,
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
    }
}

pub fn friction_card_style() -> impl Fn(&Theme) -> container::Style {
    |_theme| container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(Color::from_rgba8(18, 14, 16, 0.94))),
        border: Border {
            color: Color::from_rgba8(239, 68, 68, 0.45),
            width: 1.0,
            radius: 16.0.into(),
        },
        shadow: Shadow::default(),
    }
}

pub fn accent_button_style(accent: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let alpha = match status {
            button::Status::Active => 0.92,
            button::Status::Hovered => 1.0,
            button::Status::Pressed => 0.80,
            button::Status::Disabled => 0.30,
        };
        let bg = Color { a: alpha, ..accent };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: Color::from_rgb8(11, 12, 14),
            border: Border {
                color: Color::from_rgba8(255, 255, 255, 0.18),
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

pub fn ghost_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let base_bg = if active {
            Color::from_rgba8(245, 158, 11, 0.16)
        } else {
            SURFACE_ELEVATED
        };
        let bg = match status {
            button::Status::Active => base_bg,
            button::Status::Hovered => Color::from_rgba8(35, 40, 50, 0.95),
            button::Status::Pressed => Color::from_rgba8(18, 20, 26, 0.95),
            button::Status::Disabled => Color::from_rgba8(22, 25, 31, 0.45),
        };
        let border_color = if active {
            Color::from_rgba8(245, 158, 11, 0.55)
        } else {
            BORDER_HAIRLINE
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if matches!(status, button::Status::Disabled) {
                TEXT_MUTED
            } else {
                TEXT_PRIMARY
            },
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

pub fn glass_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Active => BORDER_HAIRLINE,
        text_input::Status::Hovered => Color::from_rgba8(255, 255, 255, 0.22),
        text_input::Status::Focused => Color::from_rgba8(245, 158, 11, 0.65),
        text_input::Status::Disabled => Color::from_rgba8(255, 255, 255, 0.05),
    };
    text_input::Style {
        background: Background::Color(SURFACE_ELEVATED),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 10.0.into(),
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: Color::from_rgba8(245, 158, 11, 0.30),
    }
}
