use iced::widget::{button, column, container, mouse_area, row, text, text_input, Space};
use iced::{window, Alignment, Background, Border, Element, Length, Shadow};

use hyperlock_core::{LockLevel, TimerState};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    accent_cta_style, capsule_style, glass_shell_style, header_icon_button_style,
    segmented_pill_style, tonal_button_style, tonal_input_style, tonal_panel_style,
    FONT_MONO_SEMIBOLD, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::views::horizon_bar::{HorizonBar, HorizonPhase};
use crate::views::icons::{self, IconKind};

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let palette = app.palette;

    let phase = match app.timer.state() {
        TimerState::Idle => HorizonPhase::Idle,
        TimerState::Focus { .. } => HorizonPhase::Focus,
        TimerState::FlowExtension { .. } => HorizonPhase::FlowExtension,
        TimerState::CircuitBreaker { .. } => HorizonPhase::CircuitBreaker,
        TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => HorizonPhase::Break,
    };

    let (phase_label, phase_color) = match app.timer.state() {
        TimerState::Idle => ("READY", palette.text_muted),
        TimerState::Focus { .. } => {
            if app.timer.is_paused() {
                ("PAUSED", palette.text_muted)
            } else {
                ("FOCUS", palette.accent)
            }
        }
        TimerState::FlowExtension { .. } => ("FLOW", palette.flow_accent),
        TimerState::CircuitBreaker { .. } => ("LIMIT", palette.friction_accent),
        TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => {
            ("BREAK", palette.break_accent)
        }
    };

    // Fila 1: punto de estado + etiqueta discreta a la izquierda; íconos Audio, Pin y Ajustes a la derecha
    let dot = container(Space::new(6.0, 6.0)).style(move |_t| container::Style {
        background: Some(Background::Color(phase_color)),
        border: Border {
            radius: 3.0.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        text_color: None,
    });

    let drag_handle = mouse_area(
        row![
            dot,
            text(phase_label)
                .size(11)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_muted),
            Space::with_width(Length::Fill),
        ]
        .spacing(7)
        .align_y(Alignment::Center)
        .height(Length::Fixed(24.0)),
    )
    .on_press(Message::DragWindow(window_id));

    let audio_color = if app.audio.is_playing() {
        palette.accent
    } else {
        palette.text_muted
    };
    let pin_color = if app.is_pinned {
        palette.accent
    } else {
        palette.text_muted
    };
    let gear_color = if app.configurator_window.is_some() {
        palette.text_primary
    } else {
        palette.text_muted
    };

    let header = row![
        drag_handle,
        button(icons::view(IconKind::AudioWaves, audio_color))
            .padding([5, 5])
            .style(header_icon_button_style(palette, app.audio.is_playing()))
            .on_press(Message::ToggleBrownNoise),
        button(icons::view(
            IconKind::Pin {
                filled: app.is_pinned,
            },
            pin_color,
        ))
        .padding([5, 5])
        .style(header_icon_button_style(palette, app.is_pinned))
        .on_press(Message::TogglePin),
        button(icons::view(IconKind::Gear, gear_color))
            .padding([5, 5])
            .style(header_icon_button_style(
                palette,
                app.configurator_window.is_some(),
            ))
            .on_press(Message::OpenConfigurator),
    ]
    .spacing(3)
    .height(Length::Fixed(24.0))
    .align_y(Alignment::Center);

    // Fila 2: input limpio de tarea
    let intent_row: Element<'a, Message> = match app.timer.state() {
        TimerState::Idle => text_input("¿En qué vas a anclar tu atención?", &app.task_intent)
            .on_input(Message::TaskIntentChanged)
            .on_submit(Message::StartSession)
            .font(FONT_UI)
            .padding([7, 10])
            .size(13)
            .style(tonal_input_style(palette))
            .into(),
        _ => {
            let label = if app.task_intent.trim().is_empty() {
                "Sesión activa".to_string()
            } else {
                truncate_chars(app.task_intent.trim(), 38)
            };
            container(
                text(label)
                    .size(13)
                    .font(FONT_UI)
                    .color(palette.text_primary),
            )
            .width(Length::Fill)
            .padding([7, 10])
            .style(tonal_panel_style(palette, 8.0))
            .into()
        }
    };

    // Fila 3: contador tabular (JetBrains Mono) a la izquierda + HorizonBar ocupando el ancho restante
    let clock_str = app.timer.format_clock(app.config.show_seconds);
    let clock_btn = button(
        text(clock_str)
            .size(28)
            .font(FONT_MONO_SEMIBOLD)
            .color(palette.text_primary),
    )
    .padding(0)
    .style(move |_t, status| button::Style {
        background: None,
        text_color: match status {
            button::Status::Hovered => palette.accent,
            _ => palette.text_primary,
        },
        border: Border::default(),
        shadow: Shadow::default(),
    })
    .on_press(Message::ToggleShowSeconds);

    let time_bar_row = row![
        clock_btn,
        HorizonBar::view(app.timer.progress_ratio(), phase, palette),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    // Fila 4: Segmented Control unificado L1 · L2 · L3 a la izquierda + botón Iniciar/Pausar con acento del sistema
    let active_level = app.timer.lock_level();
    let segmented_lock = container(
        row![
            level_pill("L1", LockLevel::Level1, active_level, palette),
            level_pill("L2", LockLevel::Level2, active_level, palette),
            level_pill("L3", LockLevel::Level3, active_level, palette),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let primary_action: Element<'a, Message> = match app.timer.state() {
        TimerState::Idle => button(text("Iniciar").size(12).font(FONT_UI_SEMIBOLD))
            .padding([7, 16])
            .style(accent_cta_style(palette, true, None))
            .on_press(Message::StartSession)
            .into(),
        TimerState::CircuitBreaker { .. } => {
            button(text("Descanso").size(12).font(FONT_UI_SEMIBOLD))
                .padding([7, 14])
                .style(accent_cta_style(palette, true, Some(palette.break_accent)))
                .on_press(Message::AcknowledgeCircuitBreaker)
                .into()
        }
        _ => {
            let pause_label = if app.timer.is_paused() {
                "Reanudar"
            } else {
                "Pausar"
            };
            row![
                button(text(pause_label).size(12).font(FONT_UI_SEMIBOLD))
                    .padding([7, 14])
                    .style(accent_cta_style(palette, false, None))
                    .on_press(Message::TogglePauseSession),
                button(icons::view(IconKind::StopSquare, palette.text_muted))
                    .padding([7, 7])
                    .style(tonal_button_style(palette, false))
                    .on_press(Message::StopSession),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        }
    };

    let controls_row = row![
        segmented_lock,
        Space::with_width(Length::Fill),
        primary_action,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(column![header, intent_row, time_bar_row, controls_row].spacing(9))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(14)
        .style(glass_shell_style(palette, 16.0))
        .into()
}

fn level_pill<'a>(
    label: &'static str,
    level: LockLevel,
    active: LockLevel,
    palette: crate::theme::ThemePalette,
) -> Element<'a, Message> {
    let selected = level == active;
    button(text(label).size(11).font(if selected {
        FONT_UI_SEMIBOLD
    } else {
        FONT_UI_MEDIUM
    }))
    .padding([5, 9])
    .style(segmented_pill_style(palette, selected))
    .on_press(Message::SelectLockLevel(level))
    .into()
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    let mut chars = input.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() && max_chars > 1 {
        let shortened: String = collected.chars().take(max_chars - 1).collect();
        format!("{shortened}…")
    } else {
        collected
    }
}
