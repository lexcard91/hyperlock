use iced::widget::{button, column, container, mouse_area, row, text, text_input, Space};
use iced::{window, Alignment, Background, Border, Element, Length, Shadow};

use hyperlock_core::{LockLevel, TimerState};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    capsule_style, glass_shell_style, header_icon_button_style, primary_cta_style,
    segmented_pill_style, tonal_button_style, tonal_input_style, tonal_panel_style, ACCENT_BREAK,
    ACCENT_FLOW, ACCENT_FOCUS, ACCENT_FRICTION, FONT_MONO, FONT_MONO_SEMIBOLD, FONT_UI,
    FONT_UI_MEDIUM, FONT_UI_SEMIBOLD, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::views::horizon_bar::{HorizonBar, HorizonPhase};
use crate::views::icons::{self, IconKind};

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let phase = match app.timer.state() {
        TimerState::Idle => HorizonPhase::Idle,
        TimerState::Focus { .. } => HorizonPhase::Focus,
        TimerState::FlowExtension { .. } => HorizonPhase::FlowExtension,
        TimerState::CircuitBreaker { .. } => HorizonPhase::CircuitBreaker,
        TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => HorizonPhase::Break,
    };

    let (phase_label, phase_color) = match app.timer.state() {
        TimerState::Idle => ("R E A D Y", TEXT_MUTED),
        TimerState::Focus { .. } => {
            if app.timer.is_paused() {
                ("P A U S E D", TEXT_MUTED)
            } else {
                ("F O C U S", ACCENT_FOCUS)
            }
        }
        TimerState::FlowExtension { .. } => ("F L O W", ACCENT_FLOW),
        TimerState::CircuitBreaker { .. } => ("L I M I T", ACCENT_FRICTION),
        TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => ("B R E A K", ACCENT_BREAK),
    };

    // Fila 1 (Header 24px): punto 6px + etiqueta discreta + 3 íconos vectoriales sin borde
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
                .color(TEXT_MUTED),
            Space::with_width(Length::Fill),
        ]
        .spacing(7)
        .align_y(Alignment::Center)
        .height(Length::Fixed(24.0)),
    )
    .on_press(Message::DragWindow(window_id));

    let audio_color = if app.audio.is_playing() {
        ACCENT_FOCUS
    } else {
        TEXT_MUTED
    };
    let gear_color = if app.configurator_window.is_some() {
        TEXT_PRIMARY
    } else {
        TEXT_MUTED
    };

    let header = row![
        drag_handle,
        button(icons::view(IconKind::AudioWaves, audio_color))
            .padding([5, 5])
            .style(header_icon_button_style(app.audio.is_playing()))
            .on_press(Message::ToggleBrownNoise),
        button(icons::view(IconKind::Gear, gear_color))
            .padding([5, 5])
            .style(header_icon_button_style(app.configurator_window.is_some()))
            .on_press(Message::OpenConfigurator),
        button(icons::view(IconKind::MinimizeLine, TEXT_MUTED))
            .padding([5, 5])
            .style(header_icon_button_style(false))
            .on_press(Message::MinimizeBubbleToTray),
    ]
    .spacing(4)
    .height(Length::Fixed(24.0))
    .align_y(Alignment::Center);

    // Fila 2 (Anclaje de tarea): input sin borde con fondo sutil rgba(255,255,255,0.04)
    let intent_row: Element<'a, Message> = match app.timer.state() {
        TimerState::Idle => text_input("¿En qué vas a anclar tu atención?", &app.task_intent)
            .on_input(Message::TaskIntentChanged)
            .on_submit(Message::StartSession)
            .font(FONT_UI)
            .padding([8, 10])
            .size(13)
            .style(tonal_input_style)
            .into(),
        _ => {
            let label = if app.task_intent.trim().is_empty() {
                "Sesión activa".to_string()
            } else {
                truncate_chars(app.task_intent.trim(), 38)
            };
            container(text(label).size(13).font(FONT_UI).color(TEXT_PRIMARY))
                .width(Length::Fill)
                .padding([8, 10])
                .style(tonal_panel_style(8.0))
                .into()
        }
    };

    // Fila 3 (Tiempo + Horizon Bar integrada): contador 28px semibold JetBrains Mono pegado a la izquierda
    let clock_str = app.timer.format_clock(app.config.show_seconds);
    let flow_mins = app.timer.session_flow_secs() / 60;
    let focus_mins = app.timer.session_focus_secs() / 60;
    let metric_label = match app.timer.state() {
        TimerState::FlowExtension { .. } | TimerState::CircuitBreaker { .. } => {
            format!("+{flow_mins}m")
        }
        _ if flow_mins > 0 => format!("+{flow_mins}m"),
        _ => format!("+{focus_mins}m"),
    };

    let clock_btn = button(
        text(clock_str)
            .size(28)
            .font(FONT_MONO_SEMIBOLD)
            .color(TEXT_PRIMARY),
    )
    .padding(0)
    .style(transparent_clock_button_style)
    .on_press(Message::ToggleShowSeconds);

    let bar_column = column![
        row![
            Space::with_width(Length::Fill),
            text(metric_label)
                .size(11)
                .font(FONT_MONO)
                .color(TEXT_MUTED),
        ],
        HorizonBar::view(app.timer.progress_ratio(), phase),
    ]
    .spacing(5)
    .width(Length::Fill);

    let time_bar_row = row![clock_btn, bar_column]
        .spacing(12)
        .align_y(Alignment::Center);

    // Fila 4 (Controles inferiores): cápsula oscura L1 · L2 · L3 + botón + vectorial + botón primario
    let active_level = app.timer.lock_level();
    let segmented_lock = container(
        row![
            level_pill("L1", LockLevel::Level1, active_level),
            level_pill("L2", LockLevel::Level2, active_level),
            level_pill("L3", LockLevel::Level3, active_level),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(capsule_style(8.0));

    let primary_action: Element<'a, Message> = match app.timer.state() {
        TimerState::Idle => button(text("Iniciar").size(12).font(FONT_UI_SEMIBOLD))
            .padding([7, 14])
            .style(primary_cta_style(true, ACCENT_FOCUS))
            .on_press(Message::StartSession)
            .into(),
        TimerState::CircuitBreaker { .. } => {
            button(text("Descanso").size(12).font(FONT_UI_SEMIBOLD))
                .padding([7, 12])
                .style(primary_cta_style(false, ACCENT_BREAK))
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
                    .padding([7, 12])
                    .style(primary_cta_style(false, phase_color))
                    .on_press(Message::TogglePauseSession),
                button(icons::view(IconKind::StopSquare, TEXT_MUTED))
                    .padding([7, 7])
                    .style(tonal_button_style(false))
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
        button(icons::view(IconKind::Plus, TEXT_PRIMARY))
            .padding([7, 7])
            .style(tonal_button_style(false))
            .on_press(Message::OpenBrainDump),
        primary_action,
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    container(column![header, intent_row, time_bar_row, controls_row].spacing(10))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(14)
        .style(glass_shell_style(16.0))
        .into()
}

fn level_pill<'a>(
    label: &'static str,
    level: LockLevel,
    active: LockLevel,
) -> Element<'a, Message> {
    let selected = level == active;
    button(text(label).size(11).font(if selected {
        FONT_UI_SEMIBOLD
    } else {
        FONT_UI_MEDIUM
    }))
    .padding([5, 9])
    .style(segmented_pill_style(selected))
    .on_press(Message::SelectLockLevel(level))
    .into()
}

fn transparent_clock_button_style(_theme: &iced::Theme, status: button::Status) -> button::Style {
    let text_color = match status {
        button::Status::Hovered => ACCENT_FOCUS,
        _ => TEXT_PRIMARY,
    };
    button::Style {
        background: None,
        text_color,
        border: Border::default(),
        shadow: Shadow::default(),
    }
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
