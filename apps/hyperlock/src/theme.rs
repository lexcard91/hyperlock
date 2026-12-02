use iced::font::{self, Font};
use iced::widget::{button, container, scrollable, slider, text_input};
use iced::{Background, Border, Color, Shadow, Theme};

use hyperlock_config::ThemePreference;

pub const JETBRAINS_MONO_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");

// Jerarquía tipográfica dual: Sans-Serif del sistema para UI, JetBrains Mono para relojes, métricas y retos.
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
    /// Tinta Carbón (#14161A) en modo claro o Marfil (#F4F4F5) en modo oscuro para CTA primario.
    pub accent: Color,
    /// Contenido del botón primario: #FFFFFF (claro) o #111318 (oscuro).
    pub accent_fg: Color,
    pub canvas_glass: Color,
    pub shell_border: Color,
    pub card_bg: Color,
    pub divider: Color,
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
    // Estados semánticos exclusivos:
    pub focus_accent: Color,
    pub flow_accent: Color,
    pub paused_accent: Color,
    pub break_accent: Color,
    pub friction_accent: Color,
}

impl ThemePalette {
    pub fn resolve(pref: ThemePreference) -> Self {
        let is_dark = match pref {
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
            ThemePreference::System => !matches!(dark_light::detect(), dark_light::Mode::Light),
        };

        // Colores semánticos constantes inspirados en Braun / Linear.
        let focus_accent = rgb8(13, 148, 136); // #0D9488 teal
        let flow_accent = rgb8(124, 58, 237); // #7C3AED violeta
        let paused_accent = rgb8(217, 119, 6); // #D97706 ámbar
        let friction_accent = rgb8(220, 38, 38); // #DC2626 rojo

        if is_dark {
            Self {
                is_dark: true,
                accent: rgb8(244, 244, 245), // #F4F4F5 Marfil
                accent_fg: rgb8(17, 19, 24), // #111318
                canvas_glass: rgba8(20, 22, 26, 0.78),
                shell_border: rgba8(255, 255, 255, 0.10),
                card_bg: rgba8(255, 255, 255, 0.05),
                divider: rgba8(255, 255, 255, 0.07),
                surface_subtle: rgba8(255, 255, 255, 0.05),
                tonal_rest: rgba8(255, 255, 255, 0.08),
                tonal_hover: rgba8(255, 255, 255, 0.14),
                tonal_pressed: rgba8(255, 255, 255, 0.20),
                capsule_bg: rgba8(0, 0, 0, 0.34),
                pill_active: rgba8(255, 255, 255, 0.15),
                track_bg: rgba8(255, 255, 255, 0.14),
                tooltip_bg: rgba8(24, 26, 31, 0.96),
                text_primary: rgb8(244, 244, 245), // #F4F4F5
                text_muted: rgb8(161, 161, 170),   // #A1A1AA
                focus_accent,
                flow_accent,
                paused_accent,
                break_accent: focus_accent,
                friction_accent,
            }
        } else {
            Self {
                is_dark: false,
                accent: rgb8(20, 22, 26),       // #14161A Tinta Carbón
                accent_fg: rgb8(255, 255, 255), // #FFFFFF
                canvas_glass: rgba8(247, 248, 250, 0.80),
                shell_border: rgba8(0, 0, 0, 0.08),
                card_bg: rgba8(255, 255, 255, 0.72),
                divider: rgba8(0, 0, 0, 0.06),
                surface_subtle: rgba8(0, 0, 0, 0.04),
                tonal_rest: rgba8(0, 0, 0, 0.06),
                tonal_hover: rgba8(0, 0, 0, 0.11),
                tonal_pressed: rgba8(0, 0, 0, 0.16),
                capsule_bg: rgba8(0, 0, 0, 0.06),
                pill_active: rgb8(255, 255, 255),
                track_bg: rgba8(0, 0, 0, 0.12),
                tooltip_bg: rgba8(255, 255, 255, 0.96),
                text_primary: rgb8(20, 22, 26), // #14161A
                text_muted: rgb8(82, 88, 102),  // #525866
                focus_accent,
                flow_accent,
                paused_accent,
                break_accent: focus_accent,
                friction_accent,
            }
        }
    }

