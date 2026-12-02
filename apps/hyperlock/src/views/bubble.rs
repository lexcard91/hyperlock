use iced::widget::{button, column, container, mouse_area, row, text, text_input, Space};
use iced::{window, Alignment, Background, Border, Color, Element, Length, Shadow};

use hyperlock_core::{LockLevel, TimerState};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    accent_button_style, elevated_card_style, ghost_button_style, glass_input_style,
    glass_window_style, ACCENT_BREAK, ACCENT_FLOW, ACCENT_FOCUS, ACCENT_FRICTION, JETBRAINS_MONO,
    TEXT_MUTED, TEXT_PRIMARY,
};
use crate::views::horizon_bar::{HorizonBar, HorizonPhase};

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let phase = match app.timer.state() {
        TimerState::Idle => HorizonPhase::Idle,
        TimerState::Focus { .. } => HorizonPhase::Focus,
        TimerState::FlowExtension { .. } => HorizonPhase::FlowExtension,
        TimerState::CircuitBreaker { .. } => HorizonPhase::CircuitBreaker,
        TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => HorizonPhase::Break,
    };

    let (phase_label, phase_color) = match app.timer.state() {
        TimerState::Idle => ("READY", TEXT_MUTED),
        TimerState::Focus { .. } => {
            if app.timer.is_paused() {
                ("PAUSED", TEXT_MUTED)
            } else {
                ("FOCUS", ACCENT_FOCUS)
            }
        }
        TimerState::FlowExtension { .. } => ("FLOW", ACCENT_FLOW),
        TimerState::CircuitBreaker { .. } => ("LIMIT", ACCENT_FRICTION),
        TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => ("BREAK", ACCENT_BREAK),
    };

    let dot = container(Space::new(8.0, 8.0)).style(move |_t| container::Style {
        background: Some(Background::Color(phase_color)),
        border: Border {
            radius: 4.0.into(),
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
                .font(JETBRAINS_MONO)
                .color(phase_color),
            Space::with_width(Length::Fill),
        ]
        .spacing(7)
        .align_y(Alignment::Center)
        .height(Length::Fixed(24.0)),
    )
    .on_press(Message::DragWindow(window_id));

    let header = row![
        drag_handle,
        button(text("~").size(12).font(JETBRAINS_MONO))
            .padding([3, 7])
            .style(ghost_button_style(app.audio.is_playing()))
            .on_press(Message::ToggleBrownNoise),
        button(text("CFG").size(10).font(JETBRAINS_MONO))
            .padding([4, 7])
            .style(ghost_button_style(app.configurator_window.is_some()))
            .on_press(Message::OpenConfigurator),
        button(text("—").size(11).font(JETBRAINS_MONO))
            .padding([3, 7])
            .style(ghost_button_style(false))
            .on_press(Message::MinimizeBubbleToTray),
    ]
    .spacing(5)
    .height(Length::Fixed(28.0))
    .align_y(Alignment::Center);

    let intent_block: Element<'a, Message> = match app.timer.state() {
        TimerState::Idle => text_input("¿En qué vas a anclar tu atención?", &app.task_intent)
            .on_input(Message::TaskIntentChanged)
            .on_submit(Message::StartSession)
            .padding([6, 9])
            .size(12)
            .style(glass_input_style)
            .into(),
        _ => {
            let label = if app.task_intent.trim().is_empty() {
                "Sesión activa".to_string()
            } else {
                truncate_chars(app.task_intent.trim(), 34)
            };
            container(text(label).size(12).color(TEXT_PRIMARY))
                .width(Length::Fill)
                .padding([6, 9])
                .style(elevated_card_style(8.0))
                .into()
        }
    };

    let clock_str = app.timer.format_clock(app.config.show_seconds);
    let energy_mins = (app.timer.session_focus_secs() + app.timer.session_flow_secs()) / 60;

    let clock_row = row![
        button(
            text(clock_str)
                .size(22)
                .font(JETBRAINS_MONO)
                .color(TEXT_PRIMARY),
        )
        .padding([1, 4])
        .style(clock_button_style)
        .on_press(Message::ToggleShowSeconds),
        Space::with_width(Length::Fill),
        text(format!("{energy_mins}m"))
            .size(11)
            .font(JETBRAINS_MONO)
            .color(TEXT_MUTED),
    ]
    .align_y(Alignment::Center);

    let progress_block = column![
        HorizonBar::view(app.timer.progress_ratio(), phase),
        clock_row,
    ]
    .spacing(4);

    let active_level = app.timer.lock_level();
    let lock_selector = row![
        level_chip("L1", LockLevel::Level1, active_level),
        level_chip("L2", LockLevel::Level2, active_level),
        level_chip("L3", LockLevel::Level3, active_level),
    ]
    .spacing(3);

    let primary_action: Element<'a, Message> = match app.timer.state() {
        TimerState::Idle => button(text("Iniciar").size(12).font(JETBRAINS_MONO))
            .padding([6, 12])
            .style(accent_button_style(ACCENT_FOCUS))
            .on_press(Message::StartSession)
            .into(),
        TimerState::CircuitBreaker { .. } => button(text("Descanso").size(11).font(JETBRAINS_MONO))
            .padding([6, 10])
            .style(accent_button_style(ACCENT_BREAK))
            .on_press(Message::AcknowledgeCircuitBreaker)
            .into(),
        _ => {
            let pause_label = if app.timer.is_paused() {
                "Reanudar"
            } else {
                "Pausar"
            };
            row![
                button(text(pause_label).size(11).font(JETBRAINS_MONO))
                    .padding([6, 10])
                    .style(accent_button_style(phase_color))
                    .on_press(Message::TogglePauseSession),
                button(text("■").size(11).font(JETBRAINS_MONO))
                    .padding([6, 8])
                    .style(ghost_button_style(false))
                    .on_press(Message::StopSession),
            ]
            .spacing(4)
            .into()
        }
    };

    let footer = row![
        lock_selector,
        Space::with_width(Length::Fill),
        primary_action,
        button(text("+").size(13).font(JETBRAINS_MONO))
            .padding([5, 9])
            .style(ghost_button_style(false))
            .on_press(Message::OpenBrainDump),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    container(
        column![
            header,
            intent_block,
            progress_block,
            Space::with_height(Length::Fill),
            footer,
        ]
        .spacing(7),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(12)
    .style(glass_window_style(16.0))
    .into()
}

fn level_chip<'a>(
    label: &'static str,
    level: LockLevel,
    active: LockLevel,
) -> Element<'a, Message> {
    button(text(label).size(10).font(JETBRAINS_MONO))
        .padding([5, 7])
        .style(ghost_button_style(level == active))
        .on_press(Message::SelectLockLevel(level))
        .into()
}

fn clock_button_style(_theme: &iced::Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Some(Background::Color(Color::from_rgba8(255, 255, 255, 0.06))),
        button::Status::Pressed => Some(Background::Color(Color::from_rgba8(255, 255, 255, 0.10))),
        _ => None,
    };
    button::Style {
        background: bg,
        text_color: TEXT_PRIMARY,
        border: Border {
            radius: 6.0.into(),
            ..Default::default()
        },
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
