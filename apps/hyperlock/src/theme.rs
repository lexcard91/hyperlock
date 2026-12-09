use iced::font::{self, Font};
use iced::widget::{button, container, scrollable, text_input};
use iced::{Background, Border, Color, Shadow, Theme};

use hyperlock_config::{CustomStateColors, StatePalette, ThemeFamily, ThemeMode, ThemePreference};
use hyperlock_core::LockLevel;

pub const MANROPE_REGULAR_BYTES: &[u8] = include_bytes!("../assets/fonts/Manrope-Regular.ttf");
pub const MANROPE_MEDIUM_BYTES: &[u8] = include_bytes!("../assets/fonts/Manrope-Medium.ttf");
pub const MANROPE_SEMIBOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/Manrope-SemiBold.ttf");
pub const JETBRAINS_MONO_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
pub const JETBRAINS_MONO_SEMIBOLD_BYTES: &[u8] =
    include_bytes!("../assets/fonts/JetBrainsMono-SemiBold.ttf");

// Jerarquía tipográfica dual embebida: Manrope (Regular/Medium/SemiBold TTF con métricas idénticas)
// para UI nítida y moderna, y JetBrains Mono (Regular/SemiBold) para dígitos y atajos.
pub const FONT_UI: Font = Font::with_name("Manrope");
pub const FONT_UI_MEDIUM: Font = Font {
    weight: font::Weight::Medium,
    ..FONT_UI
};
pub const FONT_UI_SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..FONT_UI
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

pub const fn rgb8(r: u8, g: u8, b: u8) -> Color {
    rgba8(r, g, b, 1.0)
}

pub const STRICT_WARNING_AMBER: Color = rgb8(217, 119, 6);

/// Computes readable foreground text/icon contrast against arbitrary accent backgrounds.
pub fn contrast_fg(bg: Color) -> Color {
    let luminance = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b;
    if luminance > 0.60 {
        rgb8(9, 9, 11)
    } else {
        rgb8(255, 255, 255)
    }
}

/// Mixes `fg` over `bg` in sRGB and returns a 100% opaque color (`a == 1.0`).
/// Avoids wgpu linear-space alpha wash-out on dark surfaces.
pub fn blend_opaque(fg: Color, bg: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color {
        r: fg.r * t + bg.r * inv,
        g: fg.g * t + bg.g * inv,
        b: fg.b * t + bg.b * inv,
        a: 1.0,
    }
}

