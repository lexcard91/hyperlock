use iced::widget::{button, column, container, mouse_area, row, text, text_input, tooltip, Space};
use iced::{window, Alignment, Background, Border, Color, Element, Length, Shadow};

use hyperlock_core::{LockLevel, TimerState};

use crate::app::{HyperlockApp, Message, QuickPreset};
use crate::theme::{
    accent_cta_style, capsule_style, glass_shell_style, header_icon_button_style,
    segmented_pill_style, tonal_button_style, tonal_input_style, tooltip_box_style, ThemePalette,
    FONT_MONO_SEMIBOLD, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::views::horizon_bar::{HorizonBar, HorizonPhase};
use crate::views::icons::{self, IconKind};

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let palette = app.palette;

    let body = if matches!(app.timer.state(), TimerState::Idle) {
        idle_view(app, window_id, palette)
    } else {
        active_pill_view(app, window_id, palette)
    };

    let radius = if matches!(app.timer.state(), TimerState::Idle) {
        16.0
    } else {
        14.0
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
    let status_dot =
        container(Space::new(Length::Fixed(7.0), Length::Fixed(7.0))).style(move |_theme| {
            container::Style {
                background: Some(Background::Color(palette.text_muted)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 4.0.into(),
                },
                text_color: None,
                shadow: Shadow::default(),
            }
        });

    let preset_capsule = container(
        row![
            preset_chip("5m", QuickPreset::Mins5, app.quick_preset, palette),
            preset_chip("25m", QuickPreset::Mins25, app.quick_preset, palette),
            preset_chip("45m", QuickPreset::Mins45, app.quick_preset, palette),
            preset_chip("Flow", QuickPreset::Flow, app.quick_preset, palette),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let drag_handle = mouse_area(Space::new(Length::Fill, Length::Fixed(24.0)))
        .on_press(Message::DragWindow(window_id));

    let audio_active = app.audio.is_playing();
    let audio_btn = icon_tooltip(
        button(icons::view_sized(
            IconKind::Audio {
                active: audio_active,
            },
            if audio_active {
                palette.accent
            } else {
                palette.text_muted
            },
            14.0,
        ))
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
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
                palette.accent
            } else {
                palette.text_muted
            },
            14.0,
        ))
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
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
            14.0,
        ))
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
        .padding(5)
        .style(header_icon_button_style(palette, false))
        .on_press(Message::OpenConfigurator),
        "Configuración",
        palette,
    );

    let header = row![
        status_dot,
        preset_capsule,
        drag_handle,
        audio_btn,
        pin_btn,
        settings_btn,
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let intent_input = text_input("¿En qué vas a trabajar?", &app.task_intent)
        .on_input(Message::TaskIntentChanged)
        .on_submit(Message::StartSession)
        .font(FONT_UI)
        .padding([8, 10])
        .size(12)
        .style(tonal_input_style(palette));

    let recent_row: Element<'a, Message> = if app.recent_tasks.is_empty() {
        container(
            text("Enter para iniciar · Ctrl+Shift+Space para Brain Dump")
                .size(11)
                .font(FONT_UI)
                .color(palette.text_muted),
        )
        .height(Length::Fixed(24.0))
        .align_y(Alignment::Center)
        .into()
    } else {
        let mut chips = row![text("Recientes:")
            .size(11)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_muted)]
        .spacing(6)
        .align_y(Alignment::Center);

        for (idx, title) in app.recent_tasks.iter().enumerate() {
            let short = truncate_chars(title, 16);
            chips = chips.push(
                button(text(short).size(11).font(FONT_UI_MEDIUM))
                    .padding([4, 8])
                    .style(tonal_button_style(palette, false))
                    .on_press(Message::StartRecentTask(idx)),
            );
        }

        container(chips)
            .height(Length::Fixed(24.0))
            .align_y(Alignment::Center)
            .into()
    };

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
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let start_btn = button(
        row![
            icons::view_sized(IconKind::Play, palette.accent_fg, 11.0),
            text("Iniciar").size(12).font(FONT_UI_SEMIBOLD),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([7, 14])
    .style(accent_cta_style(palette, true, None))
    .on_press(Message::StartSession);

    let action_row = row![mode_capsule, Space::with_width(Length::Fill), start_btn]
        .spacing(8)
        .align_y(Alignment::Center);

    let description_line = if let Some(banner) = &app.status_banner {
        text(truncate_chars(banner, 48))
            .size(11)
            .font(FONT_UI_MEDIUM)
            .color(palette.accent)
    } else {
        let desc = match current_level {
            LockLevel::Level1 => "Suave: aviso ligero al abrir apps distractoras.",
            LockLevel::Level2 => "Firme: espera de 15s + reto escrito para salir.",
            LockLevel::Level3 => "Bóveda: bloqueo estricto sin salida anticipada.",
        };
        text(desc).size(11).font(FONT_UI).color(palette.text_muted)
    };

    container(
        column![
            header,
            intent_input,
            recent_row,
            action_row,
            description_line,
        ]
        .spacing(7),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([12, 12])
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
        (palette.paused_accent, HorizonPhase::Focus)
    } else {
        match state {
            TimerState::Idle => (palette.text_muted, HorizonPhase::Idle),
            TimerState::Focus { .. } => (palette.focus_accent, HorizonPhase::Focus),
            TimerState::FlowExtension { .. } => (palette.flow_accent, HorizonPhase::FlowExtension),
            TimerState::CircuitBreaker { .. } => {
                (palette.friction_accent, HorizonPhase::CircuitBreaker)
            }
            TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => {
                (palette.break_accent, HorizonPhase::Break)
            }
        }
    };

    let dot = container(Space::new(Length::Fixed(7.0), Length::Fixed(7.0))).style(move |_theme| {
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
        "Límite · Toma pausa"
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
            text(truncate_chars(title_raw, 15))
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(if app.status_banner.is_some() {
                    palette.accent
                } else {
                    palette.text_primary
                }),
        )
        .width(Length::Fill)
        .align_y(Alignment::Center),
    )
    .on_press(Message::DragWindow(window_id));

    let clock = text(app.timer.format_clock(app.config.show_seconds))
        .size(16)
        .font(FONT_MONO_SEMIBOLD)
        .color(if matches!(state, TimerState::CircuitBreaker { .. }) {
            palette.friction_accent
        } else {
            palette.text_primary
        });

    let extend_or_break_btn: Element<'a, Message> =
        if matches!(state, TimerState::CircuitBreaker { .. }) {
            button(text("Pausa").size(11).font(FONT_UI_SEMIBOLD))
                .padding([3, 7])
                .style(accent_cta_style(
                    palette,
                    true,
                    Some(palette.friction_accent),
                ))
                .on_press(Message::AcknowledgeCircuitBreaker)
                .into()
        } else {
            button(text("+5m").size(11).font(FONT_MONO_SEMIBOLD))
                .padding([3, 6])
                .style(tonal_button_style(palette, false))
                .on_press(Message::ExtendFiveMinutes)
                .into()
        };

    let pause_btn = button(icons::view_sized(
        if paused {
            IconKind::Play
        } else {
            IconKind::Pause
        },
        if paused {
            palette.paused_accent
        } else {
            palette.text_muted
        },
        13.0,
    ))
    .width(Length::Fixed(22.0))
    .height(Length::Fixed(22.0))
    .padding(4)
    .style(header_icon_button_style(palette, paused))
    .on_press(Message::TogglePauseSession);

    let pin_btn = button(icons::view_sized(
        IconKind::Pin {
            filled: app.is_pinned,
        },
        if app.is_pinned {
            palette.accent
        } else {
            palette.text_muted
        },
        13.0,
    ))
    .width(Length::Fixed(22.0))
    .height(Length::Fixed(22.0))
    .padding(4)
    .style(header_icon_button_style(palette, app.is_pinned))
    .on_press(Message::TogglePin);

    let stop_btn = button(icons::view_sized(IconKind::Stop, palette.text_muted, 11.0))
        .width(Length::Fixed(22.0))
        .height(Length::Fixed(22.0))
        .padding(5)
        .style(header_icon_button_style(palette, false))
        .on_press(Message::StopSession);

    let top_row = row![
        dot,
        title_widget,
        clock,
        extend_or_break_btn,
        pause_btn,
        pin_btn,
        stop_btn,
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let horizon = HorizonBar::view(app.timer.progress_ratio(), phase, palette);

    container(column![top_row, horizon].spacing(6))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([8, 10])
        .into()
}

fn preset_chip<'a>(
    label: &'static str,
    preset: QuickPreset,
    active: QuickPreset,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let is_flow = matches!(preset, QuickPreset::Flow);
    button(text(label).size(11).font(if is_flow {
        FONT_UI_SEMIBOLD
    } else {
        FONT_MONO_SEMIBOLD
    }))
    .padding([3, 7])
    .style(segmented_pill_style(palette, preset == active))
    .on_press(Message::SelectQuickPreset(preset))
    .into()
}

fn lock_pill<'a>(
    label: &'static str,
    level: LockLevel,
    active: LockLevel,
    palette: ThemePalette,
) -> Element<'a, Message> {
    button(text(label).size(11).font(FONT_UI_MEDIUM))
        .padding([5, 8])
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
