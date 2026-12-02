use iced::widget::{
    button, column, container, mouse_area, row, scrollable, slider, text, text_input, Space,
};
use iced::{window, Alignment, Element, Length};

use hyperlock_config::{BubbleAnchor, ThemePreference};
use hyperlock_core::{RuleKind, RuleMode};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    accent_cta_style, capsule_style, glass_shell_style, header_icon_button_style,
    segmented_pill_style, tonal_button_style, tonal_input_style, tonal_panel_style,
    tonal_slider_style, ThemePalette, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::views::icons::{self, IconKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConfiguratorSection {
    #[default]
    Rules,
    Timing,
    BehaviorAudio,
}

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let palette = app.palette;

    let title_drag = mouse_area(
        row![
            text("Hyperlock")
                .size(13)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_primary),
            text("Configuración")
                .size(12)
                .font(FONT_UI)
                .color(palette.text_muted),
            Space::with_width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .padding([4, 2]),
    )
    .on_press(Message::DragWindow(window_id));

    let header = row![
        title_drag,
        button(icons::view(IconKind::MinimizeLine, palette.text_muted))
            .padding([6, 6])
            .style(header_icon_button_style(palette, false))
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
                palette,
            ),
            nav_button(
                "Ciclos y Tiempos",
                ConfiguratorSection::Timing,
                app.configurator_section,
                palette,
            ),
            nav_button(
                "Comportamiento y Audio",
                ConfiguratorSection::BehaviorAudio,
                app.configurator_section,
                palette,
            ),
            Space::with_height(Length::Fill),
            text("config.toml · hyperlock.db")
                .size(11)
                .font(FONT_UI)
                .color(palette.text_muted),
        ]
        .spacing(6),
    )
    .width(Length::Fixed(186.0))
    .height(Length::Fill)
    .padding(12)
    .style(tonal_panel_style(palette, 12.0));

    let content: Element<'a, Message> = match app.configurator_section {
        ConfiguratorSection::Rules => rules_section(app, palette),
        ConfiguratorSection::Timing => timing_section(app, palette),
        ConfiguratorSection::BehaviorAudio => behavior_audio_section(app, palette),
    };

    let main_area = container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(16)
        .style(tonal_panel_style(palette, 12.0));

    let mut root = column![
        header,
        row![sidebar, main_area].spacing(12).height(Length::Fill),
    ]
    .spacing(12);

    if let Some(banner) = &app.status_banner {
        root = root.push(
            text(banner.as_str())
                .size(11)
                .font(FONT_UI)
                .color(palette.text_muted),
        );
    }

    container(root)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(16)
        .style(glass_shell_style(palette, 16.0))
        .into()
}

fn nav_button<'a>(
    label: &'static str,
    section: ConfiguratorSection,
    active: ConfiguratorSection,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = section == active;
    button(
        container(text(label).size(12).font(if selected {
            FONT_UI_SEMIBOLD
        } else {
            FONT_UI_MEDIUM
        }))
        .width(Length::Fill)
        .align_x(Alignment::Start),
    )
    .width(Length::Fill)
    .padding([9, 10])
    .style(segmented_pill_style(palette, selected))
    .on_press(Message::SelectConfiguratorSection(section))
    .into()
}

