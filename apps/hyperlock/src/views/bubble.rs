use iced::widget::{button, column, container, mouse_area, row, text, text_input, tooltip, Space};
use iced::{window, Alignment, Background, Border, Color, Element, Length, Shadow};

use hyperlock_core::{LockLevel, TimerState};

use crate::app::{HyperlockApp, Message, QuickPreset};
use crate::theme::{
    accent_cta_style, capsule_style, circular_button_style, circular_cta_style, ghost_button_style,
    glass_shell_style, hairline_divider_style, header_icon_button_style, inline_input_style,
    preset_pill_style, segmented_pill_style, tooltip_box_style, ThemePalette, FONT_MONO,
    FONT_MONO_SEMIBOLD, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::views::horizon_bar::{HorizonBar, HorizonPhase};
use crate::views::icons::{self, IconKind};

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let palette = app.palette;

    let (body, radius) = if matches!(app.timer.state(), TimerState::Idle) {
        (idle_view(app, window_id, palette), 16.0)
    } else {
        (active_pill_view(app, window_id, palette), 14.0)
    };

    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(glass_shell_style(palette, radius))
        .into()
}

fn idle_view<'a>(
    app: &'a HyperlockApp,
    window_id: window::Id,
    palette: ThemePalette,
) -> Element<'a, Message> {
    // Fila 1 (Header 28px): Input inline sin borde + 3 íconos sin caja
    let intent_input = text_input("¿En qué vas a trabajar?", &app.task_intent)
        .on_input(Message::TaskIntentChanged)
        .on_submit(Message::StartSession)
        .font(FONT_UI)
        .padding([4, 6])
        .size(13)
        .width(Length::Fill)
        .style(inline_input_style(palette));

    let audio_active = app.audio.is_playing();
    let audio_btn = icon_tooltip(
        button(icons::view_sized(
            IconKind::Audio {
                active: audio_active,
            },
            if audio_active {
                palette.focus_accent
            } else {
                palette.text_muted
            },
            15.0,
        ))
        .width(Length::Fixed(26.0))
        .height(Length::Fixed(26.0))
        .padding(5)
        .style(header_icon_button_style(palette, audio_active))
        .on_press(Message::ToggleBrownNoise),
        if audio_active {
            "Silenciar ruido marrón"
        } else {
            "Ruido marrón"
        },
        palette,
    );

    let pin_btn = icon_tooltip(
        button(icons::view_sized(
            IconKind::Pin {
                filled: app.is_pinned,
            },
            if app.is_pinned {
                palette.focus_accent
            } else {
                palette.text_muted
            },
            15.0,
        ))
        .width(Length::Fixed(26.0))
        .height(Length::Fixed(26.0))
        .padding(5)
        .style(header_icon_button_style(palette, app.is_pinned))
        .on_press(Message::TogglePin),
        if app.is_pinned {
            "Fijado (siempre visible)"
        } else {
            "Fijar burbuja"
        },
        palette,
    );

    let settings_btn = icon_tooltip(
        button(icons::view_sized(
            IconKind::Settings,
            palette.text_muted,
            15.0,
        ))
        .width(Length::Fixed(26.0))
        .height(Length::Fixed(26.0))
        .padding(5)
        .style(header_icon_button_style(palette, false))
        .on_press(Message::OpenConfigurator),
        "Configuración",
        palette,
    );

    let header = container(
        row![intent_input, audio_btn, pin_btn, settings_btn]
            .spacing(4)
            .align_y(Alignment::Center),
    )
    .height(Length::Fixed(28.0))
    .align_y(Alignment::Center);

    // Fila 2 (Zona Héroe): Reloj 38px + selectores 11px a la izquierda; botón circular 44x44 ▶ a la derecha
    let hero_clock_label = if app.quick_preset == QuickPreset::Flow {
        "∞ Flow".to_string()
    } else if app.config.show_seconds {
        format!("{:02}:00", app.selected_focus_mins)
    } else {
        format!("{}m", app.selected_focus_mins)
    };

    let hero_clock = text(hero_clock_label)
        .size(38)
        .line_height(1.0)
        .font(FONT_MONO)
        .color(palette.text_primary);

    let preset_row = row![
        preset_chip("5m", QuickPreset::Mins5, app.quick_preset, palette),
        preset_dot(palette),
        preset_chip("25m", QuickPreset::Mins25, app.quick_preset, palette),
        preset_dot(palette),
        preset_chip("45m", QuickPreset::Mins45, app.quick_preset, palette),
        preset_dot(palette),
        preset_chip("Flow", QuickPreset::Flow, app.quick_preset, palette),
    ]
    .spacing(3)
    .align_y(Alignment::Center);

    let hero_left = column![hero_clock, preset_row].spacing(6);

    let drag_handle = mouse_area(Space::new(Length::Fill, Length::Fixed(54.0)))
        .on_press(Message::DragWindow(window_id));

    let play_cta = button(
        container(icons::view_sized(IconKind::Play, palette.accent_fg, 15.0))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .width(Length::Fixed(44.0))
    .height(Length::Fixed(44.0))
    .padding(0)
    .style(circular_cta_style(palette))
    .on_press(Message::StartSession);

    let hero_row = row![hero_left, drag_handle, play_cta]
        .spacing(8)
        .align_y(Alignment::Center);

    // Fila 3 (Escudo de bloqueo): Divisor hairline 1px + segmented control 30px + 1 línea 11px
    let divider = container(Space::new(Length::Fill, Length::Fixed(1.0)))
        .style(hairline_divider_style(palette));

    let current_level = app.timer.lock_level();
    let mode_capsule = container(
        row![
            lock_pill("Suave", LockLevel::Level1, current_level, palette),
            lock_pill("Firme", LockLevel::Level2, current_level, palette),
            lock_pill("Bóveda", LockLevel::Level3, current_level, palette),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(30.0))
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let description_line = if let Some(banner) = &app.status_banner {
        text(truncate_chars(banner, 44))
            .size(11)
            .font(FONT_UI_MEDIUM)
            .color(palette.focus_accent)
    } else {
        let desc = match current_level {
            LockLevel::Level1 => "Suave: aviso ligero al abrir apps distractoras.",
            LockLevel::Level2 => "Firme: espera de 15s + reto escrito para salir.",
            LockLevel::Level3 => "Bóveda: bloqueo estricto sin salida anticipada.",
        };
        text(desc).size(11).font(FONT_UI).color(palette.text_muted)
    };

    let shield_section = column![divider, mode_capsule, description_line].spacing(7);

    container(
        column![
            header,
            hero_row,
            Space::with_height(Length::Fill),
            shield_section,
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(16)
    .into()
}

fn active_pill_view<'a>(
    app: &'a HyperlockApp,
    window_id: window::Id,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let state = app.timer.state();
    let paused = app.timer.is_paused();

    let (dot_color, phase) = if paused {
        (palette.paused_accent, HorizonPhase::Paused)
    } else {
        match state {
            TimerState::Idle => (palette.text_muted, HorizonPhase::Focus),
            TimerState::Focus { .. } => (palette.focus_accent, HorizonPhase::Focus),
            TimerState::FlowExtension { .. } => (palette.flow_accent, HorizonPhase::FlowExtension),
            TimerState::CircuitBreaker { .. } => {
                (palette.paused_accent, HorizonPhase::CircuitBreaker)
            }
            TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => {
                (palette.break_accent, HorizonPhase::Break)
            }
        }
    };

    let dot = container(Space::new(Length::Fixed(8.0), Length::Fixed(8.0))).style(move |_theme| {
        container::Style {
            background: Some(Background::Color(dot_color)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 4.0.into(),
            },
            text_color: None,
            shadow: Shadow::default(),
        }
    });

    let title_raw: &str = if let Some(banner) = &app.status_banner {
        banner.as_str()
    } else if matches!(state, TimerState::CircuitBreaker { .. }) {
        "Toma pausa"
    } else if matches!(state, TimerState::ShortBreak { .. }) {
        "Descanso corto"
    } else if matches!(state, TimerState::LongBreak { .. }) {
        "Descanso largo"
    } else if app.task_intent.trim().is_empty() {
        "Enfoque profundo"
    } else {
        app.task_intent.trim()
    };

    let title_widget = mouse_area(
        container(
            text(truncate_chars(title_raw, 13))
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(if app.status_banner.is_some() {
                    palette.focus_accent
                } else {
                    palette.text_primary
                }),
        )
        .width(Length::Fill)
        .align_y(Alignment::Center),
    )
    .on_press(Message::DragWindow(window_id));

    let clock = text(app.timer.format_clock(app.config.show_seconds))
        .size(18)
        .font(FONT_MONO_SEMIBOLD)
        .color(if matches!(state, TimerState::CircuitBreaker { .. }) {
            palette.paused_accent
        } else {
            palette.text_primary
        });

    let secondary_btn: Element<'a, Message> = if matches!(state, TimerState::CircuitBreaker { .. })
    {
        button(text("Pausa").size(11).font(FONT_UI_SEMIBOLD))
            .padding([4, 8])
            .style(accent_cta_style(palette, true, Some(palette.paused_accent)))
            .on_press(Message::AcknowledgeCircuitBreaker)
            .into()
    } else if paused {
        button(text("Fin").size(11).font(FONT_UI_MEDIUM))
            .padding([4, 6])
            .style(ghost_button_style(palette))
            .on_press(Message::StopSession)
            .into()
    } else {
        button(text("+5m").size(11).font(FONT_MONO_SEMIBOLD))
            .padding([4, 6])
            .style(ghost_button_style(palette))
            .on_press(Message::ExtendFiveMinutes)
            .into()
    };

    let pause_btn = button(
        container(icons::view_sized(
            if paused {
                IconKind::Play
            } else {
                IconKind::Pause
            },
            if paused {
                palette.paused_accent
            } else {
                palette.text_primary
            },
            11.0,
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(28.0))
    .height(Length::Fixed(28.0))
    .padding(0)
    .style(circular_button_style(palette, 14.0, paused))
    .on_press(Message::TogglePauseSession);

    let pin_btn = button(icons::view_sized(
        IconKind::Pin {
            filled: app.is_pinned,
        },
        if app.is_pinned {
            palette.focus_accent
        } else {
            palette.text_muted
        },
        14.0,
    ))
    .width(Length::Fixed(24.0))
    .height(Length::Fixed(24.0))
    .padding(5)
    .style(header_icon_button_style(palette, app.is_pinned))
    .on_press(Message::TogglePin);

    let top_row = container(
        row![dot, title_widget, clock, secondary_btn, pause_btn, pin_btn,]
            .spacing(6)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([10, 14])
    .align_y(Alignment::Center);

    let horizon = HorizonBar::view(app.timer.progress_ratio(), phase, palette);

    column![top_row, horizon]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn preset_chip<'a>(
    label: &'static str,
    preset: QuickPreset,
    active: QuickPreset,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = preset == active;
    button(text(label).size(11).font(if selected {
        FONT_UI_SEMIBOLD
    } else {
        FONT_UI_MEDIUM
    }))
    .padding([3, 6])
    .style(preset_pill_style(palette, selected))
    .on_press(Message::SelectQuickPreset(preset))
    .into()
}

fn preset_dot<'a>(palette: ThemePalette) -> Element<'a, Message> {
    text("·")
        .size(11)
        .font(FONT_UI)
        .color(palette.text_muted)
        .into()
}

fn lock_pill<'a>(
    label: &'static str,
    level: LockLevel,
    active: LockLevel,
    palette: ThemePalette,
) -> Element<'a, Message> {
    button(
        container(text(label).size(11).font(FONT_UI_MEDIUM))
            .width(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([4, 6])
    .style(segmented_pill_style(palette, level == active))
    .on_press(Message::SelectLockLevel(level))
    .into()
}

fn icon_tooltip<'a>(
    content: impl Into<Element<'a, Message>>,
    tip: &'static str,
    palette: ThemePalette,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(
            text(tip)
                .size(11)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary),
        )
        .padding([4, 8])
        .style(tooltip_box_style(palette)),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .into()
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