pub fn resolve_palette_preview_colors(
    state_palette: StatePalette,
    is_dark: bool,
    custom: &CustomStateColors,
) -> (Color, Color, Color, Color) {
    // Orden alineado con la Línea de Tiempo: (Focus, Descanso corto, Descanso largo, Flow/Hiperfoco)
    match state_palette {
        StatePalette::Standard => (
            rgb8(59, 130, 246), // Blue Focus #3B82F6 (estándar moderno calma/enfoque, 57° separado de Emerald)
            rgb8(16, 185, 129), // Emerald Descanso corto #10B981
            rgb8(20, 184, 166), // Teal Descanso largo #14B8A6
            rgb8(139, 92, 246), // Violet Flow/Hiperfoco #8B5CF6
        ),
        StatePalette::Heatmap => (
            rgb8(239, 68, 68),  // Rojo Focus #EF4444
            rgb8(249, 115, 22), // Naranja Descanso corto #F97316
            rgb8(234, 179, 8),  // Amarillo Descanso largo #EAB308
            rgb8(34, 197, 94),  // Verde Hiperfoco #22C55E
        ),
        StatePalette::TrafficLight => (
            rgb8(239, 68, 68),  // Red #EF4444
            rgb8(34, 197, 94),  // Green #22C55E
            rgb8(74, 222, 128), // Green light #4ADE80
            rgb8(245, 158, 11), // Amber #F59E0B
        ),
        StatePalette::Monochrome => {
            if is_dark {
                (
                    rgb8(113, 113, 122), // #71717A Focus (alto contraste con knob y texto blanco)
                    rgb8(161, 161, 170), // #A1A1AA Descanso corto
                    rgb8(212, 212, 216), // #D4D4D8 Descanso largo
                    rgb8(250, 250, 250), // #FAFAFA Hiperfoco
                )
            } else {
                (
                    rgb8(24, 24, 27),    // #18181B Focus
                    rgb8(82, 82, 91),    // #52525B Descanso corto
                    rgb8(113, 113, 122), // #71717A Descanso largo
                    rgb8(161, 161, 170), // #A1A1AA Hiperfoco
                )
            }
        }
        StatePalette::Rainbow => (
            rgb8(236, 72, 153), // #EC4899
            rgb8(16, 185, 129), // #10B981
            rgb8(59, 130, 246), // #3B82F6
            rgb8(139, 92, 246), // #8B5CF6
        ),
        StatePalette::Custom => {
            let (fr, fg, fb) = custom.resolve_focus_rgb();
            let (br, bg, bb) = custom.resolve_break_rgb();
            let (pr, pg, pb) = custom.resolve_paused_rgb();
            let (flr, flg, flb) = custom.resolve_flow_rgb();
            let short_break = rgb8(br, bg, bb);
            let surface_ref = if is_dark {
                rgb8(24, 24, 27)
            } else {
                rgb8(255, 255, 255)
            };
            let long_break = blend_opaque(short_break, surface_ref, 0.72);
            let _ = (pr, pg, pb);
            (
                rgb8(fr, fg, fb),
                short_break,
                long_break,
                rgb8(flr, flg, flb),
            )
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub accent: Color,
    pub accent_fg: Color,
    pub canvas_bg: Color,
    pub card_bg: Color,
    pub muted_bg: Color,
    pub border: Color,
    pub tonal_hover: Color,
    pub tonal_pressed: Color,
    pub tooltip_bg: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    // Estados semánticos configurables:
    pub focus_accent: Color,
    pub flow_accent: Color,
    pub break_accent: Color,
    pub long_break_accent: Color,
    pub paused_accent: Color,
    pub friction_accent: Color,
}

impl ThemePalette {
    pub fn resolve(
        pref: ThemePreference,
        mode: ThemeMode,
        state_palette: StatePalette,
        custom: &CustomStateColors,
    ) -> Self {
        let is_dark = match mode {
            ThemeMode::System => !matches!(dark_light::detect(), dark_light::Mode::Light),
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
        };
        Self::resolve_for_family(pref.family(), is_dark, state_palette, custom)
    }

    /// Resolves a 100% opaque palette for any `(ThemeFamily, is_dark)` combination.
    pub fn resolve_for_family(
        family: ThemeFamily,
        is_dark: bool,
        state_palette: StatePalette,
        custom: &CustomStateColors,
    ) -> Self {
        let (focus_accent, break_accent, long_break_accent, flow_accent) =
            resolve_palette_preview_colors(state_palette, is_dark, custom);
        let paused_accent = match state_palette {
            StatePalette::Monochrome => long_break_accent,
            StatePalette::Custom => {
                let (pr, pg, pb) = custom.resolve_paused_rgb();
                rgb8(pr, pg, pb)
            }
            StatePalette::Heatmap => rgb8(245, 158, 11),
            _ => rgb8(217, 119, 6),
        };
        let friction_accent = rgb8(220, 38, 38); // #DC2626 Red

        match (family, is_dark) {
            // --- Midnight (Cool Slate Dark & Daylight Slate Light) ---
            (ThemeFamily::Midnight, true) => Self {
                is_dark: true,
                accent: rgb8(248, 250, 252),
                accent_fg: rgb8(11, 17, 32),
                canvas_bg: rgb8(11, 17, 32),
                card_bg: rgb8(15, 23, 42),
                muted_bg: rgb8(30, 41, 59),
                border: rgb8(51, 65, 85),
                tonal_hover: rgb8(43, 55, 74),
                tonal_pressed: rgb8(61, 76, 99),
                tooltip_bg: rgb8(15, 23, 42),
                text_primary: rgb8(248, 250, 252),
                text_muted: rgb8(148, 163, 184),
                focus_accent,
                flow_accent,
                break_accent,
                long_break_accent,
                paused_accent,
                friction_accent,
            },
            (ThemeFamily::Midnight, false) => Self {
                is_dark: false,
                accent: rgb8(15, 23, 42),       // Slate-900
                accent_fg: rgb8(248, 250, 252), // Slate-50
                canvas_bg: rgb8(241, 245, 249), // Slate-100 #F1F5F9
                card_bg: rgb8(255, 255, 255),   // #FFFFFF
                muted_bg: rgb8(226, 232, 240),  // Slate-200 #E2E8F0
                border: rgb8(203, 213, 225),    // Slate-300 #CBD5E1
                tonal_hover: rgb8(203, 213, 225),
                tonal_pressed: rgb8(182, 195, 212),
                tooltip_bg: rgb8(255, 255, 255),
                text_primary: rgb8(15, 23, 42), // Slate-900 #0F172A
                text_muted: rgb8(71, 85, 105),  // Slate-600 #475569
                focus_accent,
                flow_accent,
                break_accent,
                long_break_accent,
                paused_accent,
                friction_accent,
            },

            // --- Nord (Polar Night Dark & Snow Storm Light) ---
            (ThemeFamily::Nord, true) => Self {
                is_dark: true,
                accent: rgb8(236, 239, 244),
                accent_fg: rgb8(46, 52, 64),
                canvas_bg: rgb8(46, 52, 64), // Nord0 #2E3440
                card_bg: rgb8(59, 66, 82),   // Nord1 #3B4252
                muted_bg: rgb8(67, 76, 94),  // Nord2 #434C5E
                border: rgb8(76, 86, 106),   // Nord3 #4C566A
                tonal_hover: rgb8(76, 86, 106),
                tonal_pressed: rgb8(94, 105, 128),
                tooltip_bg: rgb8(46, 52, 64),
                text_primary: rgb8(236, 239, 244), // Nord6 #ECEFF4
                text_muted: rgb8(178, 187, 204),
                focus_accent,
                flow_accent,
                break_accent,
                long_break_accent,
                paused_accent,
                friction_accent,
            },
            (ThemeFamily::Nord, false) => Self {
                is_dark: false,
                accent: rgb8(46, 52, 64),       // Nord0 #2E3440
                accent_fg: rgb8(236, 239, 244), // Nord6 #ECEFF4
                canvas_bg: rgb8(236, 239, 244), // Nord6 #ECEFF4
                card_bg: rgb8(247, 249, 252),   // Snow Storm card #F7F9FC
                muted_bg: rgb8(229, 233, 240),  // Nord5 #E5E9F0
                border: rgb8(216, 222, 233),    // Nord4 #D8DEE9
                tonal_hover: rgb8(216, 222, 233),
                tonal_pressed: rgb8(199, 208, 224),
                tooltip_bg: rgb8(247, 249, 252),
                text_primary: rgb8(46, 52, 64), // Nord0 #2E3440
                text_muted: rgb8(76, 86, 106),  // Nord3 #4C566A
                focus_accent,
                flow_accent,
                break_accent,
                long_break_accent,
                paused_accent,
                friction_accent,
            },

            // --- Paper (Warm Ivory Light & Warm Espresso Dark) ---
            (ThemeFamily::Paper, false) => Self {
                is_dark: false,
                accent: rgb8(41, 37, 36),
                accent_fg: rgb8(249, 245, 235),
                canvas_bg: rgb8(249, 245, 235), // #F9F5EB
                card_bg: rgb8(255, 252, 245),   // #FFFCF5
                muted_bg: rgb8(240, 233, 218),  // #F0E9DA
                border: rgb8(221, 211, 192),    // #DDD3C0
                tonal_hover: rgb8(228, 219, 202),
                tonal_pressed: rgb8(214, 203, 184),
                tooltip_bg: rgb8(255, 252, 245),
                text_primary: rgb8(41, 37, 36),
                text_muted: rgb8(120, 113, 108),
                focus_accent,
                flow_accent,
                break_accent,
                long_break_accent,
                paused_accent,
                friction_accent,
            },
            (ThemeFamily::Paper, true) => Self {
                is_dark: true,
                accent: rgb8(245, 240, 230),     // Warm Ivory Ink #F5F0E6
                accent_fg: rgb8(20, 18, 16),     // Espresso #141210
                canvas_bg: rgb8(20, 18, 16),     // Warm Espresso #141210
                card_bg: rgb8(30, 27, 24),       // Warm Stone-900 #1E1B18
                muted_bg: rgb8(43, 38, 34),      // Warm Stone-800 #2B2622
                border: rgb8(61, 54, 48),        // Warm Stone border #3D3630
                tonal_hover: rgb8(56, 49, 43),   // #38312B
                tonal_pressed: rgb8(72, 63, 56), // #483F38
                tooltip_bg: rgb8(30, 27, 24),
                text_primary: rgb8(245, 240, 230),
                text_muted: rgb8(168, 160, 149),
                focus_accent,
                flow_accent,
                break_accent,
                long_break_accent,
                paused_accent,
                friction_accent,
            },

            // --- Neutral (Zinc Dark & Light) ---
            (ThemeFamily::Neutral, true) => Self {
                is_dark: true,
                accent: rgb8(250, 250, 250), // Zinc-50 #FAFAFA
                accent_fg: rgb8(9, 9, 11),   // Zinc-950 #09090B
                canvas_bg: rgb8(9, 9, 11),   // Zinc-950 #09090B solid
                card_bg: rgb8(24, 24, 27),   // Zinc-900 #18181B solid
                muted_bg: rgb8(39, 39, 42),  // Zinc-800 #27272A solid
                border: rgb8(46, 46, 52),    // Zinc border solid
                tonal_hover: rgb8(56, 56, 63),
                tonal_pressed: rgb8(74, 74, 83),
                tooltip_bg: rgb8(24, 24, 27), // Zinc-900 #18181B solid
                text_primary: rgb8(250, 250, 250), // #FAFAFA
                text_muted: rgb8(161, 161, 170), // #A1A1AA
                focus_accent,
                flow_accent,
                break_accent,
                long_break_accent,
                paused_accent,
                friction_accent,
            },
            (ThemeFamily::Neutral, false) => Self {
                is_dark: false,
                accent: rgb8(24, 24, 27),       // Zinc-900 #18181B
                accent_fg: rgb8(250, 250, 250), // #FAFAFA
                canvas_bg: rgb8(250, 250, 250), // Zinc-50 #FAFAFA solid
                card_bg: rgb8(255, 255, 255),   // #FFFFFF solid
                muted_bg: rgb8(244, 244, 245),  // Zinc-100 #F4F4F5 solid
                border: rgb8(228, 228, 231),    // Zinc-200 #E4E4E7 solid
                tonal_hover: rgb8(228, 228, 231),
                tonal_pressed: rgb8(212, 212, 216),
                tooltip_bg: rgb8(255, 255, 255), // #FFFFFF solid
                text_primary: rgb8(9, 9, 11),    // #09090B
                text_muted: rgb8(82, 82, 91),    // #52525B
                focus_accent,
                flow_accent,
                break_accent,
                long_break_accent,
                paused_accent,
                friction_accent,
            },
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

/// Carcasa exterior sólida shadcn/Zinc 100% opaca.
pub fn solid_shell_style(
    palette: ThemePalette,
    radius: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(palette.text_primary),
        background: Some(Background::Color(palette.canvas_bg)),
        border: Border {
            color: palette.border,
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
    }
}

pub const BUBBLE_CORNER_RADIUS: f32 = 8.0;

pub fn bubble_border_spec(palette: ThemePalette, lock_level: LockLevel) -> (Color, f32) {
    match lock_level {
        LockLevel::Level1 => (palette.border, 1.0),
        LockLevel::Level2 => {
            let c = if palette.is_dark {
                rgb8(113, 113, 122) // Zinc-500
            } else {
                rgb8(161, 161, 170) // Zinc-400
            };
            (c, 1.25)
        }
        LockLevel::Level3 => {
            let c = if palette.is_dark {
                rgb8(212, 212, 216) // Zinc-300
            } else {
                rgb8(63, 63, 70) // Zinc-700
            };
            (c, 1.5)
        }
    }
}

/// Fondo sólido 100% opaco Zinc del Focus Bubble sin borde (capa base del stack).
pub fn bubble_solid_bg_style(
    palette: ThemePalette,
    radius: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(palette.text_primary),
        background: Some(Background::Color(palette.canvas_bg)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
    }
}

/// Contorno 100% neutro Zinc L1/L2/L3 del Focus Bubble sin relleno (capa sobre GlowCanvas).
pub fn bubble_border_overlay_style(
    palette: ThemePalette,
    radius: f32,
    lock_level: LockLevel,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme| {
        let (border_color, border_width) = bubble_border_spec(palette, lock_level);
        container::Style {
            text_color: None,
            background: None,
            border: Border {
                color: border_color,
                width: border_width,
                radius: radius.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

/// Carcasa del Focus Bubble con borde 100% neutro Zinc según el nivel de bloqueo (L1/L2/L3).
#[allow(dead_code)]
pub fn bubble_shell_style(
    palette: ThemePalette,
    radius: f32,
    lock_level: LockLevel,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme| {
        let (border_color, border_width) = bubble_border_spec(palette, lock_level);
        container::Style {
            text_color: Some(palette.text_primary),
            background: Some(Background::Color(palette.canvas_bg)),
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
            button::Status::Disabled => palette.canvas_bg,
        };
        let border_color = if active && !matches!(status, button::Status::Disabled) {
            blend_opaque(palette.text_muted, palette.border, 0.55)
        } else {
            palette.border
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if matches!(status, button::Status::Disabled) {
                palette.text_muted
            } else {
                palette.text_primary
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

/// Badge shadcn removible 100% opaco (para reglas de bloqueo).
pub fn badge_button_style(
    palette: ThemePalette,
    accent_color: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Active => blend_opaque(
                accent_color,
                palette.card_bg,
                if palette.is_dark { 0.14 } else { 0.10 },
            ),
            button::Status::Hovered => blend_opaque(
                accent_color,
                palette.card_bg,
                if palette.is_dark { 0.22 } else { 0.16 },
            ),
            button::Status::Pressed => blend_opaque(
                accent_color,
                palette.card_bg,
                if palette.is_dark { 0.30 } else { 0.22 },
            ),
            button::Status::Disabled => palette.muted_bg,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: palette.text_primary,
            border: Border {
                color: blend_opaque(accent_color, palette.border, 0.45),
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
                width: 1.0,
                radius: 6.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

/// Botón Primary shadcn 100% opaco (con feedback táctil en hover/press).
pub fn primary_button_style(
    palette: ThemePalette,
    radius: f32,
    override_color: Option<Color>,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let base = override_color.unwrap_or(palette.accent);
        let bg = match status {
            button::Status::Active => base,
            button::Status::Hovered => blend_opaque(base, palette.canvas_bg, 0.88),
            button::Status::Pressed => blend_opaque(base, palette.canvas_bg, 0.78),
            button::Status::Disabled => blend_opaque(base, palette.canvas_bg, 0.45),
        };
        let text_color = if override_color.is_some() {
            contrast_fg(base)
        } else {
            palette.accent_fg
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                radius: radius.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Botón primario neutro shadcn/ui 100% opaco respetando el tema activo.
pub fn neutral_primary_button_style(
    palette: ThemePalette,
    radius: f32,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let base = palette.accent;
        let bg = match status {
            button::Status::Active => base,
            button::Status::Hovered => blend_opaque(base, palette.canvas_bg, 0.88),
            button::Status::Pressed => blend_opaque(base, palette.canvas_bg, 0.78),
            button::Status::Disabled => blend_opaque(base, palette.canvas_bg, 0.45),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: palette.accent_fg,
            border: Border {
                radius: radius.into(),
                ..NO_BORDER
            },
            shadow: Shadow::default(),
        }
    }
}

/// Botón neutral monocromático 100% opaco para `Fijar` en la píldora (sin lavado alpha wgpu).
pub fn pin_button_style(
    palette: ThemePalette,
    pinned: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let rest_pinned_bg = if palette.is_dark {
            palette.card_bg
        } else {
            palette.muted_bg
        };
        let hover_pinned_bg = if palette.is_dark {
            palette.muted_bg
        } else {
            palette.tonal_hover
        };
        let background = if pinned {
            Some(Background::Color(match status {
                button::Status::Active => rest_pinned_bg,
                button::Status::Hovered => hover_pinned_bg,
                button::Status::Pressed => palette.tonal_pressed,
                button::Status::Disabled => palette.canvas_bg,
            }))
        } else {
            match status {
                button::Status::Hovered => Some(Background::Color(palette.muted_bg)),
                button::Status::Pressed => Some(Background::Color(palette.tonal_pressed)),
                _ => None,
            }
        };
        let border = if pinned {
            Border {
                color: match status {
                    button::Status::Hovered | button::Status::Pressed => palette.tonal_hover,
                    _ => palette.border,
                },
                width: 1.0,
                radius: 6.0.into(),
            }
        } else {
            Border {
                radius: 6.0.into(),
                ..NO_BORDER
            }
        };
        let text_color = if pinned {
            palette.text_primary
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => palette.text_primary,
                _ => palette.text_muted,
            }
        };
        button::Style {
            background,
            text_color,
            border,
            shadow: Shadow::default(),
        }
    }
}

/// Círculo neutro discreto 100% opaco para pasar de Flow a descanso en hover.
pub fn flow_break_circle_style(
    palette: ThemePalette,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let rest_bg = if palette.is_dark {
            palette.card_bg
        } else {
            palette.muted_bg
        };
        let hover_bg = if palette.is_dark {
            palette.muted_bg
        } else {
            palette.tonal_hover
        };
        let bg = match status {
            button::Status::Hovered => hover_bg,
            button::Status::Pressed => palette.tonal_pressed,
            _ => rest_bg,
        };
        let border_color = match status {
            button::Status::Hovered | button::Status::Pressed => {
                blend_opaque(palette.text_muted, palette.border, 0.50)
            }
            _ => palette.border,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: palette.text_primary,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

/// Píldora compacta 100% opaca con borde hairline del tema (`+ Flow`, `+5m`).
pub fn pill_cta_button_style(
    palette: ThemePalette,
    radius: f32,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let rest_bg = if palette.is_dark {
            palette.card_bg
        } else {
            palette.muted_bg
        };
        let hover_bg = if palette.is_dark {
            palette.muted_bg
        } else {
            palette.tonal_hover
        };
        let bg = match status {
            button::Status::Hovered => hover_bg,
            button::Status::Pressed => palette.tonal_pressed,
            _ => rest_bg,
        };
        let border_color = match status {
            button::Status::Hovered | button::Status::Pressed => {
                blend_opaque(palette.text_muted, palette.border, 0.50)
            }
            _ => palette.border,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: palette.text_primary,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: radius.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

/// Input shadcn 100% opaco con borde 1px y foco claro.
pub fn shadcn_input_style(
    palette: ThemePalette,
) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_theme, status| {
        let bg = match status {
            text_input::Status::Disabled => palette.canvas_bg,
            _ => palette.card_bg,
        };
        let border_color = match status {
            text_input::Status::Focused => blend_opaque(palette.text_primary, palette.border, 0.55),
            text_input::Status::Hovered => blend_opaque(palette.text_muted, palette.border, 0.45),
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
            selection: blend_opaque(palette.focus_accent, bg, 0.28),
        }
    }
}

/// Botón de navegación lateral shadcn para el Configurador.
pub fn sidebar_nav_button_style(
    palette: ThemePalette,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if selected {
            Some(Background::Color(palette.card_bg))
        } else {
            match status {
                button::Status::Hovered => Some(Background::Color(palette.muted_bg)),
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
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

/// Switch shadcn 36x20px 100% opaco sin texto interno.
pub fn minimal_switch_button_style(
    palette: ThemePalette,
    enabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if enabled {
            match status {
                button::Status::Active => palette.focus_accent,
                button::Status::Hovered => {
                    blend_opaque(palette.focus_accent, palette.text_primary, 0.90)
                }
                button::Status::Pressed => {
                    blend_opaque(palette.focus_accent, palette.canvas_bg, 0.84)
                }
                button::Status::Disabled => {
                    blend_opaque(palette.focus_accent, palette.canvas_bg, 0.45)
                }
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
                color: if enabled { bg } else { palette.border },
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

pub fn minimal_switch_knob_style(
    palette: ThemePalette,
    enabled: bool,
) -> impl Fn(&Theme) -> container::Style {
    let knob_bg = if enabled {
        contrast_fg(palette.focus_accent)
    } else if palette.is_dark {
        rgb8(228, 228, 231)
    } else {
        rgb8(255, 255, 255)
    };
    let border_color = if !enabled && !palette.is_dark {
        palette.border
    } else {
        Color::TRANSPARENT
    };
    let border_width = if !enabled && !palette.is_dark {
        1.0
    } else {
        0.0
    };
    move |_theme| container::Style {
        text_color: None,
        background: Some(Background::Color(knob_bg)),
        border: Border {
            color: border_color,
            width: border_width,
            radius: 8.0.into(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_theme_structural_surfaces_are_fully_opaque() {
        let custom = CustomStateColors::default();
        let families = [
            ThemeFamily::Neutral,
            ThemeFamily::Paper,
            ThemeFamily::Nord,
            ThemeFamily::Midnight,
        ];

        for family in families {
            for is_dark in [false, true] {
                let p = ThemePalette::resolve_for_family(
                    family,
                    is_dark,
                    StatePalette::Standard,
                    &custom,
                );
                assert_eq!(p.is_dark, is_dark, "{family:?} is_dark mismatch");
                let surfaces = [
                    ("canvas_bg", p.canvas_bg),
                    ("card_bg", p.card_bg),
                    ("muted_bg", p.muted_bg),
                    ("border", p.border),
                    ("tonal_hover", p.tonal_hover),
                    ("tonal_pressed", p.tonal_pressed),
                    ("tooltip_bg", p.tooltip_bg),
                ];
                for (name, color) in surfaces {
                    assert!(
                        (color.a - 1.0).abs() < f32::EPSILON,
                        "{family:?} dark={is_dark} .{name} expected alpha == 1.0, got {}",
                        color.a
                    );
                }
            }
        }
    }

    #[test]
    fn interactive_button_tokens_are_fully_opaque() {
        let custom = CustomStateColors::default();
        let families = [
            ThemeFamily::Neutral,
            ThemeFamily::Paper,
            ThemeFamily::Nord,
            ThemeFamily::Midnight,
        ];
        let statuses = [
            button::Status::Active,
            button::Status::Hovered,
            button::Status::Pressed,
            button::Status::Disabled,
        ];

        for family in families {
            for is_dark in [false, true] {
                let p = ThemePalette::resolve_for_family(
                    family,
                    is_dark,
                    StatePalette::Standard,
                    &custom,
                );
                for status in statuses {
                    let styles = [
                        (
                            "primary",
                            primary_button_style(p, 8.0, None)(&Theme::Dark, status),
                        ),
                        (
                            "neutral_primary",
                            neutral_primary_button_style(p, 8.0)(&Theme::Dark, status),
                        ),
                        (
                            "pin_active",
                            pin_button_style(p, true)(&Theme::Dark, status),
                        ),
                        (
                            "pill_cta",
                            pill_cta_button_style(p, 6.0)(&Theme::Dark, status),
                        ),
                        (
                            "flow_break",
                            flow_break_circle_style(p)(&Theme::Dark, status),
                        ),
                        (
                            "badge",
                            badge_button_style(p, p.focus_accent)(&Theme::Dark, status),
                        ),
                        (
                            "switch_on",
                            minimal_switch_button_style(p, true)(&Theme::Dark, status),
                        ),
                    ];
                    for (name, style) in styles {
                        if let Some(Background::Color(bg)) = style.background {
                            assert!(
                                (bg.a - 1.0).abs() < f32::EPSILON,
                                "{family:?} dark={is_dark} {name} {status:?} bg alpha={} != 1.0",
                                bg.a
                            );
                        }
                        if style.border.width > 0.0 {
                            assert!(
                                (style.border.color.a - 1.0).abs() < f32::EPSILON,
                                "{family:?} dark={is_dark} {name} {status:?} border alpha={} != 1.0",
                                style.border.color.a
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn all_state_palettes_and_input_selection_are_fully_opaque() {
        let custom = CustomStateColors::default();
        let palettes = [
            StatePalette::Standard,
            StatePalette::Heatmap,
            StatePalette::TrafficLight,
            StatePalette::Monochrome,
            StatePalette::Rainbow,
            StatePalette::Custom,
        ];
        for state_palette in palettes {
            for is_dark in [true, false] {
                let (focus, short_brk, long_brk, flow) =
                    resolve_palette_preview_colors(state_palette, is_dark, &custom);
                for (name, c) in [
                    ("focus", focus),
                    ("short_break", short_brk),
                    ("long_break", long_brk),
                    ("flow", flow),
                ] {
                    assert!(
                        (c.a - 1.0).abs() < f32::EPSILON,
                        "{state_palette:?} dark={is_dark} {name} alpha={} != 1.0",
                        c.a
                    );
                }
            }
        }

        for family in [
            ThemeFamily::Neutral,
            ThemeFamily::Paper,
            ThemeFamily::Nord,
            ThemeFamily::Midnight,
        ] {
            for is_dark in [true, false] {
                let p = ThemePalette::resolve_for_family(
                    family,
                    is_dark,
                    StatePalette::Standard,
                    &custom,
                );
                let style = shadcn_input_style(p)(&Theme::Dark, text_input::Status::Focused);
                assert!(
                    (style.selection.a - 1.0).abs() < f32::EPSILON,
                    "{family:?} dark={is_dark} input selection alpha={} != 1.0",
                    style.selection.a
                );
            }
        }
    }
}
