use iced::widget::{
    button, column, container, mouse_area, row, scrollable, slider, text, text_input, Space,
};
use iced::{window, Alignment, Element, Length};

use hyperlock_config::BubbleAnchor;
use hyperlock_core::{RuleKind, RuleMode};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    accent_button_style, elevated_card_style, ghost_button_style, glass_input_style,
    glass_window_style, ACCENT_BREAK, ACCENT_FOCUS, ACCENT_FRICTION, JETBRAINS_MONO, TEXT_MUTED,
    TEXT_PRIMARY,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConfiguratorSection {
    #[default]
    Rules,
    Timing,
    BehaviorAudio,
}

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let title_drag = mouse_area(
        row![
            text("HYPERLOCK")
                .size(12)
                .font(JETBRAINS_MONO)
                .color(ACCENT_FOCUS),
            text("Configuración").size(12).color(TEXT_MUTED),
            Space::with_width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .padding([4, 2]),
    )
    .on_press(Message::DragWindow(window_id));

    let header = row![
        title_drag,
        button(text("×").size(13).font(JETBRAINS_MONO))
            .padding([4, 9])
            .style(ghost_button_style(false))
            .on_press(Message::CloseConfigurator),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let sidebar = container(
        column![
            nav_button(
                "Reglas de Bloqueo",
                ConfiguratorSection::Rules,
                app.configurator_section,
            ),
            nav_button(
                "Ciclos y Tiempos",
                ConfiguratorSection::Timing,
                app.configurator_section,
            ),
            nav_button(
                "Comportamiento y Audio",
                ConfiguratorSection::BehaviorAudio,
                app.configurator_section,
            ),
            Space::with_height(Length::Fill),
            text("Ajustes locales guardados\nen config.toml e hyperlock.db")
                .size(10)
                .color(TEXT_MUTED),
        ]
        .spacing(8),
    )
    .width(Length::Fixed(185.0))
    .height(Length::Fill)
    .padding(12)
    .style(elevated_card_style(12.0));

    let content: Element<'a, Message> = match app.configurator_section {
        ConfiguratorSection::Rules => rules_section(app),
        ConfiguratorSection::Timing => timing_section(app),
        ConfiguratorSection::BehaviorAudio => behavior_audio_section(app),
    };

    let main_area = container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(14)
        .style(elevated_card_style(12.0));

    let mut root = column![
        header,
        row![sidebar, main_area].spacing(12).height(Length::Fill),
    ]
    .spacing(12);

    if let Some(banner) = &app.status_banner {
        root = root.push(text(banner.as_str()).size(11).color(TEXT_MUTED));
    }

    container(root)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(16)
        .style(glass_window_style(16.0))
        .into()
}

fn nav_button<'a>(
    label: &'static str,
    section: ConfiguratorSection,
    active: ConfiguratorSection,
) -> Element<'a, Message> {
    button(
        container(text(label).size(12))
            .width(Length::Fill)
            .align_x(Alignment::Start),
    )
    .width(Length::Fill)
    .padding([9, 10])
    .style(ghost_button_style(section == active))
    .on_press(Message::SelectConfiguratorSection(section))
    .into()
}

