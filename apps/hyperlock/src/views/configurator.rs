use iced::widget::{
    button, column, container, mouse_area, row, scrollable, slider, text, text_input, Space,
};
use iced::{window, Alignment, Element, Length};

use hyperlock_config::{BubbleAnchor, ThemePreference};
use hyperlock_core::{LockLevel, RuleKind, RuleMode};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    accent_cta_style, capsule_style, glass_shell_style, header_icon_button_style,
    segmented_pill_style, switch_button_style, switch_knob_style, tonal_button_style,
    tonal_input_style, tonal_panel_style, tonal_slider_style, ThemePalette, FONT_MONO_SEMIBOLD,
    FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::views::icons::{self, IconKind};

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let palette = app.palette;

    let header = container(
        row![
            mouse_area(
                row![
                    icons::view_sized(IconKind::Settings, palette.accent, 15.0),
                    column![
                        text("Configuración de Hyperlock")
                            .size(14)
                            .font(FONT_UI_SEMIBOLD)
                            .color(palette.text_primary),
                        text("Los cambios se guardan automáticamente")
                            .size(11)
                            .font(FONT_UI)
                            .color(palette.text_muted),
                    ]
                    .spacing(1),
                ]
                .spacing(9)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .on_press(Message::DragWindow(window_id)),
            button(icons::view_sized(IconKind::Close, palette.text_muted, 14.0))
                .width(Length::Fixed(26.0))
                .height(Length::Fixed(26.0))
                .padding(6)
                .style(header_icon_button_style(palette, false))
                .on_press(Message::CloseConfigurator),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([12, 14])
    .style(tonal_panel_style(palette, 0.0));

    let body = scrollable(
        column![
            timing_section(app, palette),
            appearance_audio_section(app, palette),
            rules_section(app, palette),
        ]
        .spacing(16)
        .padding([12, 14]),
    )
    .height(Length::Fill);

    let footer = container(
        row![
            button(
                text("Restablecer valores por defecto")
                    .size(11)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_muted),
            )
            .padding([7, 10])
            .style(tonal_button_style(palette, false))
            .on_press(Message::ResetDefaults),
            Space::with_width(Length::Fill),
            button(text("Listo").size(12).font(FONT_UI_SEMIBOLD))
                .padding([7, 16])
                .style(accent_cta_style(palette, true, None))
                .on_press(Message::CloseConfigurator),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([10, 14])
    .style(tonal_panel_style(palette, 0.0));

    let banner_strip: Element<'a, Message> = if let Some(msg) = &app.status_banner {
        container(
            text(msg.as_str())
                .size(11)
                .font(FONT_UI_MEDIUM)
                .color(palette.accent),
        )
        .width(Length::Fill)
        .padding([6, 14])
        .style(tonal_panel_style(palette, 0.0))
        .into()
    } else {
        Space::with_height(Length::Fixed(0.0)).into()
    };

    container(column![header, banner_strip, body, footer])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(glass_shell_style(palette, 14.0))
        .into()
}

fn timing_section<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    column![
        section_heading("Ciclos y tiempos", palette),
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
        stepper_row(
            "Límite Circuit Breaker (Flow máx.)",
            app.config.max_flow_extension_mins,
            Message::ConfigMaxFlowStep(-15),
            Message::ConfigMaxFlowStep(15),
            palette,
        ),
        toggle_row(
            "Flow automático",
            "Extiende el bloque sin interrumpir si hay actividad válida.",
            app.config.auto_flow_extension,
            Message::ConfigToggleAutoFlow,
            palette,
        ),
        toggle_row(
            "Mostrar segundos (MM:SS)",
            "Desactívalo para ver solo minutos en el Focus Bubble.",
            app.config.show_seconds,
            Message::ToggleShowSeconds,
            palette,
        ),
    ]
    .spacing(8)
    .into()
}

fn appearance_audio_section<'a>(
    app: &'a HyperlockApp,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let theme_capsule = container(
        row![
            theme_chip(
                "Sistema",
                ThemePreference::System,
                app.config.theme,
                palette,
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
                "Auto",
                BubbleAnchor::Auto,
                app.config.bubble_anchor,
                palette
            ),
            anchor_chip(
                "Abajo",
                BubbleAnchor::BottomRight,
                app.config.bubble_anchor,
                palette,
            ),
            anchor_chip(
                "Arriba",
                BubbleAnchor::TopRight,
                app.config.bubble_anchor,
                palette,
            ),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let lock_capsule = container(
        row![
            default_lock_chip("Suave", LockLevel::Level1, app.timer.lock_level(), palette),
            default_lock_chip("Firme", LockLevel::Level2, app.timer.lock_level(), palette),
            default_lock_chip("Bóveda", LockLevel::Level3, app.timer.lock_level(), palette),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let capture_btn_label = if app.capturing_hotkey {
        "Presiona teclas... (Esc)"
    } else {
        "Capturar atajo"
    };

    let mut hotkey_col = column![row![
        column![
            text("Atajo de Brain Dump")
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary),
            text(app.config.brain_dump_hotkey.as_str())
                .size(11)
                .font(FONT_MONO_SEMIBOLD)
                .color(palette.accent),
        ]
        .spacing(2)
        .width(Length::Fill),
        button(text(capture_btn_label).size(11).font(FONT_UI_SEMIBOLD))
            .padding([6, 10])
            .style(accent_cta_style(palette, app.capturing_hotkey, None))
            .on_press(Message::ToggleHotkeyCapture),
        button(
            text(if app.manual_hotkey_edit {
                "Ocultar"
            } else {
                "Editar"
            })
            .size(11)
            .font(FONT_UI_MEDIUM),
        )
        .padding([6, 9])
        .style(tonal_button_style(palette, app.manual_hotkey_edit))
        .on_press(Message::ToggleManualHotkeyEdit),
    ]
    .spacing(6)
    .align_y(Alignment::Center),]
    .spacing(8);

    if app.manual_hotkey_edit {
        hotkey_col = hotkey_col.push(
            row![
                text_input("Control+Shift+Space", &app.config.brain_dump_hotkey)
                    .on_input(Message::ConfigHotkeyChanged)
                    .on_submit(Message::SaveHotkeyConfig)
                    .font(FONT_MONO_SEMIBOLD)
                    .padding([7, 10])
                    .size(11)
                    .style(tonal_input_style(palette)),
                button(text("Aplicar").size(11).font(FONT_UI_SEMIBOLD))
                    .padding([7, 12])
                    .style(tonal_button_style(palette, false))
                    .on_press(Message::SaveHotkeyConfig),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    column![
        section_heading("Apariencia y audio", palette),
        container(
            row![
                text("Tema")
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                Space::with_width(Length::Fill),
                theme_capsule,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .style(tonal_panel_style(palette, 8.0)),
        container(
            row![
                text("Anclaje del Focus Bubble")
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                Space::with_width(Length::Fill),
                anchor_capsule,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .style(tonal_panel_style(palette, 8.0)),
        container(
            row![
                text("Modo de bloqueo inicial")
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                Space::with_width(Length::Fill),
                lock_capsule,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .style(tonal_panel_style(palette, 8.0)),
        container(
            column![
                row![
                    icons::view_sized(
                        IconKind::Audio {
                            active: app.config.brown_noise_volume > 0.01,
                        },
                        palette.text_muted,
                        14.0,
                    ),
                    text("Volumen de Ruido Marrón")
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary),
                    Space::with_width(Length::Fill),
                    text(format!("{:.0}%", app.config.brown_noise_volume * 100.0))
                        .size(12)
                        .font(FONT_MONO_SEMIBOLD)
                        .color(palette.accent),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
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
        container(hotkey_col)
            .padding([10, 12])
            .style(tonal_panel_style(palette, 8.0)),
    ]
    .spacing(8)
    .into()
}

fn rules_section<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    let kind_capsule = container(
        row![
            button(text("Dominio").size(11).font(FONT_UI_MEDIUM))
                .padding([5, 9])
                .style(segmented_pill_style(
                    palette,
                    app.new_rule_kind == RuleKind::Domain,
                ))
                .on_press(Message::NewRuleKindChanged(RuleKind::Domain)),
            button(text("App").size(11).font(FONT_UI_MEDIUM))
                .padding([5, 9])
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
                .padding([5, 9])
                .style(segmented_pill_style(
                    palette,
                    app.new_rule_mode == RuleMode::Blacklist,
                ))
                .on_press(Message::NewRuleModeChanged(RuleMode::Blacklist)),
            button(text("Allowlist").size(11).font(FONT_UI_MEDIUM))
                .padding([5, 9])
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

    let add_bar = row![
        text_input("Ej. youtube.com, x.com, discord", &app.new_rule_pattern)
            .on_input(Message::NewRulePatternChanged)
            .on_submit(Message::AddRule)
            .font(FONT_UI)
            .padding([7, 10])
            .size(12)
            .style(tonal_input_style(palette)),
        button(text("Añadir").size(11).font(FONT_UI_SEMIBOLD))
            .padding([7, 12])
            .style(accent_cta_style(palette, true, None))
            .on_press(Message::AddRule),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut rules_col = column![
        section_heading("Reglas de bloqueo", palette),
        text("Dominios interceptados vía hosts y apps vigiladas en primer plano.")
            .size(11)
            .font(FONT_UI)
            .color(palette.text_muted),
        row![kind_capsule, Space::with_width(Length::Fill), mode_capsule]
            .align_y(Alignment::Center),
        add_bar,
    ]
    .spacing(8);

    if app.rules.is_empty() {
        rules_col = rules_col.push(
            container(
                text("Sin reglas personalizadas registradas.")
                    .size(11)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            )
            .padding([10, 12])
            .width(Length::Fill)
            .style(tonal_panel_style(palette, 8.0)),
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

            rules_col = rules_col.push(
                container(
                    row![
                        text(format!("{kind_tag} · {mode_tag}"))
                            .size(10)
                            .font(FONT_MONO_SEMIBOLD)
                            .color(mode_color),
                        text(rule.pattern.as_str())
                            .size(12)
                            .font(FONT_UI)
                            .color(palette.text_primary),
                        Space::with_width(Length::Fill),
                        button(text("Quitar").size(11).font(FONT_UI_MEDIUM))
                            .padding([4, 8])
                            .style(tonal_button_style(palette, false))
                            .on_press(Message::DeleteRule(pat)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([7, 10])
                .style(tonal_panel_style(palette, 8.0)),
            );
        }
    }

    rules_col.into()
}

fn section_heading<'a>(title: &'static str, palette: ThemePalette) -> Element<'a, Message> {
    text(title)
        .size(13)
        .font(FONT_UI_SEMIBOLD)
        .color(palette.text_primary)
        .into()
}

fn toggle_row<'a>(
    title: &'static str,
    description: &'static str,
    enabled: bool,
    on_press: Message,
    palette: ThemePalette,
) -> Element<'a, Message> {
    container(
        row![
            column![
                text(title)
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                text(description)
                    .size(11)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            visual_switch(enabled, on_press, palette),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([9, 12])
    .style(tonal_panel_style(palette, 8.0))
    .into()
}

fn visual_switch<'a>(
    enabled: bool,
    on_press: Message,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let knob = container(Space::new(Length::Fixed(16.0), Length::Fixed(16.0)))
        .style(switch_knob_style(palette, enabled));

    let state_label = text(if enabled { "ON" } else { "OFF" })
        .size(10)
        .font(FONT_UI_SEMIBOLD)
        .color(if enabled {
            palette.accent_fg
        } else {
            palette.text_primary
        });

    let track_inner = if enabled {
        row![
            Space::with_width(Length::Fixed(4.0)),
            state_label,
            Space::with_width(Length::Fill),
            knob,
        ]
        .align_y(Alignment::Center)
    } else {
        row![
            knob,
            Space::with_width(Length::Fill),
            state_label,
            Space::with_width(Length::Fixed(4.0)),
        ]
        .align_y(Alignment::Center)
    };

    button(track_inner)
        .width(Length::Fixed(56.0))
        .height(Length::Fixed(24.0))
        .padding([4, 4])
        .style(switch_button_style(palette, enabled))
        .on_press(on_press)
        .into()
}

fn theme_chip<'a>(
    label: &'static str,
    pref: ThemePreference,
    active: ThemePreference,
    palette: ThemePalette,
) -> Element<'a, Message> {
    button(text(label).size(11).font(FONT_UI_MEDIUM))
        .padding([5, 9])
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
        .padding([5, 10])
        .style(segmented_pill_style(palette, anchor == active))
        .on_press(Message::ConfigBubbleAnchorChanged(anchor))
        .into()
}

fn default_lock_chip<'a>(
    label: &'static str,
    level: LockLevel,
    active: LockLevel,
    palette: ThemePalette,
) -> Element<'a, Message> {
    button(text(label).size(11).font(FONT_UI_MEDIUM))
        .padding([5, 9])
        .style(segmented_pill_style(palette, level == active))
        .on_press(Message::SelectLockLevel(level))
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
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary),
            Space::with_width(Length::Fill),
            button(text("-").size(12).font(FONT_MONO_SEMIBOLD))
                .padding([3, 9])
                .style(tonal_button_style(palette, false))
                .on_press(on_dec),
            container(
                text(format!("{value}m"))
                    .size(12)
                    .font(FONT_MONO_SEMIBOLD)
                    .color(palette.accent),
            )
            .width(Length::Fixed(38.0))
            .align_x(Alignment::Center),
            button(text("+").size(12).font(FONT_MONO_SEMIBOLD))
                .padding([3, 9])
                .style(tonal_button_style(palette, false))
                .on_press(on_inc),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([8, 12])
    .style(tonal_panel_style(palette, 8.0))
    .into()
}