    pub fn vibrancy_tint(&self) -> (u8, u8, u8, u8) {
        if self.is_dark {
            (20, 22, 26, 185)
        } else {
            (247, 248, 250, 190)
        }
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

/// Carcasa exterior alineada al radio nativo (8px en Windows DWM para evitar doble redondez).
pub fn glass_shell_style(
    palette: ThemePalette,
    radius_non_windows: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme| {
        let (radius, border_width, border_color) = if cfg!(target_os = "windows") {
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

/// Tarjeta contenedora estilo Inset Grouped Cards.
pub fn inset_card_style(palette: ThemePalette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(palette.text_primary),
        background: Some(Background::Color(palette.card_bg)),
        border: Border {
            color: palette.divider,
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
    }
}

/// Divisor hairline interno de 1px.
pub fn hairline_divider_style(palette: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: None,
        background: Some(Background::Color(palette.divider)),
        border: Border {
            radius: 0.0.into(),
            ..NO_BORDER
        },
        shadow: Shadow::default(),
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

/// Estilo compacto para tooltips nativos.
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

/// Botón ghost sin fondo en reposo (para +5m y acciones discretas).
pub fn ghost_button_style(
    palette: ThemePalette,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, text_color) = match status {
            button::Status::Active => (None, palette.text_muted),
            button::Status::Hovered => (
                Some(Background::Color(palette.tonal_hover)),
                palette.text_primary,
            ),
            button::Status::Pressed => (
                Some(Background::Color(palette.tonal_pressed)),
                palette.text_primary,
            ),
            button::Status::Disabled => (None, palette.text_muted),
        };
        button::Style {
            background: bg,
            text_color,
            border: Border {
                radius: 6.0.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Botón circular discreto (24x24 steppers o 28x28 Pausa/Play).
pub fn circular_button_style(
    palette: ThemePalette,
    radius: f32,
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
            text_color: palette.text_primary,
            border: Border {
                radius: radius.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Botón circular protagonista 44x44 en Tinta Carbón / Marfil.
pub fn circular_cta_style(
    palette: ThemePalette,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let alpha = match status {
            button::Status::Active => 0.96,
            button::Status::Hovered => 1.0,
            button::Status::Pressed => 0.84,
            button::Status::Disabled => 0.35,
        };
        button::Style {
            background: Some(Background::Color(Color {
                a: alpha,
                ..palette.accent
            })),
            text_color: palette.accent_fg,
            border: Border {
                radius: 22.0.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Botón de ícono compacto sin caja en reposo (transparente en reposo, tonal sutil al hover).
pub fn header_icon_button_style(
    palette: ThemePalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Active => {
                if active {
                    Some(Background::Color(palette.tonal_rest))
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
                palette.focus_accent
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

/// Chip compacto sin borde (para selectores 5m · 25m · 45m · Flow).
pub fn preset_pill_style(
    palette: ThemePalette,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if selected {
            Some(Background::Color(palette.tonal_hover))
        } else {
            match status {
                button::Status::Hovered => Some(Background::Color(palette.surface_subtle)),
                button::Status::Pressed => Some(Background::Color(palette.tonal_rest)),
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

/// Botón primario en Tinta Carbón / Marfil o color semántico explícito.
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
                button::Status::Active => 0.14,
                button::Status::Hovered => 0.22,
                button::Status::Pressed => 0.28,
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

/// Input inline sin borde ni fondo en reposo; fondo sutil solo en hover/focus.
pub fn inline_input_style(
    palette: ThemePalette,
) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_theme, status| {
        let bg = match status {
            text_input::Status::Active | text_input::Status::Disabled => Color::TRANSPARENT,
            text_input::Status::Hovered => palette.surface_subtle,
            text_input::Status::Focused => palette.tonal_rest,
        };
        text_input::Style {
            background: Background::Color(bg),
            border: Border {
                radius: 6.0.into(),
                ..NO_BORDER
            },
            icon: palette.text_muted,
            placeholder: palette.text_muted,
            value: palette.text_primary,
            selection: Color {
                a: 0.22,
                ..palette.focus_accent
            },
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
                a: 0.24,
                ..palette.focus_accent
            },
        }
    }
}

/// Estilo limpio para slider usando el color primario de instrumento.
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

/// Switch minimalista sin texto (36x20px) con pulgar blanco circular.
pub fn minimal_switch_button_style(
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
                ..palette.focus_accent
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
            text_color: Color::TRANSPARENT,
            border: Border {
                radius: 10.0.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Pulgar blanco circular para switch minimalista (16x16px).
pub fn minimal_switch_knob_style() -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: None,
        background: Some(Background::Color(rgb8(255, 255, 255))),
        border: Border {
            radius: 8.0.into(),
            ..NO_BORDER
        },
        shadow: Shadow::default(),
    }
}

/// Barra de desplazamiento ultradelgada (width: 4, scroller_width: 4).
pub fn thin_scrollable_style(
    palette: ThemePalette,
) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |_theme, status| {
        let scroller_alpha = match status {
            scrollable::Status::Active => 0.22,
            scrollable::Status::Hovered { .. } => 0.38,
            scrollable::Status::Dragged { .. } => 0.52,
        };
        let scroller_color = if palette.is_dark {
            rgba8(255, 255, 255, scroller_alpha)
        } else {
            rgba8(0, 0, 0, scroller_alpha)
        };
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                color: scroller_color,
                border: Border {
                    radius: 2.0.into(),
                    ..NO_BORDER
                },
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
        }
    }
}
