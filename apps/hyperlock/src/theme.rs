use iced::font::{self, Font};
use iced::widget::{button, container, slider, text_input};
use iced::{Background, Border, Color, Shadow, Theme};

use hyperlock_config::ThemePreference;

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

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub accent: Color,
    pub accent_fg: Color,
    pub canvas_glass: Color,
    pub shell_border: Color,
    pub surface_subtle: Color,
    pub tonal_rest: Color,
    pub tonal_hover: Color,
    pub tonal_pressed: Color,
    pub capsule_bg: Color,
    pub pill_active: Color,
    pub track_bg: Color,
    pub tooltip_bg: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub focus_accent: Color,
    pub paused_accent: Color,
    pub flow_accent: Color,
    pub break_accent: Color,
    pub friction_accent: Color,
}

impl ThemePalette {
    pub fn resolve(pref: ThemePreference, accent_rgb: (u8, u8, u8)) -> Self {
        let is_dark = match pref {
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
            ThemePreference::System => !matches!(dark_light::detect(), dark_light::Mode::Light),
        };
        let accent = rgb8(accent_rgb.0, accent_rgb.1, accent_rgb.2);
        let accent_fg = contrast_foreground(accent_rgb);

        if is_dark {
            Self {
                is_dark: true,
                accent,
                accent_fg,
                canvas_glass: rgba8(20, 22, 27, 0.90),
                shell_border: rgba8(255, 255, 255, 0.10),
                surface_subtle: rgba8(255, 255, 255, 0.07),
                tonal_rest: rgba8(255, 255, 255, 0.08),
                tonal_hover: rgba8(255, 255, 255, 0.15),
                tonal_pressed: rgba8(255, 255, 255, 0.20),
                capsule_bg: rgba8(0, 0, 0, 0.36),
                pill_active: rgba8(255, 255, 255, 0.18),
                track_bg: rgba8(255, 255, 255, 0.18),
                tooltip_bg: rgba8(28, 31, 38, 0.96),
                text_primary: rgb8(248, 250, 252),
                text_muted: rgb8(180, 189, 204),
                focus_accent: rgb8(16, 185, 129),
                paused_accent: rgb8(245, 158, 11),
                flow_accent: rgb8(139, 92, 246),
                break_accent: rgb8(16, 185, 129),
                friction_accent: rgb8(239, 68, 68),
            }
        } else {
            Self {
                is_dark: false,
                accent,
                accent_fg,
                canvas_glass: rgba8(246, 248, 251, 0.90),
                shell_border: rgba8(15, 23, 42, 0.10),
                surface_subtle: rgba8(15, 23, 42, 0.06),
                tonal_rest: rgba8(15, 23, 42, 0.07),
                tonal_hover: rgba8(15, 23, 42, 0.13),
                tonal_pressed: rgba8(15, 23, 42, 0.18),
                capsule_bg: rgba8(15, 23, 42, 0.08),
                pill_active: rgb8(255, 255, 255),
                track_bg: rgba8(15, 23, 42, 0.16),
                tooltip_bg: rgba8(255, 255, 255, 0.96),
                text_primary: rgb8(15, 23, 42),
                text_muted: rgb8(58, 70, 88),
                focus_accent: rgb8(5, 150, 105),
                paused_accent: rgb8(217, 119, 6),
                flow_accent: rgb8(124, 58, 237),
                break_accent: rgb8(5, 150, 105),
                friction_accent: rgb8(220, 38, 38),
            }
        }
    }

    pub fn vibrancy_tint(&self) -> (u8, u8, u8, u8) {
        if self.is_dark {
            (20, 22, 27, 225)
        } else {
            (246, 248, 251, 220)
        }
    }
}

fn contrast_foreground((r, g, b): (u8, u8, u8)) -> Color {
    let luminance = 0.2126 * (f32::from(r) / 255.0)
        + 0.7152 * (f32::from(g) / 255.0)
        + 0.0722 * (f32::from(b) / 255.0);
    if luminance > 0.62 {
        rgb8(15, 23, 42)
    } else {
        rgb8(255, 255, 255)
    }
}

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