fn rules_section<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    let intro = text(
        "Lista negra aplica en L1/L2 (y hosts). Lista blanca define herramientas permitidas en L3 Bóveda.",
    )
    .size(12)
    .font(FONT_UI)
    .color(palette.text_muted);

    let kind_capsule = container(
        row![
            button(text("Dominio").size(11).font(FONT_UI_MEDIUM))
                .padding([5, 10])
                .style(segmented_pill_style(
                    palette,
                    app.new_rule_kind == RuleKind::Domain,
                ))
                .on_press(Message::NewRuleKindChanged(RuleKind::Domain)),
            button(text("App").size(11).font(FONT_UI_MEDIUM))
                .padding([5, 10])
                .style(segmented_pill_style(
                    palette,
                    app.new_rule_kind == RuleKind::App,
                ))
                .on_press(Message::NewRuleKindChanged(RuleKind::App)),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let mode_capsule = container(
        row![
            button(text("Blacklist").size(11).font(FONT_UI_MEDIUM))
                .padding([5, 10])
                .style(segmented_pill_style(
                    palette,
                    app.new_rule_mode == RuleMode::Blacklist,
                ))
                .on_press(Message::NewRuleModeChanged(RuleMode::Blacklist)),
            button(text("Allowlist").size(11).font(FONT_UI_MEDIUM))
                .padding([5, 10])
                .style(segmented_pill_style(
                    palette,
                    app.new_rule_mode == RuleMode::Allowlist,
                ))
                .on_press(Message::NewRuleModeChanged(RuleMode::Allowlist)),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let selectors = row![kind_capsule, Space::with_width(Length::Fill), mode_capsule]
        .align_y(Alignment::Center);

    let add_bar = row![
        text_input(
            "Ej. youtube.com, x.com, discord, code",
            &app.new_rule_pattern
        )
        .on_input(Message::NewRulePatternChanged)
        .on_submit(Message::AddRule)
        .font(FONT_UI)
        .padding([8, 10])
        .size(12)
        .style(tonal_input_style(palette)),
        button(text("Añadir").size(12).font(FONT_UI_SEMIBOLD))
            .padding([8, 14])
            .style(accent_cta_style(palette, true, None))
            .on_press(Message::AddRule),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut list = column![].spacing(6);
    if app.rules.is_empty() {
        list = list.push(
            text("No hay reglas registradas todavía.")
                .size(12)
                .font(FONT_UI)
                .color(palette.text_muted),
        );
    } else {
        for rule in &app.rules {
            let mode_color = match rule.mode {
                RuleMode::Blacklist => palette.friction_accent,
                RuleMode::Allowlist => palette.break_accent,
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
                        text(format!("{kind_tag} · {mode_tag}"))
                            .size(11)
                            .font(FONT_UI_MEDIUM)
                            .color(mode_color),
                        text(rule.pattern.as_str())
                            .size(12)
                            .font(FONT_UI)
                            .color(palette.text_primary),
                        Space::with_width(Length::Fill),
                        button(text("Quitar").size(11).font(FONT_UI_MEDIUM))
                            .padding([4, 9])
                            .style(tonal_button_style(palette, false))
                            .on_press(Message::DeleteRule(pat)),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([8, 10])
                .style(tonal_panel_style(palette, 8.0)),
            );
        }
    }

    column![
        text("Reglas de bloqueo")
            .size(15)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_primary),
        intro,
        selectors,
        add_bar,
        scrollable(list).height(Length::Fill),
    ]
    .spacing(10)
    .into()
}

fn timing_section<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    column![
        text("Ciclos y tiempos")
            .size(15)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_primary),
        text("Define la cadencia de bloques sin controles operativos del temporizador activo.")
            .size(12)
            .font(FONT_UI)
            .color(palette.text_muted),
        stepper_row(
            "Duración de Enfoque",
            app.config.focus_duration_mins,
            Message::ConfigFocusMinsStep(-5),
            Message::ConfigFocusMinsStep(5),
            palette,
        ),
        stepper_row(
            "Descanso Corto",
            app.config.short_break_mins,
            Message::ConfigShortBreakStep(-5),
            Message::ConfigShortBreakStep(5),
            palette,
        ),
        stepper_row(
            "Descanso Largo (cada 4 bloques)",
            app.config.long_break_mins,
            Message::ConfigLongBreakStep(-5),
            Message::ConfigLongBreakStep(5),
            palette,
        ),
        container(
            row![
                column![
                    text("Extensión silenciosa de Flow")
                        .size(13)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary),
                    text("Continúa en FlowExtension sin interrumpir si sigues en una herramienta permitida.")
                        .size(11)
                        .font(FONT_UI)
                        .color(palette.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                button(
                    text(if app.config.auto_flow_extension { "Activado" } else { "Desactivado" })
                        .size(11)
                        .font(FONT_UI_MEDIUM),
                )
                .padding([6, 12])
                .style(tonal_button_style(palette, app.config.auto_flow_extension))
                .on_press(Message::ConfigToggleAutoFlow),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([10, 12])
        .style(tonal_panel_style(palette, 8.0)),
        stepper_row(
            "Límite Circuit Breaker (Flow máx.)",
            app.config.max_flow_extension_mins,
            Message::ConfigMaxFlowStep(-15),
            Message::ConfigMaxFlowStep(15),
            palette,
        ),
    ]
    .spacing(12)
    .into()
}

fn behavior_audio_section<'a>(
    app: &'a HyperlockApp,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let theme_capsule = container(
        row![
            theme_chip(
                "Sistema",
                ThemePreference::System,
                app.config.theme,
                palette
            ),
            theme_chip("Claro", ThemePreference::Light, app.config.theme, palette),
            theme_chip("Oscuro", ThemePreference::Dark, app.config.theme, palette),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let anchor_capsule = container(
        row![
            anchor_chip(
                "Auto (SO)",
                BubbleAnchor::Auto,
                app.config.bubble_anchor,
                palette
            ),
            anchor_chip(
                "Abajo-Der.",
                BubbleAnchor::BottomRight,
                app.config.bubble_anchor,
                palette,
            ),
            anchor_chip(
                "Arriba-Der.",
                BubbleAnchor::TopRight,
                app.config.bubble_anchor,
                palette,
            ),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(capsule_style(palette, 8.0));

    column![
        text("Comportamiento y audio")
            .size(15)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_primary),
        row![
            column![
                text("Apariencia (Light / Dark Glass)")
                    .size(13)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                theme_capsule,
            ]
            .spacing(6)
            .width(Length::Fill),
            column![
                text("Anclaje del Focus Bubble")
                    .size(13)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                anchor_capsule,
            ]
            .spacing(6)
            .width(Length::Fill),
        ]
        .spacing(12),
        container(
            row![
                column![
                    text("Mostrar segundos por defecto (MM:SS)")
                        .size(13)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary),
                    text("Desactívalo para mostrar solo minutos y reducir ansiedad visual.")
                        .size(11)
                        .font(FONT_UI)
                        .color(palette.text_muted),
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
                    .font(FONT_UI_MEDIUM),
                )
                .padding([6, 12])
                .style(tonal_button_style(palette, app.config.show_seconds))
                .on_press(Message::ToggleShowSeconds),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([10, 12])
        .style(tonal_panel_style(palette, 8.0)),
        container(
            column![
                row![
                    text("Volumen de Ruido Marrón")
                        .size(13)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary),
                    Space::with_width(Length::Fill),
                    text(format!("{:.0}%", app.config.brown_noise_volume * 100.0))
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.accent),
                ],
                slider(
                    0.0..=1.0,
                    app.config.brown_noise_volume,
                    Message::ConfigBrownNoiseVolumeChanged,
                )
                .step(0.05_f32)
                .style(tonal_slider_style(palette)),
            ]
            .spacing(8),
        )
        .padding([10, 12])
        .style(tonal_panel_style(palette, 8.0)),
        column![
            text("Atajo global de Brain Dump")
                .size(13)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary),
            row![
                text_input("Control+Shift+Space", &app.config.brain_dump_hotkey)
                    .on_input(Message::ConfigHotkeyChanged)
                    .font(FONT_UI)
                    .padding([8, 10])
                    .size(12)
                    .style(tonal_input_style(palette)),
                button(text("Guardar").size(12).font(FONT_UI_MEDIUM))
                    .padding([8, 14])
                    .style(tonal_button_style(palette, false))
                    .on_press(Message::SaveHotkeyConfig),
            ]
            .spacing(8),
        ]
        .spacing(6),
    ]
    .spacing(12)
    .into()
}

fn theme_chip<'a>(
    label: &'static str,
    pref: ThemePreference,
    active: ThemePreference,
    palette: ThemePalette,
) -> Element<'a, Message> {
    button(text(label).size(11).font(FONT_UI_MEDIUM))
        .padding([6, 10])
        .style(segmented_pill_style(palette, pref == active))
        .on_press(Message::ConfigThemeChanged(pref))
        .into()
}

fn anchor_chip<'a>(
    label: &'static str,
    anchor: BubbleAnchor,
    active: BubbleAnchor,
    palette: ThemePalette,
) -> Element<'a, Message> {
    button(text(label).size(11).font(FONT_UI_MEDIUM))
        .padding([6, 9])
        .style(segmented_pill_style(palette, anchor == active))
        .on_press(Message::ConfigBubbleAnchorChanged(anchor))
        .into()
}

fn stepper_row<'a>(
    label: &'static str,
    value: u64,
    on_dec: Message,
    on_inc: Message,
    palette: ThemePalette,
) -> Element<'a, Message> {
    container(
        row![
            text(label)
                .size(13)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary),
            Space::with_width(Length::Fill),
            button(text("-").size(13).font(FONT_UI_MEDIUM))
                .padding([4, 10])
                .style(tonal_button_style(palette, false))
                .on_press(on_dec),
            text(format!("{value}m"))
                .size(13)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.accent),
            button(text("+").size(13).font(FONT_UI_MEDIUM))
                .padding([4, 10])
                .style(tonal_button_style(palette, false))
                .on_press(on_inc),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([8, 12])
    .style(tonal_panel_style(palette, 8.0))
    .into()
}
