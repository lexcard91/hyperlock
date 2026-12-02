use iced::font::{self, Font};
use iced::widget::{button, container, scrollable, slider, text_input};
use iced::{Background, Border, Color, Shadow, Theme};

use hyperlock_config::ThemePreference;
use hyperlock_core::LockLevel;

pub const JETBRAINS_MONO_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");

// Jerarquía tipográfica dual: Sans-Serif del sistema para UI, JetBrains Mono solo para dígitos de tiempo y reto Nivel 2.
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
    pub card_bg: Color,
    pub muted_bg: Color,
    pub border: Color,
    pub tonal_hover: Color,
    pub tonal_pressed: Color,
    pub tooltip_bg: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    // Estados semánticos exclusivos:
    pub focus_accent: Color,
    pub flow_accent: Color,
    pub break_accent: Color,
    pub paused_accent: Color,
    pub friction_accent: Color,
}

impl ThemePalette {
    pub fn resolve(pref: ThemePreference) -> Self {
        let is_dark = match pref {
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
            ThemePreference::System => !matches!(dark_light::detect(), dark_light::Mode::Light),
        };

        let focus_accent = rgb8(13, 148, 136); // #0D9488 Teal
        let flow_accent = rgb8(124, 58, 237); // #7C3AED Violet
        let break_accent = rgb8(16, 185, 129); // #10B981 Emerald
        let paused_accent = rgb8(217, 119, 6); // #D97706 Amber
        let friction_accent = rgb8(220, 38, 38); // #DC2626 Red

        if is_dark {
            Self {
                is_dark: true,
                accent: rgb8(250, 250, 250),         // Zinc-50 #FAFAFA
                accent_fg: rgb8(9, 9, 11),           // Zinc-950 #09090B
                canvas_glass: rgba8(9, 9, 11, 0.76), // Zinc-950
                card_bg: rgba8(24, 24, 27, 0.80),    // Zinc-900
                muted_bg: rgba8(39, 39, 42, 0.85),   // Zinc-800
                border: rgba8(39, 39, 42, 0.90),     // Zinc-800
                tonal_hover: rgba8(63, 63, 70, 0.72),
                tonal_pressed: rgba8(82, 82, 91, 0.82),
                tooltip_bg: rgba8(24, 24, 27, 0.96),
                text_primary: rgb8(250, 250, 250), // #FAFAFA
                text_muted: rgb8(161, 161, 170),   // #A1A1AA
                focus_accent,
                flow_accent,
                break_accent,
                paused_accent,
                friction_accent,
            }
        } else {
            Self {
                is_dark: false,
                accent: rgb8(24, 24, 27),                 // Zinc-900 #18181B
                accent_fg: rgb8(250, 250, 250),           // #FAFAFA
                canvas_glass: rgba8(250, 250, 250, 0.78), // Zinc-50
                card_bg: rgba8(255, 255, 255, 0.76),
                muted_bg: rgba8(244, 244, 245, 0.85), // Zinc-100
                border: rgba8(228, 228, 231, 0.85),   // Zinc-200
                tonal_hover: rgba8(228, 228, 231, 0.78),
                tonal_pressed: rgba8(212, 212, 216, 0.90),
                tooltip_bg: rgba8(255, 255, 255, 0.96),
                text_primary: rgb8(9, 9, 11), // #09090B
                text_muted: rgb8(82, 82, 91), // #52525B
                focus_accent,
                flow_accent,
                break_accent,
                paused_accent,
                friction_accent,
            }
        }
    }