/// Carcasa exterior alineada al radio nativo de cada SO (8px en Windows DWM para evitar doble redondez).
pub fn glass_shell_style(
    palette: ThemePalette,
    radius_non_windows: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme| {
        let (radius, border_width, border_color) = if cfg!(target_os = "windows") {
            // DWM `DWMWCP_ROUND` ya recorta la ventana a ~8px y dibuja su borde nativo.
            (8.0, 0.0, Color::TRANSPARENT)
        } else {
            (radius_non_windows, 1.0, palette.shell_border)
        };
        container::Style {
            text_color: Some(palette.text_primary),
            background: Some(Background::Color(palette.canvas_glass)),
            border: Border {
                color: border_color,
                width: border_width,
                radius: radius.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

/// Superficie tonal interior sin bordes wireframe.
pub fn tonal_panel_style(
    palette: ThemePalette,
    radius: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(palette.text_primary),
        background: Some(Background::Color(palette.surface_subtle)),
        border: Border {
            radius: radius.into(),
            ..NO_BORDER
        },
        shadow: Shadow::default(),
    }
}

/// Cápsula para controles segmentados.
pub fn capsule_style(palette: ThemePalette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(palette.text_primary),
        background: Some(Background::Color(palette.capsule_bg)),
        border: Border {
            radius: radius.into(),
            ..NO_BORDER
        },
        shadow: Shadow::default(),
    }
}

/// Estilo compacto para tooltips nativos sin borde ruidoso.
pub fn tooltip_box_style(palette: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(palette.text_primary),
        background: Some(Background::Color(palette.tooltip_bg)),
        border: Border {
            color: palette.shell_border,
            width: 1.0,
            radius: 6.0.into(),
        },
        shadow: Shadow::default(),
    }
}

/// Botón tonal sin bordes para acciones secundarias.
pub fn tonal_button_style(
    palette: ThemePalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Active => {
                if active {
                    palette.pill_active
                } else {
                    palette.tonal_rest
                }
            }
            button::Status::Hovered => palette.tonal_hover,
            button::Status::Pressed => palette.tonal_pressed,
            button::Status::Disabled => palette.surface_subtle,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if matches!(status, button::Status::Disabled) {
                palette.text_muted
            } else {
                palette.text_primary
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
pub fn header_icon_button_style(
    palette: ThemePalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Active => {
                if active {
                    Some(Background::Color(Color {
                        a: 0.16,
                        ..palette.accent
                    }))
                } else {
                    None
                }
            }
            button::Status::Hovered => Some(Background::Color(palette.tonal_hover)),
            button::Status::Pressed => Some(Background::Color(palette.tonal_pressed)),
            button::Status::Disabled => None,
        };
        button::Style {
            background: bg,
            text_color: if active {
                palette.accent
            } else {
                palette.text_muted
            },
            border: Border {
                radius: 6.0.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Opción del Segmented Control dentro de la cápsula.
pub fn segmented_pill_style(
    palette: ThemePalette,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if selected {
            Some(Background::Color(palette.pill_active))
        } else {
            match status {
                button::Status::Hovered => Some(Background::Color(palette.tonal_rest)),
                button::Status::Pressed => Some(Background::Color(palette.tonal_hover)),
                _ => None,
            }
        };
        button::Style {
            background: bg,
            text_color: if selected {
                palette.text_primary
            } else {
                palette.text_muted
            },
            border: Border {
                radius: 6.0.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Botón primario con el color de acento nativo del sistema operativo.
pub fn accent_cta_style(
    palette: ThemePalette,
    solid: bool,
    override_color: Option<Color>,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let color = override_color.unwrap_or(palette.accent);
        if solid {
            let alpha = match status {
                button::Status::Active => 0.94,
                button::Status::Hovered => 1.0,
                button::Status::Pressed => 0.84,
                button::Status::Disabled => 0.30,
            };
            let text_color = if override_color.is_some() {
                rgb8(255, 255, 255)
            } else {
                palette.accent_fg
            };
            button::Style {
                background: Some(Background::Color(Color { a: alpha, ..color })),
                text_color,
                border: Border {
                    radius: 8.0.into(),
                    ..NO_BORDER
                },
                shadow: Shadow::default(),
            }
        } else {
            let alpha = match status {
                button::Status::Active => 0.16,
                button::Status::Hovered => 0.24,
                button::Status::Pressed => 0.30,
                button::Status::Disabled => 0.08,
            };
            button::Style {
                background: Some(Background::Color(Color { a: alpha, ..color })),
                text_color: color,
                border: Border {
                    radius: 8.0.into(),
                    ..NO_BORDER
                },
                shadow: Shadow::default(),
            }
        }
    }
}

/// Input tonal limpio sin borde wireframe de 1px.
pub fn tonal_input_style(
    palette: ThemePalette,
) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_theme, status| {
        let bg = match status {
            text_input::Status::Active => palette.surface_subtle,
            text_input::Status::Hovered => palette.tonal_rest,
            text_input::Status::Focused => palette.tonal_hover,
            text_input::Status::Disabled => palette.surface_subtle,
        };
        text_input::Style {
            background: Background::Color(bg),
            border: Border {
                radius: 8.0.into(),
                ..NO_BORDER
            },
            icon: palette.text_muted,
            placeholder: palette.text_muted,
            value: palette.text_primary,
            selection: Color {
                a: 0.28,
                ..palette.accent
            },
        }
    }
}

/// Estilo limpio para slider usando el acento del sistema.
pub fn tonal_slider_style(
    palette: ThemePalette,
) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |_theme, status| {
        let handle_bg = match status {
            slider::Status::Active => palette.accent,
            slider::Status::Hovered | slider::Status::Dragged => palette.text_primary,
        };
        slider::Style {
            rail: slider::Rail {
                backgrounds: (
                    Background::Color(palette.accent),
                    Background::Color(palette.track_bg),
                ),
                width: 4.0,
                border: Border {
                    radius: 2.0.into(),
                    ..NO_BORDER
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 6.0 },
                background: Background::Color(handle_bg),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
            },
        }
    }
}

/// Switch visual tipo pill (ON / OFF) para toggles booleanos.
pub fn switch_button_style(
    palette: ThemePalette,
    enabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if enabled {
            let alpha = match status {
                button::Status::Hovered => 1.0,
                button::Status::Pressed => 0.85,
                _ => 0.94,
            };
            Color {
                a: alpha,
                ..palette.accent
            }
        } else {
            match status {
                button::Status::Hovered => palette.tonal_hover,
                button::Status::Pressed => palette.tonal_pressed,
                _ => palette.track_bg,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if enabled {
                palette.accent_fg
            } else {
                palette.text_primary
            },
            border: Border {
                radius: 12.0.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Perilla circular del switch ON / OFF.
pub fn switch_knob_style(
    palette: ThemePalette,
    enabled: bool,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme| {
        let color = if enabled {
            palette.accent_fg
        } else if palette.is_dark {
            rgb8(248, 250, 252)
        } else {
            rgb8(255, 255, 255)
        };
        container::Style {
            text_color: None,
            background: Some(Background::Color(color)),
            border: Border {
                radius: 9.0.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}