fn rules_section<'a>(app: &'a HyperlockApp) -> Element<'a, Message> {
    let intro = text(
        "Lista negra aplica en L1/L2 (y hosts). Lista blanca define herramientas permitidas en L3 Bóveda.",
    )
    .size(11)
    .color(TEXT_MUTED);

    let selectors = row![
        button(text("Dominio").size(11))
            .padding([6, 10])
            .style(ghost_button_style(app.new_rule_kind == RuleKind::Domain))
            .on_press(Message::NewRuleKindChanged(RuleKind::Domain)),
        button(text("App").size(11))
            .padding([6, 10])
            .style(ghost_button_style(app.new_rule_kind == RuleKind::App))
            .on_press(Message::NewRuleKindChanged(RuleKind::App)),
        Space::with_width(Length::Fill),
        button(text("Blacklist").size(11))
            .padding([6, 10])
            .style(ghost_button_style(app.new_rule_mode == RuleMode::Blacklist))
            .on_press(Message::NewRuleModeChanged(RuleMode::Blacklist)),
        button(text("Allowlist").size(11))
            .padding([6, 10])
            .style(ghost_button_style(app.new_rule_mode == RuleMode::Allowlist))
            .on_press(Message::NewRuleModeChanged(RuleMode::Allowlist)),
    ]
    .spacing(6);

    let add_bar = row![
        text_input(
            "Ej. youtube.com, x.com, discord, code",
            &app.new_rule_pattern
        )
        .on_input(Message::NewRulePatternChanged)
        .on_submit(Message::AddRule)
        .padding([8, 10])
        .size(12)
        .style(glass_input_style),
        button(text("Añadir").size(12).font(JETBRAINS_MONO))
            .padding([8, 14])
            .style(accent_button_style(ACCENT_FOCUS))
            .on_press(Message::AddRule),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut list = column![].spacing(6);
    if app.rules.is_empty() {
        list = list.push(
            text("No hay reglas registradas todavía.")
                .size(12)
                .color(TEXT_MUTED),
        );
    } else {
        for rule in &app.rules {
            let mode_color = match rule.mode {
                RuleMode::Blacklist => ACCENT_FRICTION,
                RuleMode::Allowlist => ACCENT_BREAK,
            };
            let kind_tag = match rule.kind {
                RuleKind::Domain => "DOM",
                RuleKind::App => "APP",
            };
            let mode_tag = match rule.mode {
                RuleMode::Blacklist => "BLK",
                RuleMode::Allowlist => "ALW",
            };
            let pat = rule.pattern.clone();

            list = list.push(
                container(
                    row![
                        text(format!("[{kind_tag}:{mode_tag}]"))
                            .size(11)
                            .font(JETBRAINS_MONO)
                            .color(mode_color),
                        text(rule.pattern.as_str()).size(12).color(TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        button(text("Eliminar").size(11))
                            .padding([4, 8])
                            .style(ghost_button_style(false))
                            .on_press(Message::DeleteRule(pat)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([7, 10])
                .style(glass_window_style(8.0)),
            );
        }
    }

    column![
        text("REGLAS DE BLOQUEO")
            .size(11)
            .font(JETBRAINS_MONO)
            .color(TEXT_MUTED),
        intro,
        selectors,
        add_bar,
        scrollable(list).height(Length::Fill),
    ]
    .spacing(10)
    .into()
}

fn timing_section<'a>(app: &'a HyperlockApp) -> Element<'a, Message> {
    column![
        text("CICLOS Y TIEMPOS")
            .size(11)
            .font(JETBRAINS_MONO)
            .color(TEXT_MUTED),
        text("Los cambios se aplican a la configuración de ciclos sin exponer controles del temporizador.")
            .size(11)
            .color(TEXT_MUTED),
        stepper_row(
            "Duración de Enfoque",
            app.config.focus_duration_mins,
            Message::ConfigFocusMinsStep(-5),
            Message::ConfigFocusMinsStep(5),
        ),
        stepper_row(
            "Descanso Corto",
            app.config.short_break_mins,
            Message::ConfigShortBreakStep(-5),
            Message::ConfigShortBreakStep(5),
        ),
        stepper_row(
            "Descanso Largo (cada 4 bloques)",
            app.config.long_break_mins,
            Message::ConfigLongBreakStep(-5),
            Message::ConfigLongBreakStep(5),
        ),
        row![
            column![
                text("Extensión silenciosa de Flow").size(13).color(TEXT_PRIMARY),
                text("Continúa en FlowExtension sin interrumpir si sigues en una herramienta permitida.")
                    .size(11)
                    .color(TEXT_MUTED),
            ]
            .spacing(2)
            .width(Length::Fill),
            button(
                text(if app.config.auto_flow_extension { "ACTIVADO" } else { "DESACTIVADO" })
                    .size(11)
                    .font(JETBRAINS_MONO),
            )
            .padding([6, 12])
            .style(ghost_button_style(app.config.auto_flow_extension))
            .on_press(Message::ConfigToggleAutoFlow),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        stepper_row(
            "Límite Circuit Breaker (Flow máx.)",
            app.config.max_flow_extension_mins,
            Message::ConfigMaxFlowStep(-15),
            Message::ConfigMaxFlowStep(15),
        ),
    ]
    .spacing(14)
    .into()
}

fn behavior_audio_section<'a>(app: &'a HyperlockApp) -> Element<'a, Message> {
    let anchor_row = row![
        anchor_chip("Auto (SO)", BubbleAnchor::Auto, app.config.bubble_anchor),
        anchor_chip(
            "Abajo-Der.",
            BubbleAnchor::BottomRight,
            app.config.bubble_anchor
        ),
        anchor_chip(
            "Arriba-Der.",
            BubbleAnchor::TopRight,
            app.config.bubble_anchor
        ),
    ]
    .spacing(6);

    column![
        text("COMPORTAMIENTO Y AUDIO")
            .size(11)
            .font(JETBRAINS_MONO)
            .color(TEXT_MUTED),
        column![
            text("Posición de anclaje del Focus Bubble")
                .size(13)
                .color(TEXT_PRIMARY),
            anchor_row,
        ]
        .spacing(6),
        row![
            column![
                text("Mostrar segundos por defecto (MM:SS)")
                    .size(13)
                    .color(TEXT_PRIMARY),
                text("Desactívalo para mostrar solo minutos (MM) y reducir ansiedad visual.")
                    .size(11)
                    .color(TEXT_MUTED),
            ]
            .spacing(2)
            .width(Length::Fill),
            button(
                text(if app.config.show_seconds {
                    "MM:SS"
                } else {
                    "Solo MM"
                })
                .size(11)
                .font(JETBRAINS_MONO),
            )
            .padding([6, 12])
            .style(ghost_button_style(app.config.show_seconds))
            .on_press(Message::ToggleShowSeconds),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        column![
            row![
                text("Volumen de Ruido Marrón").size(13).color(TEXT_PRIMARY),
                Space::with_width(Length::Fill),
                text(format!("{:.0}%", app.config.brown_noise_volume * 100.0))
                    .size(12)
                    .font(JETBRAINS_MONO)
                    .color(ACCENT_FOCUS),
            ],
            slider(
                0.0..=1.0,
                app.config.brown_noise_volume,
                Message::ConfigBrownNoiseVolumeChanged,
            )
            .step(0.05_f32),
        ]
        .spacing(6),
        column![
            text("Atajo global de Brain Dump")
                .size(13)
                .color(TEXT_PRIMARY),
            row![
                text_input("Control+Shift+Space", &app.config.brain_dump_hotkey)
                    .on_input(Message::ConfigHotkeyChanged)
                    .font(JETBRAINS_MONO)
                    .padding([8, 10])
                    .size(12)
                    .style(glass_input_style),
                button(text("Guardar").size(11).font(JETBRAINS_MONO))
                    .padding([8, 12])
                    .style(ghost_button_style(false))
                    .on_press(Message::SaveHotkeyConfig),
            ]
            .spacing(8),
        ]
        .spacing(6),
    ]
    .spacing(14)
    .into()
}

fn anchor_chip<'a>(
    label: &'static str,
    anchor: BubbleAnchor,
    active: BubbleAnchor,
) -> Element<'a, Message> {
    button(text(label).size(11))
        .padding([6, 10])
        .style(ghost_button_style(anchor == active))
        .on_press(Message::ConfigBubbleAnchorChanged(anchor))
        .into()
}

fn stepper_row<'a>(
    label: &'static str,
    value: u64,
    on_dec: Message,
    on_inc: Message,
) -> Element<'a, Message> {
    row![
        text(label).size(13).color(TEXT_PRIMARY),
        Space::with_width(Length::Fill),
        button(text("-").size(13).font(JETBRAINS_MONO))
            .padding([5, 11])
            .style(ghost_button_style(false))
            .on_press(on_dec),
        text(format!("{value}m"))
            .size(13)
            .font(JETBRAINS_MONO)
            .color(ACCENT_FOCUS),
        button(text("+").size(13).font(JETBRAINS_MONO))
            .padding([5, 11])
            .style(ghost_button_style(false))
            .on_press(on_inc),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}