    pub fn vibrancy_tint(&self) -> (u8, u8, u8, u8) {
        if self.is_dark {
            (9, 9, 11, 185)
        } else {
            (250, 250, 250, 175)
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

/// Carcasa exterior shadcn/Zinc alineada a las esquinas redondeadas nativas.
pub fn glass_shell_style(
    palette: ThemePalette,
    radius_non_windows: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme| {
        let radius = if cfg!(target_os = "windows") {
            8.0
        } else {
            radius_non_windows
        };
        container::Style {
            text_color: Some(palette.text_primary),
            background: Some(Background::Color(palette.canvas_glass)),
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: radius.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

/// Carcasa del Focus Bubble con contraste progresivo del borde según el nivel de bloqueo.
pub fn bubble_shell_style(
    palette: ThemePalette,
    radius_non_windows: f32,
    lock_level: LockLevel,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme| {
        let radius = if cfg!(target_os = "windows") {
            8.0
        } else {
            radius_non_windows
        };
        let (border_color, border_width) = match lock_level {
            LockLevel::Level1 => (palette.border, 1.0),
            LockLevel::Level2 => {
                let c = if palette.is_dark {
                    rgba8(113, 113, 122, 0.85) // Zinc-500
                } else {
                    rgba8(161, 161, 170, 0.90) // Zinc-400
                };
                (c, 1.25)
            }
            LockLevel::Level3 => {
                let c = if palette.is_dark {
                    rgba8(212, 212, 216, 0.90) // Zinc-300
                } else {
                    rgba8(63, 63, 70, 0.85) // Zinc-700
                };
                (c, 1.5)
            }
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

/// Tarjeta shadcn/ui con borde hairline 1px Zinc.
pub fn shadcn_card_style(
    palette: ThemePalette,
    radius: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(palette.text_primary),
        background: Some(Background::Color(palette.card_bg)),
        border: Border {
            color: palette.border,
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
    }
}

/// Divisor hairline interno de 1px Zinc.
pub fn hairline_divider_style(palette: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: None,
        background: Some(Background::Color(palette.border)),
        border: Border {
            radius: 0.0.into(),
            ..NO_BORDER
        },
        shadow: Shadow::default(),
    }
}

/// Fondo muted shadcn (Zinc-100 / Zinc-800) con borde hairline 1px para segmented controls.
pub fn capsule_style(palette: ThemePalette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(palette.text_primary),
        background: Some(Background::Color(palette.muted_bg)),
        border: Border {
            color: palette.border,
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
    }
}

/// Estilo compacto para tooltips shadcn.
pub fn tooltip_box_style(palette: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(palette.text_primary),
        background: Some(Background::Color(palette.tooltip_bg)),
        border: Border {
            color: palette.border,
            width: 1.0,
            radius: 6.0.into(),
        },
        shadow: Shadow::default(),
    }
}

/// Botón secundario / outline shadcn.
pub fn outline_button_style(
    palette: ThemePalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Active => {
                if active {
                    palette.card_bg
                } else {
                    palette.muted_bg
                }
            }
            button::Status::Hovered => palette.tonal_hover,
            button::Status::Pressed => palette.tonal_pressed,
            button::Status::Disabled => palette.muted_bg,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if matches!(status, button::Status::Disabled) {
                palette.text_muted
            } else {
                palette.text_primary
            },
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

/// Badge shadcn removible (para reglas de bloqueo).
pub fn badge_button_style(
    palette: ThemePalette,
    accent_color: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Active => Color {
                a: if palette.is_dark { 0.14 } else { 0.08 },
                ..accent_color
            },
            button::Status::Hovered => Color {
                a: if palette.is_dark { 0.22 } else { 0.14 },
                ..accent_color
            },
            button::Status::Pressed => Color {
                a: if palette.is_dark { 0.28 } else { 0.20 },
                ..accent_color
            },
            button::Status::Disabled => palette.muted_bg,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: palette.text_primary,
            border: Border {
                color: Color {
                    a: 0.35,
                    ..accent_color
                },
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

/// Botón ghost transparente en reposo, Zinc muted al hover.
pub fn ghost_button_style(
    palette: ThemePalette,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, text_color) = match status {
            button::Status::Active => (None, palette.text_muted),
            button::Status::Hovered => (
                Some(Background::Color(palette.muted_bg)),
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

/// Botón de ícono ghost compacto (26x26 / 24x24).
pub fn header_icon_button_style(
    palette: ThemePalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Active => {
                if active {
                    Some(Background::Color(palette.muted_bg))
                } else {
                    None
                }
            }
            button::Status::Hovered => Some(Background::Color(palette.muted_bg)),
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

/// Opción de Segmented Control shadcn (Card activa sobre fondo Muted).
pub fn segmented_pill_style(
    palette: ThemePalette,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if selected {
            Some(Background::Color(palette.card_bg))
        } else {
            match status {
                button::Status::Hovered => Some(Background::Color(palette.tonal_hover)),
                button::Status::Pressed => Some(Background::Color(palette.tonal_pressed)),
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
                color: if selected {
                    palette.border
                } else {
                    Color::TRANSPARENT
                },
                width: if selected { 1.0 } else { 0.0 },
                radius: 6.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

/// Botón Primary shadcn (Zinc-900 en Light / Zinc-50 en Dark, o color semántico explícito).
pub fn primary_button_style(
    palette: ThemePalette,
    radius: f32,
    override_color: Option<Color>,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let color = override_color.unwrap_or(palette.accent);
        let alpha = match status {
            button::Status::Active => 0.94,
            button::Status::Hovered => 1.0,
            button::Status::Pressed => 0.84,
            button::Status::Disabled => 0.35,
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
                radius: radius.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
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
            text_input::Status::Hovered | text_input::Status::Focused => palette.muted_bg,
        };
        text_input::Style {
            background: Background::Color(bg),
            border: Border {
                color: if matches!(status, text_input::Status::Focused) {
                    palette.border
                } else {
                    Color::TRANSPARENT
                },
                width: if matches!(status, text_input::Status::Focused) {
                    1.0
                } else {
                    0.0
                },
                radius: 6.0.into(),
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

/// Input shadcn con borde 1px Zinc.
pub fn shadcn_input_style(
    palette: ThemePalette,
) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_theme, status| {
        let bg = match status {
            text_input::Status::Active | text_input::Status::Disabled => palette.card_bg,
            text_input::Status::Hovered => palette.muted_bg,
            text_input::Status::Focused => palette.card_bg,
        };
        let border_color = match status {
            text_input::Status::Focused => palette.text_muted,
            _ => palette.border,
        };
        text_input::Style {
            background: Background::Color(bg),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 8.0.into(),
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

/// Slider limpio shadcn.
pub fn shadcn_slider_style(
    palette: ThemePalette,
) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |_theme, status| {
        let handle_bg = match status {
            slider::Status::Active => palette.accent,
            slider::Status::Hovered | slider::Status::Dragged => palette.focus_accent,
        };
        slider::Style {
            rail: slider::Rail {
                backgrounds: (
                    Background::Color(palette.accent),
                    Background::Color(palette.border),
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

/// Switch shadcn 36x20px sin texto interno.
pub fn minimal_switch_button_style(
    palette: ThemePalette,
    enabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if enabled {
            let alpha = match status {
                button::Status::Hovered => 1.0,
                button::Status::Pressed => 0.86,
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
                _ => palette.muted_bg,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: Color::TRANSPARENT,
            border: Border {
                color: if enabled {
                    Color::TRANSPARENT
                } else {
                    palette.border
                },
                width: if enabled { 0.0 } else { 1.0 },
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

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

/// Scrollbar delgado de 4px.
pub fn thin_scrollable_style(
    palette: ThemePalette,
) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |_theme, status| {
        let scroller_alpha = match status {
            scrollable::Status::Active => 0.25,
            scrollable::Status::Hovered { .. } => 0.42,
            scrollable::Status::Dragged { .. } => 0.56,
        };
        let scroller_color = Color {
            a: scroller_alpha,
            ..palette.text_muted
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
