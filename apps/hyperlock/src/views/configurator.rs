use iced::widget::{
    button, column, container, mouse_area, row, scrollable, slider, text, text_input, Space,
};
use iced::{window, Alignment, Element, Length};

use hyperlock_config::{BubbleAnchor, ThemePreference};
use hyperlock_core::{LockLevel, RuleKind, RuleMode};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    accent_cta_style, capsule_style, circular_button_style, ghost_button_style, glass_shell_style,
    hairline_divider_style, header_icon_button_style, inset_card_style,
    minimal_switch_button_style, minimal_switch_knob_style, segmented_pill_style,
    thin_scrollable_style, tonal_button_style, tonal_input_style, tonal_slider_style, ThemePalette,
    FONT_MONO_SEMIBOLD, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::views::icons::{self, IconKind};

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let palette = app.palette;

    let header = container(
        row![
            mouse_area(
                row![
                    icons::view_sized(IconKind::Settings, palette.text_muted, 15.0),
                    text("Configuración")
                        .size(14)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_primary),
                ]
                .spacing(8)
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
    .padding([12, 16]);

    let top_divider = hairline(palette);

    let body = scrollable(
        column![
            timing_grid_section(app, palette),
            behavior_card_section(app, palette),
            appearance_audio_section(app, palette),
            rules_section(app, palette),
        ]
        .spacing(16)
        .padding([14, 16]),
    )
    .height(Length::Fill)
    .direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::new().width(4).scroller_width(4),
    ))
    .style(thin_scrollable_style(palette));

    let bottom_divider = hairline(palette);

    let footer = container(
        row![
            button(text("Restablecer valores").size(11).font(FONT_UI_MEDIUM))
                .padding([5, 8])
                .style(ghost_button_style(palette))
                .on_press(Message::ResetDefaults),
            Space::with_width(Length::Fill),
            text("Guardado automático")
                .size(11)
                .font(FONT_UI)
                .color(palette.text_muted),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([10, 16]);

    let banner_strip: Element<'a, Message> = if let Some(msg) = &app.status_banner {
        container(
            text(msg.as_str())
                .size(11)
                .font(FONT_UI_MEDIUM)
                .color(palette.focus_accent),
        )
        .width(Length::Fill)
        .padding([6, 16])
        .into()
    } else {
        Space::with_height(Length::Fixed(0.0)).into()
    };

    container(column![
        header,
        top_divider,
        banner_strip,
        body,
        bottom_divider,
        footer,
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(glass_shell_style(palette, 14.0))
    .into()
}

fn timing_grid_section<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    let row_one = row![
        timing_cell(
            "Enfoque",
            app.config.focus_duration_mins,
            Message::ConfigFocusMinsStep(-5),
            Message::ConfigFocusMinsStep(5),
            palette,
        ),
        timing_cell(
            "Descanso corto",
            app.config.short_break_mins,
            Message::ConfigShortBreakStep(-5),
            Message::ConfigShortBreakStep(5),
            palette,
        ),
    ]
    .spacing(10);

    let row_two = row![
        timing_cell(
            "Descanso largo",
            app.config.long_break_mins,
            Message::ConfigLongBreakStep(-5),
            Message::ConfigLongBreakStep(5),
            palette,
        ),
        timing_cell(
            "Flow máx.",
            app.config.max_flow_extension_mins,
            Message::ConfigMaxFlowStep(-15),
            Message::ConfigMaxFlowStep(15),
            palette,
        ),
    ]
    .spacing(10);

    column![
        section_heading("Ciclos y tiempos", palette),
        column![row_one, row_two].spacing(10),
    ]
    .spacing(8)
    .into()
}

fn timing_cell<'a>(
    label: &'static str,
    value: u64,
    on_dec: Message,
    on_inc: Message,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let minus_btn = button(
        container(text("−").size(13).font(FONT_MONO_SEMIBOLD))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .width(Length::Fixed(24.0))
    .height(Length::Fixed(24.0))
    .padding(0)
    .style(circular_button_style(palette, 12.0, false))
    .on_press(on_dec);

    let plus_btn = button(
        container(text("+").size(13).font(FONT_MONO_SEMIBOLD))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .width(Length::Fixed(24.0))
    .height(Length::Fixed(24.0))
    .padding(0)
    .style(circular_button_style(palette, 12.0, false))
    .on_press(on_inc);

    container(
        column![
            container(
                text(label)
                    .size(11)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_muted),
            )
            .width(Length::Fill)
            .align_x(Alignment::Center),
            row![
                minus_btn,
                Space::with_width(Length::Fill),
                text(format!("{value}m"))
                    .size(20)
                    .font(FONT_MONO_SEMIBOLD)
                    .color(palette.text_primary),
                Space::with_width(Length::Fill),
                plus_btn,
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding([10, 12])
    .style(inset_card_style(palette, 12.0))
    .into()
}

fn behavior_card_section<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    let card = container(column![
        switch_row(
            "Flow automático",
            "Extiende sin interrumpir si hay actividad válida.",
            app.config.auto_flow_extension,
            Message::ConfigToggleAutoFlow,
            palette,
        ),
        hairline(palette),
        switch_row(
            "Mostrar segundos",
            "Formato MM:SS en el Focus Bubble.",
            app.config.show_seconds,
            Message::ToggleShowSeconds,
            palette,
        ),
    ])
    .style(inset_card_style(palette, 12.0));

    column![section_heading("Comportamiento", palette), card]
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

    let mut hotkey_block = column![row![
        column![
            text("Atajo Brain Dump")
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary),
            text(app.config.brain_dump_hotkey.as_str())
                .size(11)
                .font(FONT_MONO_SEMIBOLD)
                .color(palette.text_muted),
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
        .padding([6, 8])
        .style(ghost_button_style(palette))
        .on_press(Message::ToggleManualHotkeyEdit),
    ]
    .spacing(6)
    .align_y(Alignment::Center),]
    .spacing(8);

    if app.manual_hotkey_edit {
        hotkey_block = hotkey_block.push(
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

    let card = container(column![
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
        .padding([10, 12]),
        hairline(palette),
        container(
            row![
                text("Anclaje")
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                Space::with_width(Length::Fill),
                anchor_capsule,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([10, 12]),
        hairline(palette),
        container(
            row![
                text("Modo inicial")
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                Space::with_width(Length::Fill),
                lock_capsule,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([10, 12]),
        hairline(palette),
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
                    text("Ruido marrón")
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary),
                    Space::with_width(Length::Fill),
                    text(format!("{:.0}%", app.config.brown_noise_volume * 100.0))
                        .size(11)
                        .font(FONT_MONO_SEMIBOLD)
                        .color(palette.text_muted),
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
        .padding([10, 12]),
        hairline(palette),
        container(hotkey_block).padding([10, 12]),
    ])
    .style(inset_card_style(palette, 12.0));

    column![section_heading("Apariencia y audio", palette), card]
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

    let mut card_rows = column![container(
        column![
            row![kind_capsule, Space::with_width(Length::Fill), mode_capsule]
                .align_y(Alignment::Center),
            add_bar,
        ]
        .spacing(8),
    )
    .padding([10, 12]),];

    if app.rules.is_empty() {
        card_rows = card_rows.push(hairline(palette)).push(
            container(
                text("Sin reglas personalizadas registradas.")
                    .size(11)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            )
            .padding([10, 12]),
        );
    } else {
        for rule in &app.rules {
            let mode_color = match rule.mode {
                RuleMode::Blacklist => palette.friction_accent,
                RuleMode::Allowlist => palette.focus_accent,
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

            card_rows = card_rows.push(hairline(palette)).push(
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
                            .style(ghost_button_style(palette))
                            .on_press(Message::DeleteRule(pat)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([9, 12]),
            );
        }
    }

    column![
        section_heading("Reglas de bloqueo", palette),
        container(card_rows).style(inset_card_style(palette, 12.0)),
    ]
    .spacing(8)
    .into()
}

fn section_heading<'a>(title: &'static str, palette: ThemePalette) -> Element<'a, Message> {
    text(title)
        .size(11)
        .font(FONT_UI_SEMIBOLD)
        .color(palette.text_muted)
        .into()
}

fn hairline<'a>(palette: ThemePalette) -> Element<'a, Message> {
    container(Space::new(Length::Fill, Length::Fixed(1.0)))
        .style(hairline_divider_style(palette))
        .into()
}

fn switch_row<'a>(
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
            minimal_switch(enabled, on_press, palette),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([10, 12])
    .into()
}

fn minimal_switch<'a>(
    enabled: bool,
    on_press: Message,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let knob = container(Space::new(Length::Fixed(16.0), Length::Fixed(16.0)))
        .style(minimal_switch_knob_style());

    let track_inner = if enabled {
        row![Space::with_width(Length::Fill), knob].align_y(Alignment::Center)
    } else {
        row![knob, Space::with_width(Length::Fill)].align_y(Alignment::Center)
    };

    button(track_inner)
        .width(Length::Fixed(36.0))
        .height(Length::Fixed(20.0))
        .padding(2)
        .style(minimal_switch_button_style(palette, enabled))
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
        .padding([4, 8])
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
        .padding([4, 9])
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
        .padding([4, 8])
        .style(segmented_pill_style(palette, level == active))
        .on_press(Message::SelectLockLevel(level))
        .into()
}
