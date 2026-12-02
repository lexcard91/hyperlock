use iced::font::{self, Font};
use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Shadow, Theme};

pub const JETBRAINS_MONO_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");

// Jerarquía tipográfica dual: Sans-Serif del sistema para UI, JetBrains Mono solo para números y retos.
pub const FONT_UI: Font = Font::DEFAULT;
pub const FONT_UI_MEDIUM: Font = Font {
    weight: font::Weight::Medium,
    ..Font::DEFAULT
};
pub const FONT_UI_SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::DEFAULT
};
pub const FONT_MONO: Font = Font::with_name("JetBrains Mono");
pub const FONT_MONO_SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..FONT_MONO
};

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

// Tokens cromáticos (Cristal sobrio macOS / Muelle)
pub const CANVAS_GLASS: Color = rgba8(11, 12, 14, 0.86);
pub const SHELL_BORDER: Color = rgba8(255, 255, 255, 0.08);
pub const SURFACE_SUBTLE: Color = rgba8(255, 255, 255, 0.04);
pub const TONAL_REST: Color = rgba8(255, 255, 255, 0.05);
pub const TONAL_HOVER: Color = rgba8(255, 255, 255, 0.11);
pub const TONAL_PRESSED: Color = rgba8(255, 255, 255, 0.15);
pub const CAPSULE_DARK: Color = rgba8(0, 0, 0, 0.28);
pub const PILL_ELEVATED: Color = rgba8(255, 255, 255, 0.13);

pub const TEXT_PRIMARY: Color = rgb8(243, 244, 246);
pub const TEXT_MUTED: Color = rgb8(139, 146, 165);
pub const DARK_INK: Color = rgb8(11, 12, 14);

pub const ACCENT_FOCUS: Color = rgb8(245, 158, 11);
pub const ACCENT_FLOW: Color = rgb8(139, 92, 246);
pub const ACCENT_BREAK: Color = rgb8(16, 185, 129);
pub const ACCENT_FRICTION: Color = rgb8(239, 68, 68);

const NO_BORDER: Border = Border {
    color: Color::TRANSPARENT,
    width: 0.0,
    radius: iced::border::Radius {
        top_left: 8.0,
        top_right: 8.0,
        bottom_right: 8.0,
        bottom_left: 8.0,
    },
};

/// Carcasa exterior de la ventana con borde especular ultra sutil (`rgba(255,255,255,0.08)`).
pub fn glass_shell_style(radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(CANVAS_GLASS)),
        border: Border {
            color: SHELL_BORDER,
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
    }
}

/// Superficie tonal interior sin bordes tipo wireframe.
pub fn tonal_panel_style(radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(SURFACE_SUBTLE)),
        border: Border {
            radius: radius.into(),
            ..NO_BORDER
        },
        shadow: Shadow::default(),
    }
}

/// Cápsula oscura para controles segmentados (`rgba(0,0,0,0.28)`).
pub fn capsule_style(radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(CAPSULE_DARK)),
        border: Border {
            radius: radius.into(),
            ..NO_BORDER
        },
        shadow: Shadow::default(),
    }
}

/// Botón tonal sin bordes para iconografía y acciones secundarias.
pub fn tonal_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Active => {
                if active {
                    PILL_ELEVATED
                } else {
                    TONAL_REST
                }
            }
            button::Status::Hovered => TONAL_HOVER,
            button::Status::Pressed => TONAL_PRESSED,
            button::Status::Disabled => SURFACE_SUBTLE,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if matches!(status, button::Status::Disabled) {
                TEXT_MUTED
            } else {
                TEXT_PRIMARY
            },
            border: Border {
                radius: 8.0.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Botón de ícono compacto en header (transparente en reposo, tonal en hover).
pub fn header_icon_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Active => {
                if active {
                    Some(Background::Color(rgba8(245, 158, 11, 0.16)))
                } else {
                    None
                }
            }
            button::Status::Hovered => Some(Background::Color(TONAL_HOVER)),
            button::Status::Pressed => Some(Background::Color(TONAL_PRESSED)),
            button::Status::Disabled => None,
        };
        button::Style {
            background: bg,
            text_color: if active { ACCENT_FOCUS } else { TEXT_MUTED },
            border: Border {
                radius: 6.0.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Opción del Segmented Control dentro de la cápsula oscura.
pub fn segmented_pill_style(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if selected {
            Some(Background::Color(match status {
                button::Status::Hovered => rgba8(255, 255, 255, 0.17),
                _ => PILL_ELEVATED,
            }))
        } else {
            match status {
                button::Status::Hovered => Some(Background::Color(rgba8(255, 255, 255, 0.06))),
                button::Status::Pressed => Some(Background::Color(rgba8(255, 255, 255, 0.10))),
                _ => None,
            }
        };
        button::Style {
            background: bg,
            text_color: if selected { TEXT_PRIMARY } else { TEXT_MUTED },
            border: Border {
                radius: 6.0.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Botón primario del Bubble: blanco cálido `#F3F4F6` en `Idle` y acento translúcido en sesión activa.
pub fn primary_cta_style(
    idle: bool,
    accent: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        if idle {
            let alpha = match status {
                button::Status::Active => 0.96,
                button::Status::Hovered => 1.0,
                button::Status::Pressed => 0.85,
                button::Status::Disabled => 0.35,
            };
            button::Style {
                background: Some(Background::Color(Color {
                    a: alpha,
                    ..TEXT_PRIMARY
                })),
                text_color: DARK_INK,
                border: Border {
                    radius: 8.0.into(),
                    ..NO_BORDER
                },
                shadow: Shadow::default(),
            }
        } else {
            let alpha = match status {
                button::Status::Active => 0.18,
                button::Status::Hovered => 0.26,
                button::Status::Pressed => 0.32,
                button::Status::Disabled => 0.08,
            };
            button::Style {
                background: Some(Background::Color(Color { a: alpha, ..accent })),
                text_color: accent,
                border: Border {
                    radius: 8.0.into(),
                    ..NO_BORDER
                },
                shadow: Shadow::default(),
            }
        }
    }
}

/// Botón acentuado sólido para acciones de confirmación (ej. Configurator / Cortina).
pub fn accent_solid_button_style(
    accent: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let alpha = match status {
            button::Status::Active => 0.94,
            button::Status::Hovered => 1.0,
            button::Status::Pressed => 0.82,
            button::Status::Disabled => 0.28,
        };
        button::Style {
            background: Some(Background::Color(Color { a: alpha, ..accent })),
            text_color: DARK_INK,
            border: Border {
                radius: 8.0.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Input tonal limpio sin borde wireframe de 1px.
pub fn tonal_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let bg = match status {
        text_input::Status::Active => SURFACE_SUBTLE,
        text_input::Status::Hovered => rgba8(255, 255, 255, 0.06),
        text_input::Status::Focused => rgba8(255, 255, 255, 0.08),
        text_input::Status::Disabled => rgba8(255, 255, 255, 0.02),
    };
    text_input::Style {
        background: Background::Color(bg),
        border: Border {
            radius: 8.0.into(),
            ..NO_BORDER
        },
        icon: TEXT_MUTED,
        placeholder: rgba8(139, 146, 165, 0.72),
        value: TEXT_PRIMARY,
        selection: rgba8(245, 158, 11, 0.28),
    }
}
