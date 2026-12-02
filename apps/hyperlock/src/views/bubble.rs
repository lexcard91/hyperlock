use iced::widget::{button, column, container, mouse_area, row, text, text_input, tooltip, Space};
use iced::{window, Alignment, Background, Border, Color, Element, Length, Shadow};

use hyperlock_core::{LockLevel, TimerState};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    bubble_shell_style, capsule_style, ghost_button_style, header_icon_button_style,
    inline_input_style, primary_button_style, segmented_pill_style, tooltip_box_style,
    ThemePalette, FONT_MONO_SEMIBOLD, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::ui::icons::{self, IconKind};
use crate::views::dial::FocusDial;
use crate::views::horizon_bar::{HorizonBar, HorizonPhase};

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let palette = app.palette;
    let level = app.timer.lock_level();

    let (body, radius) = if matches!(app.timer.state(), TimerState::Idle) {
        (idle_view(app, window_id, palette), 16.0)
    } else {
        (active_pill_view(app, window_id, palette), 26.0)
    };

    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(bubble_shell_style(palette, radius, level))
        .into()
}

fn idle_view<'a>(
    app: &'a HyperlockApp,
    window_id: window::Id,
    palette: ThemePalette,
) -> Element<'a, Message> {
    // Fila 1 (28px): Input inline sin borde + 3 botones ghost icon (Audio, Pin, Settings)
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
        button(icons::lucide(
            if audio_active {
                IconKind::Volume2
            } else {
                IconKind::VolumeX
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
        button(icons::lucide(
            if app.is_pinned {
                IconKind::Pin
            } else {
                IconKind::PinOff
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
            "Desfijar burbuja"
        } else {
            "Fijar siempre visible"
        },
        palette,
    );

    let settings_btn = icon_tooltip(
        button(icons::lucide(IconKind::Settings, palette.text_muted, 15.0))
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

    let drag_gap = mouse_area(Space::new(Length::Fill, Length::Fixed(16.0)))
        .on_press(Message::DragWindow(window_id));

    // Fila 2 (96px): Dial graduado 96x96 a la izquierda + Selector de bloqueo y CTA Iniciar a la derecha
    let dial = FocusDial::view(app.quick_preset, app.config.show_seconds, palette);

    let current_level = app.timer.lock_level();
    let lock_selector = container(
        row![
            lock_segment(
                "Suave",
                IconKind::ShieldAlert,
                LockLevel::Level1,
                current_level,
                palette
            ),
            lock_segment(
                "Firme",
                IconKind::Lock,
                LockLevel::Level2,
                current_level,
                palette
            ),
            lock_segment(
                "Bóveda",
                IconKind::ShieldCheck,
                LockLevel::Level3,
                current_level,
                palette
            ),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(34.0))
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let start_btn = button(
        container(
            row![
                icons::lucide(IconKind::Play, palette.accent_fg, 14.0),
                text("Iniciar").size(13).font(FONT_UI_SEMIBOLD),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(40.0))
    .padding(0)
    .style(primary_button_style(palette, 10.0, None))
    .on_press(Message::StartSession);

    let right_col = container(
        column![lock_selector, start_btn]
            .spacing(12)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(96.0))
    .align_y(Alignment::Center);

    let hero_row = row![dial, right_col]
        .spacing(16)
        .height(Length::Fixed(96.0))
        .align_y(Alignment::Center);

    container(column![header, drag_gap, hero_row])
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
    let is_break = matches!(
        state,
        TimerState::ShortBreak { .. } | TimerState::LongBreak { .. }
    );
    let is_circuit_breaker = matches!(state, TimerState::CircuitBreaker { .. });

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

    let title_raw: &str = if is_break {
        "Descanso"
    } else if is_circuit_breaker {
        "Límite"
    } else if app.task_intent.trim().is_empty() {
        "Enfoque"
    } else {
        app.task_intent.trim()
    };

    let title_widget = mouse_area(
        container(
            text(truncate_chars(
                title_raw,
                if app.bubble_hovered { 11 } else { 20 },
            ))
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        )
        .width(Length::Fill)
        .align_y(Alignment::Center),
    )
    .on_press(Message::DragWindow(window_id));

    let clock = text(app.timer.format_clock(app.config.show_seconds))
        .size(16)
        .font(FONT_MONO_SEMIBOLD)
        .color(if is_circuit_breaker || paused {
            palette.paused_accent
        } else {
            palette.text_primary
        });

    let mut top_row = row![dot, title_widget, clock]
        .spacing(6)
        .align_y(Alignment::Center);

    if app.bubble_hovered {
        if is_circuit_breaker {
            top_row = top_row.push(
                button(text("Descanso").size(11).font(FONT_UI_SEMIBOLD))
                    .padding([3, 7])
                    .style(primary_button_style(
                        palette,
                        6.0,
                        Some(palette.paused_accent),
                    ))
                    .on_press(Message::AcknowledgeCircuitBreaker),
            );
        } else if is_break {
            top_row = top_row.push(
                button(icons::lucide(
                    IconKind::SkipForward,
                    palette.text_muted,
                    13.0,
                ))
                .width(Length::Fixed(24.0))
                .height(Length::Fixed(24.0))
                .padding(5)
                .style(header_icon_button_style(palette, false))
                .on_press(Message::StopSession),
            );
        } else if paused {
            top_row = top_row.push(
                button(icons::lucide(IconKind::X, palette.text_muted, 13.0))
                    .width(Length::Fixed(24.0))
                    .height(Length::Fixed(24.0))
                    .padding(5)
                    .style(header_icon_button_style(palette, false))
                    .on_press(Message::StopSession),
            );
        } else {
            top_row = top_row.push(
                button(text("+5m").size(11).font(FONT_MONO_SEMIBOLD))
                    .padding([3, 6])
                    .style(ghost_button_style(palette))
                    .on_press(Message::ExtendFiveMinutes),
            );
        }

        if !is_circuit_breaker {
            top_row = top_row.push(
                button(icons::lucide(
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
                    13.0,
                ))
                .width(Length::Fixed(24.0))
                .height(Length::Fixed(24.0))
                .padding(5)
                .style(header_icon_button_style(palette, paused))
                .on_press(Message::TogglePauseSession),
            );
        }

        top_row = top_row.push(
            button(icons::lucide(
                if app.is_pinned {
                    IconKind::Pin
                } else {
                    IconKind::PinOff
                },
                if app.is_pinned {
                    palette.focus_accent
                } else {
                    palette.text_muted
                },
                13.0,
            ))
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .padding(5)
            .style(header_icon_button_style(palette, app.is_pinned))
            .on_press(Message::TogglePin),
        );
    }

    let content_row = container(top_row)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([0, 14])
        .align_y(Alignment::Center);

    let horizon = HorizonBar::view(app.timer.progress_ratio(), phase, palette);

    mouse_area(
        column![content_row, horizon]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_enter(Message::BubbleHovered(true))
    .on_exit(Message::BubbleHovered(false))
    .into()
}

fn lock_segment<'a>(
    label: &'static str,
    icon: IconKind,
    level: LockLevel,
    active: LockLevel,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = level == active;
    let icon_color = if selected {
        palette.text_primary
    } else {
        palette.text_muted
    };
    button(
        container(
            row![
                icons::lucide(icon, icon_color, 12.0),
                text(label).size(11).font(FONT_UI_MEDIUM),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([2, 4])
    .style(segmented_pill_style(palette, selected))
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
