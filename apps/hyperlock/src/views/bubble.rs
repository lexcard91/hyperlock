use iced::widget::{button, column, container, mouse_area, row, text, text_input, tooltip, Space};
use iced::{window, Alignment, Background, Border, Element, Length, Shadow};

use hyperlock_core::{LockLevel, TimerState};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    accent_cta_style, capsule_style, glass_shell_style, header_icon_button_style,
    segmented_pill_style, tonal_button_style, tonal_input_style, tonal_panel_style,
    tooltip_box_style, ThemePalette, FONT_MONO_SEMIBOLD, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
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
        TimerState::Idle => ("LISTO", palette.text_muted),
        TimerState::Focus { .. } => {
            if app.timer.is_paused() {
                ("EN PAUSA", palette.text_muted)
            } else {
                ("ENFOQUE", palette.accent)
            }
        }
        TimerState::FlowExtension { .. } => ("FLOW", palette.flow_accent),
        TimerState::CircuitBreaker { .. } => ("LÍMITE", palette.friction_accent),
        TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => {
            ("DESCANSO", palette.break_accent)
        }
    };

    // Fila 1: punto de estado + etiqueta clara a la izquierda; íconos SVG Audio, Pin y Ajustes a la derecha
    let dot = container(Space::new(7.0, 7.0)).style(move |_t| container::Style {
        background: Some(Background::Color(phase_color)),
        border: Border {
            radius: 3.5.into(),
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
                .font(FONT_UI_SEMIBOLD)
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

    let audio_btn = icon_with_tooltip(
        button(icons::view(
            IconKind::Audio {
                active: app.audio.is_playing(),
            },
            audio_color,
        ))
        .padding([5, 5])
        .style(header_icon_button_style(palette, app.audio.is_playing()))
        .on_press(Message::ToggleBrownNoise),
        if app.audio.is_playing() {
            "Silenciar ruido marrón"
        } else {
            "Activar ruido marrón"
        },
        palette,
    );

    let pin_btn = icon_with_tooltip(
        button(icons::view(
            IconKind::Pin {
                filled: app.is_pinned,
            },
            pin_color,
        ))
        .padding([5, 5])
        .style(header_icon_button_style(palette, app.is_pinned))
        .on_press(Message::TogglePin),
        if app.is_pinned {
            "Desfijar burbuja"
        } else {
            "Fijar siempre visible"
        },
        palette,
    );

    let settings_btn = icon_with_tooltip(
        button(icons::view(IconKind::Settings, gear_color))
            .padding([5, 5])
            .style(header_icon_button_style(
                palette,
                app.configurator_window.is_some(),
            ))
            .on_press(Message::OpenConfigurator),
        "Configuración",
        palette,
    );

    let header = row![drag_handle, audio_btn, pin_btn, settings_btn]
        .spacing(4)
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
                    .font(FONT_UI_MEDIUM)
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

    // Fila 4: Segmented Control claro (Suave · Firme · Bóveda) + controles multimedia Play/Pause/Stop
    let active_level = app.timer.lock_level();
    let segmented_lock = container(
        row![
            level_pill(
                "Suave",
                "Fricción suave: espera 10s + motivo",
                LockLevel::Level1,
                active_level,
                palette,
            ),
            level_pill(
                "Firme",
                "Cerrojo firme: reto de 40 caracteres",
                LockLevel::Level2,
                active_level,
                palette,
            ),
            level_pill(
                "Bóveda",
                "Solo apps permitidas + espera 3m",
                LockLevel::Level3,
                active_level,
                palette,
            ),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let transport_controls: Element<'a, Message> = match app.timer.state() {
        TimerState::Idle => icon_with_tooltip(
            button(icons::view_sized(IconKind::Play, palette.accent_fg, 14.0))
                .padding([8, 12])
                .style(accent_cta_style(palette, true, None))
                .on_press(Message::StartSession),
            "Iniciar enfoque",
            palette,
        ),
        TimerState::CircuitBreaker { .. } => icon_with_tooltip(
            button(icons::view_sized(
                IconKind::BreakCoffee,
                iced::Color::WHITE,
                14.0,
            ))
            .padding([8, 12])
            .style(accent_cta_style(palette, true, Some(palette.break_accent)))
            .on_press(Message::AcknowledgeCircuitBreaker),
            "Tomar descanso",
            palette,
        ),
        _ => {
            let (play_pause_icon, tip) = if app.timer.is_paused() {
                (IconKind::Play, "Reanudar")
            } else {
                (IconKind::Pause, "Pausar")
            };
            row![
                icon_with_tooltip(
                    button(icons::view_sized(play_pause_icon, palette.accent, 14.0))
                        .padding([8, 10])
                        .style(accent_cta_style(palette, false, None))
                        .on_press(Message::TogglePauseSession),
                    tip,
                    palette,
                ),
                icon_with_tooltip(
                    button(icons::view_sized(IconKind::Stop, palette.text_muted, 13.0))
                        .padding([8, 9])
                        .style(tonal_button_style(palette, false))
                        .on_press(Message::StopSession),
                    "Finalizar sesión",
                    palette,
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        }
    };

    let controls_row = row![
        segmented_lock,
        Space::with_width(Length::Fill),
        transport_controls,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(column![header, intent_row, time_bar_row, controls_row].spacing(9))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(14)
        .style(glass_shell_style(palette, 14.0))
        .into()
}

fn level_pill<'a>(
    label: &'static str,
    hint: &'static str,
    level: LockLevel,
    active: LockLevel,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = level == active;
    let btn = button(text(label).size(11).font(if selected {
        FONT_UI_SEMIBOLD
    } else {
        FONT_UI_MEDIUM
    }))
    .padding([5, 8])
    .style(segmented_pill_style(palette, selected))
    .on_press(Message::SelectLockLevel(level));

    tooltip(
        btn,
        container(
            text(hint)
                .size(11)
                .font(FONT_UI)
                .color(palette.text_primary),
        )
        .padding([4, 8])
        .style(tooltip_box_style(palette)),
        tooltip::Position::Top,
    )
    .gap(6)
    .into()
}

fn icon_with_tooltip<'a>(
    content: impl Into<Element<'a, Message>>,
    tip: &'static str,
    palette: ThemePalette,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(text(tip).size(11).font(FONT_UI).color(palette.text_primary))
            .padding([4, 8])
            .style(tooltip_box_style(palette)),
        tooltip::Position::Bottom,
    )
    .gap(5)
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
