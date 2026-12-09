use iced::alignment::{Horizontal, Vertical};
use iced::widget::{
    button, canvas, column, container, image, mouse_area, row, scrollable, stack, svg, text,
    text_input, tooltip, Space,
};
use iced::{
    event, mouse, window, Alignment, Background, Border, Color, Element, Length, Point, Rectangle,
    Renderer, Shadow, Size, Theme,
};

use hyperlock_config::{
    all_presets, find_preset, parse_hex_rgb, validate_webhook_url, BlockRule, BlockingPreset,
    BubbleAnchor, BubblePlacement, EndOfFocusAction, LanguagePreference, QuotaSource,
    RuleMode as BlockingRuleMode, StatePalette, StrictBreakBehavior, ThemeFamily, ThemeMode,
};
use hyperlock_core::{
    find_allowlist_conflicts, resolve_rule_targets, HyperlockEvent, LockLevel, RuleKind, RuleMode,
};
use hyperlock_platform::ServiceStatus;

use crate::app::{
    ConfigTab, HyperlockApp, Message, StateColorSlot, TimelineSegment, WebhookTestStatus,
};
use crate::blocking_ui::{
    effective_remaining_quota_secs, filter_and_paginate_domains, format_cooldown_remaining,
    format_detox_remaining, format_pass_countdown_mm_ss, format_quota_balance_mins,
    EditorQuotaSourceKind, RatchetModalKind, RatchetModalState, RuleEditorDraft, RuleModeKind,
    DOMAIN_FILTER_THRESHOLD, DOMAIN_PAGE_LIMIT,
};
use crate::i18n::{
    event_label, fmt_about_available, fmt_about_downloaded_in, fmt_about_downloading,
    fmt_about_install_tag, fmt_about_up_to_date, fmt_allowlist_item_conflict_badge,
    fmt_detox_remaining_line, fmt_domains_showing_of, fmt_l3_cooldown_pending_line,
    fmt_l3_unlocked_banner, fmt_preset_summary_line, fmt_proportional_preview,
    fmt_quota_status_daily, fmt_quota_status_earned, fmt_ratchet_l2_prompt, fmt_ratchet_l2_wait,
    fmt_ratchet_l3_pending_body, fmt_rule_active_pass_btn, fmt_rule_count_summary,
    fmt_rule_open_pass_btn, fmt_sidebar_downloading, fmt_sidebar_ready, fmt_sidebar_version,
    fmt_whats_new_banner, strings, Lang,
};
use crate::mqtt::MqttConnectionState;
use crate::theme::{
    badge_button_style, blend_opaque, capsule_style, contrast_fg, ghost_button_style,
    hairline_divider_style, header_icon_button_style, minimal_switch_button_style,
    minimal_switch_knob_style, neutral_primary_button_style, outline_button_style,
    primary_button_style, resolve_palette_preview_colors, rgb8, segmented_pill_style,
    shadcn_card_style, shadcn_input_style, sidebar_nav_button_style, solid_shell_style,
    thin_scrollable_style, tooltip_box_style, ThemePalette, FONT_MONO_SEMIBOLD, FONT_UI,
    FONT_UI_MEDIUM, FONT_UI_SEMIBOLD, STRICT_WARNING_AMBER,
};
use crate::ui::icons::{self, IconKind};
use crate::updater::{UpdateStatus, REPO_SLUG};

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let palette = app.palette;
    let lang = app.lang();
    let s = strings(lang);

    // Header fijo (48px)
    let header = container(
        row![
            mouse_area(
                row![
                    container(icons::lucide(IconKind::Settings, palette.text_muted, 15.0))
                        .width(Length::Fixed(16.0))
                        .height(Length::Fixed(18.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center),
                    text(s.cfg_header_title)
                        .size(15)
                        .line_height(text::LineHeight::Absolute(18.0.into()))
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_primary)
                        .height(Length::Fixed(18.0))
                        .align_y(Vertical::Center),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .on_press(Message::DragWindow(window_id)),
            button(icons::lucide(IconKind::X, palette.text_muted, 14.0))
                .width(Length::Fixed(28.0))
                .height(Length::Fixed(28.0))
                .padding(7)
                .style(header_icon_button_style(palette, false))
                .on_press(Message::CloseConfigurator),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(48.0))
    .padding([0, 16])
    .align_y(Alignment::Center);

    let has_update_badge = matches!(
        app.update_status,
        UpdateStatus::Available(_) | UpdateStatus::Downloaded { .. }
    );
    let mut sidebar_col = column![
        sidebar_item(
            ConfigTab::Focus,
            s.tab_focus,
            IconKind::Clock,
            false,
            s.badge_new,
            app.config_tab,
            palette,
        ),
        sidebar_item(
            ConfigTab::Blocks,
            s.tab_blocks,
            IconKind::Shield,
            false,
            s.badge_new,
            app.config_tab,
            palette,
        ),
        sidebar_item(
            ConfigTab::Appearance,
            s.tab_appearance,
            IconKind::Palette,
            false,
            s.badge_new,
            app.config_tab,
            palette,
        ),
        sidebar_item(
            ConfigTab::Integrations,
            s.tab_integrations,
            IconKind::Plug,
            false,
            s.badge_new,
            app.config_tab,
            palette,
        ),
        sidebar_item(
            ConfigTab::About,
            s.tab_about,
            IconKind::Info,
            has_update_badge,
            s.badge_new,
            app.config_tab,
            palette,
        ),
    ]
    .spacing(4)
    .height(Length::Fill);

    if let Some(update_box) = sidebar_update_callout(app, palette) {
        sidebar_col = sidebar_col
            .push(Space::with_height(Length::Fill))
            .push(update_box);
    }

    let sidebar = container(sidebar_col)
        .width(Length::Fixed(164.0))
        .height(Length::Fill)
        .padding([12, 10]);

    let vertical_sep = container(Space::new(Length::Fixed(1.0), Length::Fill))
        .style(hairline_divider_style(palette));

    let panel_content: Element<'a, Message> = match app.config_tab {
        ConfigTab::Focus => focus_tab(app, palette),
        ConfigTab::Blocks => blocks_tab(app, palette),
        ConfigTab::Appearance => appearance_tab(app, palette),
        ConfigTab::Integrations => integrations_tab(app, palette),
        ConfigTab::About => about_tab(app, palette),
    };

    let right_inner: Element<'a, Message> = if app.has_unseen_update {
        let dot = container(Space::new(Length::Fixed(7.0), Length::Fixed(7.0))).style(move |_| {
            container::Style {
                background: Some(Background::Color(palette.focus_accent)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 3.5.into(),
                },
                ..Default::default()
            }
        });
        let whats_new_banner = container(
            row![
                dot,
                text(fmt_whats_new_banner(lang, env!("CARGO_PKG_VERSION")))
                    .size(12.5)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary)
                    .width(Length::Fill),
                button(
                    row![
                        text(s.wn_view_btn)
                            .size(11.5)
                            .line_height(text::LineHeight::Absolute(15.0.into()))
                            .font(FONT_UI_SEMIBOLD)
                            .align_y(Vertical::Center),
                        icons::lucide(IconKind::ExternalLink, palette.accent_fg, 12.0),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding([5, 11])
                .style(neutral_primary_button_style(palette, 6.0))
                .on_press(Message::OpenWhatsNew),
                tooltip(
                    button(icons::lucide(IconKind::X, palette.text_muted, 13.0))
                        .width(Length::Fixed(24.0))
                        .height(Length::Fixed(24.0))
                        .padding(5)
                        .style(header_icon_button_style(palette, false))
                        .on_press(Message::DismissWhatsNewBanner),
                    container(
                        text(s.wn_dismiss_tip)
                            .size(11)
                            .font(FONT_UI)
                            .color(palette.text_primary),
                    )
                    .padding([5, 8])
                    .style(tooltip_box_style(palette)),
                    tooltip::Position::Left,
                )
                .gap(6),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(shadcn_card_style(palette, 10.0));

        column![whats_new_banner, panel_content].spacing(12).into()
    } else {
        panel_content
    };

    let right_panel = scrollable(container(right_inner).width(Length::Fill).padding([14, 18]))
        .width(Length::Fill)
        .height(Length::Fill)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ))
        .style(thin_scrollable_style(palette));

    let main_split = row![sidebar, vertical_sep, right_panel]
        .width(Length::Fill)
        .height(Length::Fill);

    // Footer fijo (44px)
    let footer = container(
        row![
            button(
                row![
                    container(icons::lucide(IconKind::RotateCcw, palette.text_muted, 13.0))
                        .width(Length::Fixed(14.0))
                        .height(Length::Fixed(16.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center),
                    text(s.footer_reset)
                        .size(12)
                        .line_height(text::LineHeight::Absolute(16.0.into()))
                        .font(FONT_UI_MEDIUM)
                        .height(Length::Fixed(16.0))
                        .align_y(Vertical::Center),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([5, 8])
            .style(ghost_button_style(palette))
            .on_press(Message::ResetDefaults),
            Space::with_width(Length::Fill),
            text(app.status_banner.as_deref().unwrap_or(s.footer_autosaved))
                .size(12)
                .line_height(text::LineHeight::Absolute(16.0.into()))
                .font(if app.status_banner.is_some() {
                    FONT_UI_MEDIUM
                } else {
                    FONT_UI
                })
                .color(if app.status_banner.is_some() {
                    palette.focus_accent
                } else {
                    palette.text_muted
                })
                .height(Length::Fixed(16.0))
                .align_y(Vertical::Center),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(44.0))
    .padding([0, 16])
    .align_y(Alignment::Center);

    let shell: Element<'a, Message> = container(column![
        header,
        hairline(palette),
        main_split,
        hairline(palette),
        footer,
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(solid_shell_style(palette, 0.0))
    .into();

    if let Some(modal) = &app.ratchet_modal {
        stack![shell, ratchet_modal_overlay(modal, lang, palette)].into()
    } else {
        shell
    }
}

fn sidebar_item<'a>(
    tab: ConfigTab,
    label: &'static str,
    icon: IconKind,
    show_badge_dot: bool,
    badge_label: &'static str,
    active: ConfigTab,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = tab == active;
    let icon_color = if selected {
        palette.text_primary
    } else {
        palette.text_muted
    };

    let icon_box = container(icons::icon(icon, selected, icon_color, 15.0))
        .width(Length::Fixed(16.0))
        .height(Length::Fixed(16.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);

    let label_el = text(label)
        .size(13)
        .line_height(text::LineHeight::Absolute(16.0.into()))
        .font(if selected {
            FONT_UI_SEMIBOLD
        } else {
            FONT_UI_MEDIUM
        })
        .color(icon_color)
        .width(Length::Fill)
        .height(Length::Fixed(16.0))
        .align_y(Vertical::Center);

    let mut content = row![icon_box, label_el]
        .spacing(8)
        .height(Length::Fill)
        .align_y(Alignment::Center);

    if show_badge_dot {
        let badge_fg = contrast_fg(palette.focus_accent);
        content = content.push(
            container(
                text(badge_label)
                    .size(10)
                    .line_height(text::LineHeight::Absolute(12.0.into()))
                    .font(FONT_UI_SEMIBOLD)
                    .color(badge_fg)
                    .align_y(Vertical::Center),
            )
            .padding([2, 6])
            .align_y(Alignment::Center)
            .style(move |_| container::Style {
                background: Some(Background::Color(palette.focus_accent)),
                border: Border {
                    radius: 999.0.into(),
                    color: Color::TRANSPARENT,
                    width: 0.0,
                },
                ..Default::default()
            }),
        );
    }

    button(content)
        .width(Length::Fill)
        .height(Length::Fixed(34.0))
        .padding([0, 10])
        .style(sidebar_nav_button_style(palette, selected))
        .on_press(Message::SelectConfigTab(tab))
        .into()
}

fn sidebar_update_callout<'a>(
    app: &'a HyperlockApp,
    palette: ThemePalette,
) -> Option<Element<'a, Message>> {
    let lang = app.lang();
    let s = strings(lang);
    match &app.update_status {
        UpdateStatus::Available(info) => {
            let btn_fg = contrast_fg(palette.focus_accent);
            let action_btn = if info.asset_download_url.is_some() {
                button(
                    row![
                        icons::lucide(IconKind::Download, btn_fg, 11.0),
                        text(s.sidebar_update_btn).size(11).font(FONT_UI_SEMIBOLD),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([5, 8])
                .style(primary_button_style(
                    palette,
                    6.0,
                    Some(palette.focus_accent),
                ))
                .on_press(Message::DownloadAndInstallUpdate)
            } else {
                button(
                    text(s.sidebar_view_release)
                        .size(11)
                        .font(FONT_UI_SEMIBOLD)
                        .color(btn_fg),
                )
                .width(Length::Fill)
                .padding([5, 8])
                .style(primary_button_style(
                    palette,
                    6.0,
                    Some(palette.focus_accent),
                ))
                .on_press(Message::SelectConfigTab(ConfigTab::About))
            };

            Some(
                container(
                    column![
                        text(fmt_sidebar_version(lang, &info.tag))
                            .size(12)
                            .font(FONT_UI_SEMIBOLD)
                            .color(palette.text_primary),
                        text(s.sidebar_update_available)
                            .size(11)
                            .font(FONT_UI)
                            .color(palette.text_muted),
                        action_btn,
                    ]
                    .spacing(6),
                )
                .width(Length::Fill)
                .padding([9, 10])
                .style(move |_| container::Style {
                    text_color: Some(palette.text_primary),
                    background: Some(Background::Color(palette.card_bg)),
                    border: Border {
                        color: blend_opaque(palette.focus_accent, palette.border, 0.55),
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    shadow: Shadow::default(),
                })
                .into(),
            )
        }
        UpdateStatus::Downloading(info) => Some(
            container(
                column![
                    text(fmt_sidebar_downloading(lang, &info.tag))
                        .size(12)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.focus_accent),
                    text(s.sidebar_preparing)
                        .size(11)
                        .font(FONT_UI)
                        .color(palette.text_muted),
                ]
                .spacing(3),
            )
            .width(Length::Fill)
            .padding([9, 10])
            .style(shadcn_card_style(palette, 8.0))
            .into(),
        ),
        UpdateStatus::Downloaded { release, .. } => {
            let btn_fg = contrast_fg(palette.break_accent);
            Some(
                container(
                    column![
                        text(fmt_sidebar_ready(lang, &release.tag))
                            .size(12)
                            .font(FONT_UI_SEMIBOLD)
                            .color(palette.text_primary),
                        button(
                            row![
                                icons::lucide(IconKind::Download, btn_fg, 11.0),
                                text(s.sidebar_install_now)
                                    .size(11)
                                    .font(FONT_UI_SEMIBOLD)
                                    .color(btn_fg),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([5, 8])
                        .style(primary_button_style(
                            palette,
                            6.0,
                            Some(palette.break_accent),
                        ))
                        .on_press(Message::InstallDownloadedUpdate),
                    ]
                    .spacing(6),
                )
                .width(Length::Fill)
                .padding([9, 10])
                .style(shadcn_card_style(palette, 8.0))
                .into(),
            )
        }
        _ => None,
    }
}

// -----------------------------------------------------------------------------
// Tab 1: Enfoque (Línea de Tiempo Proporcional + Switches minimalistas)
// -----------------------------------------------------------------------------

fn focus_tab<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    let lang = app.lang();
    let s = strings(lang);
    let selected = app.selected_timeline_segment;
    let (seg_label, seg_mins, seg_color) = match selected {
        TimelineSegment::Focus => (
            s.seg_focus,
            app.config.focus_duration_mins,
            palette.focus_accent,
        ),
        TimelineSegment::ShortBreak => (
            s.seg_short_break,
            app.config.short_break_mins,
            palette.break_accent,
        ),
        TimelineSegment::LongBreak => (
            s.seg_long_break,
            app.config.long_break_mins,
            palette.long_break_accent,
        ),
        TimelineSegment::MaxFlow => (
            s.seg_max_flow,
            app.config.max_flow_extension_mins,
            palette.flow_accent,
        ),
    };

    let timeline_canvas = canvas(TimelineBar {
        focus_mins: app.config.focus_duration_mins,
        short_break_mins: app.config.short_break_mins,
        long_break_mins: app.config.long_break_mins,
        max_flow_mins: app.config.max_flow_extension_mins,
        selected,
        palette,
    })
    .width(Length::Fill)
    .height(Length::Fixed(34.0));

    let seg_dot =
        container(Space::new(Length::Fixed(8.0), Length::Fixed(8.0))).style(move |_theme| {
            container::Style {
                background: Some(Background::Color(seg_color)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 4.0.into(),
                },
                text_color: None,
                shadow: Shadow::default(),
            }
        });

    let mini_bar = row![
        seg_dot,
        text(seg_label)
            .size(13)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        Space::with_width(Length::Fill),
        button(
            container(text("−").size(14).font(FONT_MONO_SEMIBOLD))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
        .padding(0)
        .style(outline_button_style(palette, false))
        .on_press(Message::StepSelectedTimelineSegment(-1)),
        container(
            text(format!("{seg_mins}m"))
                .size(14)
                .font(FONT_MONO_SEMIBOLD)
                .color(palette.text_primary),
        )
        .width(Length::Fixed(50.0))
        .align_x(Alignment::Center),
        button(
            container(text("+").size(14).font(FONT_MONO_SEMIBOLD))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
        .padding(0)
        .style(outline_button_style(palette, false))
        .on_press(Message::StepSelectedTimelineSegment(1)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let timeline_card = container(column![
        container(timeline_canvas).padding([12, 12]),
        hairline(palette),
        container(mini_bar).padding([9, 12]),
    ])
    .style(shadcn_card_style(palette, 10.0));

    let end_of_focus_row = container(
        row![
            text(s.lbl_end_of_focus)
                .size(13)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary)
                .width(Length::Fill),
            container(
                row![
                    end_of_focus_option(
                        s.end_ask,
                        EndOfFocusAction::AskInPill,
                        app.config.end_of_focus,
                        palette,
                    ),
                    end_of_focus_option(
                        s.end_break,
                        EndOfFocusAction::AutoBreak,
                        app.config.end_of_focus,
                        palette,
                    ),
                    end_of_focus_option(
                        s.end_flow,
                        EndOfFocusAction::AutoFlow,
                        app.config.end_of_focus,
                        palette,
                    ),
                ]
                .spacing(2),
            )
            .padding(2)
            .style(capsule_style(palette, 8.0)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([9, 12]);

    let sound_row = container(
        row![
            text(s.lbl_completion_sound)
                .size(13)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary)
                .width(Length::Fill),
            button(icons::lucide(IconKind::Volume2, palette.text_muted, 13.0))
                .width(Length::Fixed(24.0))
                .height(Length::Fixed(24.0))
                .padding(5)
                .style(header_icon_button_style(palette, false))
                .on_press(Message::PreviewCompletionChime),
            minimal_switch(
                app.config.completion_sound_enabled,
                Message::ConfigToggleCompletionSound,
                palette,
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([9, 12]);

    let preview_focus_mins = app.config.focus_duration_mins.max(1);
    let preview_divisor = u64::from(app.config.flowtime_break_divisor.max(1));
    let preview_short_secs = app.config.short_break_mins.max(1).saturating_mul(60);
    let preview_floor = preview_short_secs.min(180);
    let preview_cap =
        u64::from(app.config.max_proportional_break_minutes.max(1)).saturating_mul(60);
    let preview_break_secs = ((preview_focus_mins.saturating_mul(60)) / preview_divisor)
        .max(preview_floor)
        .min(preview_cap.max(preview_floor));
    let preview_break_mins = preview_break_secs.div_ceil(60).max(1);

    let proportional_break_row = container(
        row![
            column![
                text(s.lbl_proportional_break)
                    .size(13)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                text(s.desc_proportional_break)
                    .size(12)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            minimal_switch(
                app.config.proportional_break_enabled,
                Message::ConfigToggleProportionalBreak,
                palette,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([9, 12]);

    let flow_nudge_row = container(
        row![
            column![
                text(s.lbl_flow_nudge)
                    .size(13)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                text(s.desc_flow_nudge)
                    .size(12)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            minimal_switch(
                app.config.flow_nudge_enabled,
                Message::ConfigToggleFlowNudge,
                palette,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([9, 12]);

    let strict_break_row = container(
        row![
            column![
                text(s.lbl_strict_break)
                    .size(13)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                text(s.desc_strict_break)
                    .size(12)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            minimal_switch(
                app.config.strict_break_mode,
                Message::ConfigToggleStrictBreakMode,
                palette,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([9, 12]);

    // IA: tres grupos con encabezado propio (fin de enfoque y Flow / descansos / avisos y reloj).
    let mut switch_rows: Vec<Element<'_, Message>> = vec![end_of_focus_row.into()];
    let mut break_rows: Vec<Element<'_, Message>> = vec![proportional_break_row.into()];
    let mut alert_rows: Vec<Element<'_, Message>> = vec![sound_row.into()];

    if app.config.end_of_focus == EndOfFocusAction::AutoFlow {
        let passive_reading_row = container(
            row![
                column![
                    text(s.lbl_passive_reading)
                        .size(13)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary),
                    text(s.desc_passive_reading)
                        .size(12)
                        .font(FONT_UI)
                        .color(palette.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                minimal_switch(
                    app.config.passive_reading_auto_flow,
                    Message::ConfigTogglePassiveReadingAutoFlow,
                    palette,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([9, 12]);
        switch_rows.push(hairline(palette));
        switch_rows.push(passive_reading_row.into());
    }

    if app.config.proportional_break_enabled {
        let ratio_row = container(
            row![
                text(fmt_proportional_preview(
                    lang,
                    preview_focus_mins,
                    preview_break_mins,
                ))
                .size(12)
                .font(FONT_UI)
                .color(palette.text_muted)
                .width(Length::Fill),
                container(
                    row![
                        focus_segment_pill(
                            "1:5",
                            app.config.flowtime_break_divisor == 5,
                            Message::ConfigFlowtimeDivisorChanged(5),
                            palette,
                        ),
                        focus_segment_pill(
                            "1:4",
                            app.config.flowtime_break_divisor == 4,
                            Message::ConfigFlowtimeDivisorChanged(4),
                            palette,
                        ),
                        focus_segment_pill(
                            "1:3",
                            app.config.flowtime_break_divisor == 3,
                            Message::ConfigFlowtimeDivisorChanged(3),
                            palette,
                        ),
                    ]
                    .spacing(2),
                )
                .padding(2)
                .style(capsule_style(palette, 8.0)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([8, 12]);
        break_rows.push(ratio_row.into());
    }

    switch_rows.push(hairline(palette));
    switch_rows.push(flow_nudge_row.into());
    if app.config.flow_nudge_enabled {
        let nudge_row = container(
            row![
                Space::with_width(Length::Fill),
                container(
                    row![
                        focus_segment_pill(
                            "30m",
                            app.config.flow_nudge_minutes == 30,
                            Message::ConfigFlowNudgeMinutesChanged(30),
                            palette,
                        ),
                        focus_segment_pill(
                            "35m",
                            app.config.flow_nudge_minutes == 35,
                            Message::ConfigFlowNudgeMinutesChanged(35),
                            palette,
                        ),
                        focus_segment_pill(
                            "45m",
                            app.config.flow_nudge_minutes == 45,
                            Message::ConfigFlowNudgeMinutesChanged(45),
                            palette,
                        ),
                    ]
                    .spacing(2),
                )
                .padding(2)
                .style(capsule_style(palette, 8.0)),
            ]
            .align_y(Alignment::Center),
        )
        .padding([6, 12]);
        switch_rows.push(nudge_row.into());
    }

    break_rows.push(hairline(palette));
    break_rows.push(strict_break_row.into());
    if app.config.strict_break_mode {
        let behavior_row = container(
            row![
                text(s.lbl_strict_break_behavior)
                    .size(12)
                    .font(FONT_UI)
                    .color(palette.text_muted)
                    .width(Length::Fill),
                container(
                    row![
                        focus_segment_pill(
                            s.strict_reset_opt,
                            app.config.strict_break_behavior == StrictBreakBehavior::ResetTimer,
                            Message::ConfigStrictBreakBehaviorChanged(
                                StrictBreakBehavior::ResetTimer,
                            ),
                            palette,
                        ),
                        focus_segment_pill(
                            s.strict_reminder_opt,
                            app.config.strict_break_behavior == StrictBreakBehavior::GentleReminder,
                            Message::ConfigStrictBreakBehaviorChanged(
                                StrictBreakBehavior::GentleReminder,
                            ),
                            palette,
                        ),
                    ]
                    .spacing(2),
                )
                .padding(2)
                .style(capsule_style(palette, 8.0)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([8, 12]);
        break_rows.push(behavior_row.into());
    }

    alert_rows.push(hairline(palette));
    alert_rows.push(switch_row(
        s.lbl_completion_notif,
        app.config.completion_notification_enabled,
        Message::ConfigToggleCompletionNotification,
        palette,
    ));
    alert_rows.push(hairline(palette));
    alert_rows.push(switch_row(
        s.lbl_show_seconds,
        app.config.show_seconds,
        Message::ToggleShowSeconds,
        palette,
    ));

    let switches_card = container(column(switch_rows)).style(shadcn_card_style(palette, 10.0));
    let breaks_card = container(column(break_rows)).style(shadcn_card_style(palette, 10.0));
    let alerts_card = container(column(alert_rows)).style(shadcn_card_style(palette, 10.0));

    let is_pomodoro = app.config.is_pomodoro_preset();
    let pomodoro_reset_btn = button(
        row![
            icons::lucide(IconKind::RotateCcw, palette.text_muted, 12.0),
            text(s.preset_pomodoro).size(12).font(if is_pomodoro {
                FONT_UI_SEMIBOLD
            } else {
                FONT_UI_MEDIUM
            }),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([4, 9])
    .style(outline_button_style(palette, is_pomodoro))
    .on_press(Message::ResetTimelineToPomodoro);

    let timeline_header = row![
        section_heading(s.sec_timeline, palette),
        Space::with_width(Length::Fill),
        pomodoro_reset_btn,
    ]
    .align_y(Alignment::Center);

    let hotkey_card = brain_dump_hotkey_card(app, palette);

    column![
        column![timeline_header, timeline_card].spacing(8),
        column![section_heading(s.sec_end_of_focus, palette), switches_card].spacing(8),
        column![section_heading(s.sec_breaks, palette), breaks_card].spacing(8),
        column![section_heading(s.sec_alerts_clock, palette), alerts_card].spacing(8),
        column![section_heading(s.sec_quick_capture, palette), hotkey_card].spacing(8),
    ]
    .spacing(16)
    .into()
}

fn brain_dump_hotkey_card<'a>(
    app: &'a HyperlockApp,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let s = strings(app.lang());

    let capture_btn_label = if app.capturing_hotkey {
        s.hotkey_press
    } else {
        s.hotkey_capture
    };

    let capture_btn: Element<'a, Message> = if app.capturing_hotkey {
        button(text(capture_btn_label).size(12).font(FONT_UI_SEMIBOLD))
            .padding([5, 10])
            .style(primary_button_style(
                palette,
                6.0,
                Some(palette.focus_accent),
            ))
            .on_press(Message::ToggleHotkeyCapture)
            .into()
    } else {
        button(text(capture_btn_label).size(12).font(FONT_UI_SEMIBOLD))
            .padding([5, 10])
            .style(outline_button_style(palette, false))
            .on_press(Message::ToggleHotkeyCapture)
            .into()
    };

    let hotkey_cap = container(
        text(app.config.brain_dump_hotkey.as_str())
            .size(11.5)
            .font(FONT_MONO_SEMIBOLD)
            .color(palette.text_primary),
    )
    .padding([2, 7])
    .style(capsule_style(palette, 5.0));

    let mut hotkey_block = column![row![
        column![
            text(s.lbl_hotkey)
                .size(13)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary),
            hotkey_cap,
        ]
        .spacing(4)
        .width(Length::Fill),
        capture_btn,
        button(
            text(if app.manual_hotkey_edit {
                s.hotkey_hide
            } else {
                s.hotkey_edit
            })
            .size(12)
            .font(FONT_UI_MEDIUM),
        )
        .padding([5, 8])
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
                    .padding([6, 10])
                    .size(12)
                    .style(shadcn_input_style(palette)),
                button(text(s.hotkey_apply).size(12).font(FONT_UI_SEMIBOLD))
                    .padding([6, 12])
                    .style(primary_button_style(palette, 6.0, None))
                    .on_press(Message::SaveHotkeyConfig),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    container(hotkey_block)
        .width(Length::Fill)
        .padding([12, 12])
        .style(shadcn_card_style(palette, 10.0))
        .into()
}

fn focus_segment_pill<'a>(
    label: &'static str,
    selected: bool,
    on_press: Message,
    palette: ThemePalette,
) -> Element<'a, Message> {
    button(
        text(label)
            .size(12)
            .font(if selected {
                FONT_UI_SEMIBOLD
            } else {
                FONT_UI_MEDIUM
            })
            .color(if selected {
                palette.text_primary
            } else {
                palette.text_muted
            }),
    )
    .padding([4, 9])
    .style(segmented_pill_style(palette, selected))
    .on_press(on_press)
    .into()
}

fn end_of_focus_option<'a>(
    label: &'static str,
    action: EndOfFocusAction,
    active: EndOfFocusAction,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = action == active;
    focus_segment_pill(
        label,
        selected,
        Message::ConfigEndOfFocusChanged(action),
        palette,
    )
}

// -----------------------------------------------------------------------------
// Tab 2: Bloqueos (Tarjetas de BlockRule + Editor + Cupos/Detox + Allowlist L3)
// -----------------------------------------------------------------------------

fn blocks_tab<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    let lang = app.lang();
    let s = strings(lang);
    let now_utc = chrono::Utc::now().timestamp();
    let utc_offset_secs = i64::from(chrono::Local::now().offset().local_minus_utc());

    let top_header = row![
        column![
            text(s.blocks_title)
                .size(14)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_primary),
            text(s.blocks_subtitle)
                .size(12)
                .font(FONT_UI)
                .color(palette.text_muted),
        ]
        .spacing(2)
        .width(Length::Fill),
        button(
            row![
                icons::lucide(IconKind::Plus, contrast_fg(palette.accent), 12.0),
                text(s.btn_new_rule).size(12).font(FONT_UI_SEMIBOLD),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([6, 11])
        .style(neutral_primary_button_style(palette, 8.0))
        .on_press(Message::OpenCreateRuleEditor),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut rules_section = column![top_header].spacing(10);

    if let Some(notice) = &app.blocks_notice {
        let notice_card = container(
            row![
                icons::lucide(IconKind::ShieldAlert, STRICT_WARNING_AMBER, 14.0),
                text(notice.as_str())
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary)
                    .width(Length::Fill),
                button(icons::lucide(IconKind::X, palette.text_muted, 12.0))
                    .width(Length::Fixed(22.0))
                    .height(Length::Fixed(22.0))
                    .padding(4)
                    .style(header_icon_button_style(palette, false))
                    .on_press(Message::DismissBlocksNotice),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([9, 12])
        .style(notice_banner_style(palette, STRICT_WARNING_AMBER));
        rules_section = rules_section.push(notice_card);
    }

    if let Some(editor) = &app.rule_editor {
        rules_section = rules_section.push(rule_editor_card(editor, lang, palette));
    }

    if app.config.block_rules.is_empty() {
        rules_section = rules_section.push(
            container(
                text(s.rule_cards_empty)
                    .size(12)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            )
            .padding([14, 12])
            .width(Length::Fill)
            .style(shadcn_card_style(palette, 10.0)),
        );
    } else {
        for rule in &app.config.block_rules {
            rules_section = rules_section.push(block_rule_card(
                app,
                rule,
                now_utc,
                utc_offset_secs,
                palette,
            ));
        }
    }

    let vault_section = column![
        section_heading(s.sec_blocks_vault, palette),
        l3_allowlist_card(app, palette),
    ]
    .spacing(8);

    let service_section = column![
        section_heading(s.sec_blocks_service, palette),
        web_blocker_service_card(app, palette),
    ]
    .spacing(8);

    column![rules_section, vault_section, service_section]
        .spacing(16)
        .into()
}

fn rule_mode_badge_label(mode: &BlockingRuleMode, s: &crate::i18n::Strings) -> &'static str {
    match mode {
        BlockingRuleMode::DuringFocus { .. } => s.mode_focus_label,
        BlockingRuleMode::Always => s.mode_always_label,
        BlockingRuleMode::Detox { .. } => s.mode_detox_label,
        BlockingRuleMode::Quota { .. } => s.mode_quota_label,
    }
}

fn rule_mode_kind_label(kind: RuleModeKind, s: &crate::i18n::Strings) -> &'static str {
    match kind {
        RuleModeKind::DuringFocus => s.mode_focus_label,
        RuleModeKind::Always => s.mode_always_label,
        RuleModeKind::Detox => s.mode_detox_label,
        RuleModeKind::Quota => s.mode_quota_label,
    }
}

fn lock_level_short(level: LockLevel, s: &crate::i18n::Strings) -> &'static str {
    match level {
        LockLevel::Level1 => s.lock_badge_l1,
        LockLevel::Level2 => s.lock_badge_l2,
        LockLevel::Level3 => s.lock_badge_l3,
    }
}

fn block_rule_card<'a>(
    app: &'a HyperlockApp,
    rule: &'a BlockRule,
    now_utc: i64,
    utc_offset_secs: i64,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let lang = app.lang();
    let s = strings(lang);
    let expanded = app.expanded_rule_id.as_deref() == Some(rule.id.as_str());

    let mode_color = match &rule.mode {
        BlockingRuleMode::DuringFocus { .. } => palette.focus_accent,
        BlockingRuleMode::Always => palette.text_muted,
        BlockingRuleMode::Detox { .. } => STRICT_WARNING_AMBER,
        BlockingRuleMode::Quota { .. } => palette.break_accent,
    };

    let mode_pill = container(
        text(rule_mode_badge_label(&rule.mode, s))
            .size(11)
            .font(FONT_UI_SEMIBOLD)
            .color(mode_color),
    )
    .padding([2, 7])
    .style(capsule_style(palette, 6.0));

    let lock_pill = container(
        text(lock_level_short(rule.lock_level, s))
            .size(11)
            .font(FONT_MONO_SEMIBOLD)
            .color(palette.text_muted),
    )
    .padding([2, 6])
    .style(capsule_style(palette, 6.0));

    let chevron = if expanded {
        IconKind::ChevronDown
    } else {
        IconKind::ChevronRight
    };

    let resolved = resolve_rule_targets(rule);
    let exceptions_count = rule.excluded_domains.len() + rule.excluded_apps.len();

    let mut title_info_col = column![
        row![
            text(rule.name.as_str())
                .size(13)
                .font(FONT_UI_SEMIBOLD)
                .color(if rule.enabled {
                    palette.text_primary
                } else {
                    palette.text_muted
                }),
            mode_pill,
            lock_pill,
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        text(fmt_rule_count_summary(
            lang,
            resolved.domains.len(),
            resolved.apps.len(),
            exceptions_count,
        ))
        .size(11)
        .font(FONT_UI)
        .color(palette.text_muted),
    ]
    .spacing(3);

    if !rule.preset_ids.is_empty() {
        let mut cat_badges = row![].spacing(4);
        for preset_id in &rule.preset_ids {
            if let Some(preset) = find_preset(preset_id) {
                let label = match lang {
                    Lang::Es => preset.name_es,
                    Lang::En => preset.name_en,
                };
                cat_badges = cat_badges.push(
                    container(
                        text(format!("{label} · {}", preset.domains.len()))
                            .size(10)
                            .font(FONT_UI_MEDIUM)
                            .color(palette.text_primary),
                    )
                    .padding([2, 6])
                    .style(capsule_style(palette, 6.0)),
                );
            }
        }
        title_info_col = title_info_col.push(cat_badges.wrap());
    }

    let header_left = button(
        row![
            icons::lucide(chevron, palette.text_muted, 13.0),
            title_info_col,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([2, 4])
    .style(ghost_button_style(palette))
    .on_press(Message::ToggleRuleExpanded(rule.id.clone()));

    let header_actions = row![
        button(icons::lucide(IconKind::Pencil, palette.text_muted, 12.0))
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .padding(5)
            .style(header_icon_button_style(palette, false))
            .on_press(Message::OpenEditRuleEditor(rule.id.clone())),
        button(icons::lucide(IconKind::Trash2, palette.text_muted, 12.0))
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .padding(5)
            .style(header_icon_button_style(palette, false))
            .on_press(Message::DeleteBlockRule(rule.id.clone())),
        minimal_switch(
            rule.enabled,
            Message::ToggleRuleEnabled(rule.id.clone(), !rule.enabled),
            palette,
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let header_row = container(
        row![header_left, header_actions]
            .spacing(8)
            .align_y(Alignment::Center),
    )
    .padding([9, 12]);

    let mut card_col = column![header_row];

    // Operational state row (zero daily history / zero streaks / zero analytics)
    let status_row: Option<Element<'a, Message>> = match &rule.mode {
        BlockingRuleMode::DuringFocus { include_breaks } => Some(
            container(
                text(if *include_breaks {
                    s.mode_focus_breaks_desc
                } else {
                    s.mode_focus_desc
                })
                .size(11)
                .font(FONT_UI)
                .color(palette.text_muted),
            )
            .padding([6, 12])
            .into(),
        ),
        BlockingRuleMode::Always => Some(
            container(
                text(s.mode_always_desc)
                    .size(11)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            )
            .padding([6, 12])
            .into(),
        ),
        BlockingRuleMode::Detox { ends_at_utc } => {
            let remaining = *ends_at_utc - now_utc;
            let status_txt = if remaining > 0 {
                fmt_detox_remaining_line(lang, &format_detox_remaining(remaining, lang))
            } else {
                s.detox_expired_badge.to_string()
            };
            Some(
                container(
                    row![
                        text(status_txt)
                            .size(12)
                            .font(FONT_UI_MEDIUM)
                            .color(if remaining > 0 {
                                STRICT_WARNING_AMBER
                            } else {
                                palette.text_muted
                            })
                            .width(Length::Fill),
                        button(
                            row![
                                icons::lucide(IconKind::Plus, palette.text_muted, 11.0),
                                text(s.btn_extend_detox_24h).size(11).font(FONT_UI_SEMIBOLD),
                            ]
                            .spacing(4)
                            .align_y(Alignment::Center),
                        )
                        .padding([4, 9])
                        .style(outline_button_style(palette, false))
                        .on_press(Message::ExtendDetoxRule24h(rule.id.clone())),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([8, 12])
                .into(),
            )
        }
        BlockingRuleMode::Quota {
            source,
            pass_duration_minutes,
            allow_during_breaks,
        } => {
            let (rem_secs, cycles_today) =
                effective_remaining_quota_secs(rule, &app.quota_states, now_utc, utc_offset_secs);
            let rem_formatted = format_quota_balance_mins(rem_secs);
            let balance_line = match source {
                QuotaSource::DailyFixed { daily_minutes, .. } => {
                    fmt_quota_status_daily(lang, &rem_formatted, *daily_minutes)
                }
                QuotaSource::EarnedByFocus {
                    pomodoros_per_reward,
                    reward_minutes,
                    daily_cap_minutes,
                    ..
                } => fmt_quota_status_earned(
                    lang,
                    &rem_formatted,
                    *daily_cap_minutes,
                    cycles_today,
                    *pomodoros_per_reward,
                    *reward_minutes,
                ),
            };
            let break_tag = if *allow_during_breaks {
                s.quota_break_allowed
            } else {
                s.quota_break_blocked
            };

            let active_pass = app
                .active_passes
                .iter()
                .find(|p| p.rule_id == rule.id && p.expires_at_utc > now_utc);

            let pass_cta: Element<'a, Message> = if let Some(pass) = active_pass {
                let mm_ss = format_pass_countdown_mm_ss((pass.expires_at_utc - now_utc).max(0));
                button(
                    text(fmt_rule_active_pass_btn(lang, &mm_ss))
                        .size(11)
                        .font(FONT_MONO_SEMIBOLD),
                )
                .padding([5, 10])
                .style(primary_button_style(
                    palette,
                    7.0,
                    Some(palette.break_accent),
                ))
                .on_press(Message::EndQuotaPass(rule.id.clone()))
                .into()
            } else {
                let ctx = app.evaluation_context();
                let allowed_phase = !ctx.is_focus_active
                    && (ctx.is_idle || (*allow_during_breaks && ctx.is_break_active));
                let can_open = rule.enabled && allowed_phase && rem_secs > 0;
                let mut btn = button(
                    text(fmt_rule_open_pass_btn(lang, *pass_duration_minutes))
                        .size(11)
                        .font(FONT_UI_SEMIBOLD),
                )
                .padding([5, 10])
                .style(outline_button_style(palette, false));
                if can_open {
                    btn = btn.on_press(Message::StartQuotaPass(rule.id.clone()));
                }
                btn.into()
            };

            Some(
                container(
                    row![
                        column![
                            text(balance_line)
                                .size(12)
                                .font(FONT_UI_MEDIUM)
                                .color(palette.text_primary),
                            text(break_tag)
                                .size(11)
                                .font(FONT_UI)
                                .color(palette.text_muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        pass_cta,
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([8, 12])
                .into(),
            )
        }
    };

    if let Some(sr) = status_row {
        card_col = card_col.push(hairline(palette)).push(sr);
    }

    if let Some(pending) = rule.pending_unlock {
        let pending_bar: Element<'a, Message> = if now_utc < pending.unlocks_at_utc {
            let rem_str = format_cooldown_remaining(pending.unlocks_at_utc - now_utc, lang);
            container(
                row![
                    icons::lucide(IconKind::Clock, STRICT_WARNING_AMBER, 12.0),
                    text(fmt_l3_cooldown_pending_line(lang, &rem_str))
                        .size(11)
                        .font(FONT_UI_MEDIUM)
                        .color(STRICT_WARNING_AMBER)
                        .width(Length::Fill),
                    button(text(s.btn_cancel_l3_unlock).size(11).font(FONT_UI_MEDIUM))
                        .padding([3, 8])
                        .style(outline_button_style(palette, false))
                        .on_press(Message::RatchetCancelL3Unlock(rule.id.clone())),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([7, 12])
            .into()
        } else {
            container(
                row![
                    icons::lucide(IconKind::Check, palette.break_accent, 12.0),
                    text(fmt_l3_unlocked_banner(lang))
                        .size(11)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.break_accent),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([7, 12])
            .into()
        };
        card_col = card_col.push(hairline(palette)).push(pending_bar);
    }

    if expanded {
        card_col = card_col
            .push(hairline(palette))
            .push(expanded_rule_targets_drawer(app, rule, palette));
    }

    container(card_col)
        .width(Length::Fill)
        .style(shadcn_card_style(palette, 10.0))
        .into()
}

fn expanded_rule_targets_drawer<'a>(
    app: &'a HyperlockApp,
    rule: &'a BlockRule,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let lang = app.lang();
    let s = strings(lang);

    // 1. Categorías (referencias a preset_ids, sin volcar URLs internas)
    let mut attached_categories = row![].spacing(6).align_y(Alignment::Center);
    let mut has_attached_presets = false;
    for preset_id in &rule.preset_ids {
        if let Some(preset) = find_preset(preset_id) {
            has_attached_presets = true;
            let (label, desc) = match lang {
                Lang::Es => (preset.name_es, preset.description_es),
                Lang::En => (preset.name_en, preset.description_en),
            };
            let chip = button(
                row![
                    text(format!("{label} · {}", preset.domains.len()))
                        .size(11)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary),
                    icons::lucide(IconKind::X, palette.text_muted, 10.0),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding([4, 8])
            .style(badge_button_style(palette, palette.break_accent))
            .on_press(Message::DetachPresetFromRule(
                rule.id.clone(),
                preset.id.to_string(),
            ));

            attached_categories = attached_categories.push(
                tooltip(
                    chip,
                    container(
                        text(desc)
                            .size(11)
                            .font(FONT_UI)
                            .color(palette.text_primary),
                    )
                    .padding([5, 8])
                    .style(tooltip_box_style(palette)),
                    tooltip::Position::Top,
                )
                .gap(6),
            );
        }
    }

    let attached_block: Element<'a, Message> = if has_attached_presets {
        attached_categories.wrap().into()
    } else {
        text(s.rule_categories_empty)
            .size(12)
            .font(FONT_UI)
            .color(palette.text_muted)
            .into()
    };

    let mut available_presets_row = row![].spacing(6);
    let mut has_available_presets = false;
    for preset in all_presets() {
        let already_attached = rule
            .preset_ids
            .iter()
            .any(|id| id.eq_ignore_ascii_case(preset.id));
        if !already_attached {
            has_available_presets = true;
            available_presets_row = available_presets_row.push(preset_chip_with_tooltip(
                preset,
                false,
                lang,
                palette,
                Message::AttachPresetToRule(rule.id.clone(), preset.id),
            ));
        }
    }

    let mut categories_section = column![
        text(s.rule_categories_title)
            .size(11)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_muted),
        attached_block,
    ]
    .spacing(6);

    if has_available_presets {
        categories_section = categories_section.push(
            column![
                text(s.rule_add_category_title)
                    .size(10)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_muted),
                available_presets_row.wrap(),
            ]
            .spacing(4),
        );
    }

    // 2. Dominios y apps manuales
    let kind_toggle = container(
        row![
            button(text(s.add_web).size(11).font(FONT_UI_MEDIUM))
                .padding([4, 8])
                .style(segmented_pill_style(
                    palette,
                    app.rule_target_kind == RuleKind::Domain,
                ))
                .on_press(Message::RuleTargetKindChanged(RuleKind::Domain)),
            button(text(s.add_app).size(11).font(FONT_UI_MEDIUM))
                .padding([4, 8])
                .style(segmented_pill_style(
                    palette,
                    app.rule_target_kind == RuleKind::App,
                ))
                .on_press(Message::RuleTargetKindChanged(RuleKind::App)),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(capsule_style(palette, 7.0));

    let add_bar = row![
        kind_toggle,
        text_input(
            if app.rule_target_kind == RuleKind::Domain {
                s.add_web_placeholder
            } else {
                s.add_app_placeholder
            },
            &app.rule_target_input,
        )
        .on_input(Message::RuleTargetInputChanged)
        .on_submit(Message::AddTargetsToRule(rule.id.clone()))
        .font(FONT_UI)
        .padding([6, 10])
        .size(12)
        .style(shadcn_input_style(palette)),
        button(
            container(icons::lucide(IconKind::Plus, palette.accent_fg, 13.0))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(28.0))
        .height(Length::Fixed(28.0))
        .padding(0)
        .style(primary_button_style(palette, 7.0, None))
        .on_press(Message::AddTargetsToRule(rule.id.clone())),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let filtered = filter_and_paginate_domains(
        &rule.domains,
        &app.rule_domain_filter,
        app.rule_show_all_domains,
    );

    let chips_area: Element<'a, Message> = if rule.domains.is_empty() && rule.apps.is_empty() {
        text(s.rule_manual_targets_empty)
            .size(12)
            .font(FONT_UI)
            .color(palette.text_muted)
            .into()
    } else {
        let mut chips = row![].spacing(6).align_y(Alignment::Center);
        for dom in &filtered.visible {
            chips = chips.push(
                button(
                    row![
                        text(s.kind_web_badge)
                            .size(10)
                            .font(FONT_UI_SEMIBOLD)
                            .color(palette.text_muted),
                        text(dom.as_str())
                            .size(12)
                            .font(FONT_UI_MEDIUM)
                            .color(palette.text_primary),
                        icons::lucide(IconKind::X, palette.text_muted, 10.0),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding([4, 8])
                .style(badge_button_style(palette, palette.friction_accent))
                .on_press(Message::RemoveTargetFromRule(
                    rule.id.clone(),
                    RuleKind::Domain,
                    (*dom).clone(),
                )),
            );
        }
        for app_name in &rule.apps {
            chips = chips.push(
                button(
                    row![
                        text(s.kind_app_badge)
                            .size(10)
                            .font(FONT_UI_SEMIBOLD)
                            .color(palette.text_muted),
                        text(app_name.as_str())
                            .size(12)
                            .font(FONT_UI_MEDIUM)
                            .color(palette.text_primary),
                        icons::lucide(IconKind::X, palette.text_muted, 10.0),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding([4, 8])
                .style(badge_button_style(palette, palette.focus_accent))
                .on_press(Message::RemoveTargetFromRule(
                    rule.id.clone(),
                    RuleKind::App,
                    app_name.clone(),
                )),
            );
        }
        chips.wrap().into()
    };

    let io_row = row![
        button(
            row![
                icons::lucide(IconKind::Upload, palette.text_muted, 11.0),
                text(s.btn_import).size(11).font(FONT_UI_MEDIUM),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 8])
        .style(outline_button_style(palette, false))
        .on_press(Message::ImportTargetsToRule(rule.id.clone())),
        button(
            row![
                icons::lucide(IconKind::Download, palette.text_muted, 11.0),
                text(s.btn_export).size(11).font(FONT_UI_MEDIUM),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 8])
        .style(outline_button_style(palette, false))
        .on_press(Message::ExportRuleTargets(rule.id.clone())),
        Space::with_width(Length::Fill),
        button(
            row![
                icons::lucide(IconKind::RefreshCw, palette.text_muted, 11.0),
                text(if app.refreshing_open_windows {
                    s.open_apps_searching
                } else {
                    s.rule_open_radar_btn
                })
                .size(11)
                .font(FONT_UI_MEDIUM),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 8])
        .style(outline_button_style(palette, false))
        .on_press(Message::RefreshOpenWindows),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut drawer_col = column![categories_section, hairline(palette)].spacing(8);

    drawer_col = drawer_col.push(
        text(s.rule_manual_targets_label)
            .size(11)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_muted),
    );
    drawer_col = drawer_col.push(add_bar);

    if rule.domains.len() > DOMAIN_FILTER_THRESHOLD {
        drawer_col = drawer_col.push(
            text_input(s.rule_search_placeholder, &app.rule_domain_filter)
                .on_input(Message::RuleDomainFilterChanged)
                .font(FONT_UI)
                .padding([5, 10])
                .size(12)
                .style(shadcn_input_style(palette)),
        );
    }

    drawer_col = drawer_col.push(chips_area);

    if filtered.total_matching > DOMAIN_PAGE_LIMIT {
        drawer_col = drawer_col.push(
            row![
                text(fmt_domains_showing_of(
                    lang,
                    filtered.visible.len(),
                    filtered.total_matching
                ))
                .size(11)
                .font(FONT_UI)
                .color(palette.text_muted)
                .width(Length::Fill),
                button(
                    text(if app.rule_show_all_domains {
                        s.rule_show_less
                    } else {
                        s.rule_show_all
                    })
                    .size(11)
                    .font(FONT_UI_MEDIUM),
                )
                .padding([3, 9])
                .style(outline_button_style(palette, app.rule_show_all_domains))
                .on_press(Message::ToggleRuleShowAllDomains),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    drawer_col = drawer_col.push(io_row);

    // 3. Excepciones por regla (si tiene categorías vinculadas o ya tiene excepciones)
    if !rule.preset_ids.is_empty()
        || !rule.excluded_domains.is_empty()
        || !rule.excluded_apps.is_empty()
    {
        let ex_kind_toggle = container(
            row![
                button(text(s.add_web).size(11).font(FONT_UI_MEDIUM))
                    .padding([4, 8])
                    .style(segmented_pill_style(
                        palette,
                        app.rule_exception_kind == RuleKind::Domain,
                    ))
                    .on_press(Message::RuleExceptionKindChanged(RuleKind::Domain)),
                button(text(s.add_app).size(11).font(FONT_UI_MEDIUM))
                    .padding([4, 8])
                    .style(segmented_pill_style(
                        palette,
                        app.rule_exception_kind == RuleKind::App,
                    ))
                    .on_press(Message::RuleExceptionKindChanged(RuleKind::App)),
            ]
            .spacing(2),
        )
        .padding(2)
        .style(capsule_style(palette, 7.0));

        let ex_add_bar = row![
            ex_kind_toggle,
            text_input(
                if app.rule_exception_kind == RuleKind::Domain {
                    s.rule_exception_placeholder
                } else {
                    s.add_app_placeholder
                },
                &app.rule_exception_input,
            )
            .on_input(Message::RuleExceptionInputChanged)
            .on_submit(Message::AddExceptionToRule(rule.id.clone()))
            .font(FONT_UI)
            .padding([6, 10])
            .size(12)
            .style(shadcn_input_style(palette)),
            button(
                container(icons::lucide(IconKind::Plus, palette.accent_fg, 13.0))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fixed(28.0))
            .height(Length::Fixed(28.0))
            .padding(0)
            .style(primary_button_style(palette, 7.0, None))
            .on_press(Message::AddExceptionToRule(rule.id.clone())),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let ex_chips: Element<'a, Message> =
            if rule.excluded_domains.is_empty() && rule.excluded_apps.is_empty() {
                text(s.rule_exceptions_empty)
                    .size(12)
                    .font(FONT_UI)
                    .color(palette.text_muted)
                    .into()
            } else {
                let mut ex_row = row![].spacing(6).align_y(Alignment::Center);
                for dom in &rule.excluded_domains {
                    ex_row = ex_row.push(
                        button(
                            row![
                                text(s.kind_web_badge)
                                    .size(10)
                                    .font(FONT_UI_SEMIBOLD)
                                    .color(palette.text_muted),
                                text(dom.as_str())
                                    .size(12)
                                    .font(FONT_UI_MEDIUM)
                                    .color(palette.text_primary),
                                icons::lucide(IconKind::X, palette.text_muted, 10.0),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        )
                        .padding([4, 8])
                        .style(badge_button_style(palette, STRICT_WARNING_AMBER))
                        .on_press(Message::RemoveExceptionFromRule(
                            rule.id.clone(),
                            RuleKind::Domain,
                            dom.clone(),
                        )),
                    );
                }
                for app_name in &rule.excluded_apps {
                    ex_row = ex_row.push(
                        button(
                            row![
                                text(s.kind_app_badge)
                                    .size(10)
                                    .font(FONT_UI_SEMIBOLD)
                                    .color(palette.text_muted),
                                text(app_name.as_str())
                                    .size(12)
                                    .font(FONT_UI_MEDIUM)
                                    .color(palette.text_primary),
                                icons::lucide(IconKind::X, palette.text_muted, 10.0),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        )
                        .padding([4, 8])
                        .style(badge_button_style(palette, STRICT_WARNING_AMBER))
                        .on_press(Message::RemoveExceptionFromRule(
                            rule.id.clone(),
                            RuleKind::App,
                            app_name.clone(),
                        )),
                    );
                }
                ex_row.wrap().into()
            };

        drawer_col = drawer_col.push(hairline(palette)).push(
            column![
                text(s.rule_exceptions_title)
                    .size(11)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_muted),
                text(s.rule_exceptions_helper)
                    .size(11)
                    .font(FONT_UI)
                    .color(palette.text_muted),
                ex_add_bar,
                ex_chips,
            ]
            .spacing(6),
        );
    }

    if !app.open_windows.is_empty() {
        let resolved_radar = resolve_rule_targets(rule);
        let mut radar_items = column![].spacing(4);
        for open_app in app.open_windows.iter().take(8) {
            let norm_app = hyperlock_core::normalize_app_target(&open_app.app_name);
            let already_added = norm_app
                .as_deref()
                .map(|norm| {
                    resolved_radar
                        .apps
                        .iter()
                        .any(|a| hyperlock_core::normalize_app_target(a).as_deref() == Some(norm))
                })
                .unwrap_or(false);
            let action_btn: Element<'a, Message> = if already_added {
                text(s.open_apps_in_list)
                    .size(11)
                    .font(FONT_UI)
                    .color(palette.text_muted)
                    .into()
            } else {
                button(text(s.btn_block).size(11).font(FONT_UI_SEMIBOLD))
                    .padding([3, 8])
                    .style(outline_button_style(palette, false))
                    .on_press(Message::AddSingleAppToRule(
                        rule.id.clone(),
                        open_app.app_name.clone(),
                    ))
                    .into()
            };
            radar_items = radar_items.push(
                row![
                    text(open_app.app_name.as_str())
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary),
                    text(truncate_chars(&open_app.window_title, 28))
                        .size(11)
                        .font(FONT_UI)
                        .color(palette.text_muted)
                        .width(Length::Fill),
                    action_btn,
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
        drawer_col = drawer_col.push(hairline(palette)).push(radar_items);
    }

    container(drawer_col).padding([10, 12]).into()
}

fn preset_chip_with_tooltip<'a>(
    preset: &'static BlockingPreset,
    selected: bool,
    lang: Lang,
    palette: ThemePalette,
    on_press: Message,
) -> Element<'a, Message> {
    let (label, desc) = match lang {
        Lang::Es => (preset.name_es, preset.description_es),
        Lang::En => (preset.name_en, preset.description_en),
    };
    let icon = if selected {
        IconKind::Check
    } else {
        IconKind::Plus
    };
    let chip = button(
        row![
            icons::lucide(
                icon,
                if selected {
                    palette.break_accent
                } else {
                    palette.text_muted
                },
                10.0,
            ),
            text(format!("{label} · {}", preset.domains.len()))
                .size(11)
                .font(if selected {
                    FONT_UI_SEMIBOLD
                } else {
                    FONT_UI_MEDIUM
                }),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(outline_button_style(palette, selected))
    .on_press(on_press);

    tooltip(
        chip,
        container(
            text(desc)
                .size(11)
                .font(FONT_UI)
                .color(palette.text_primary),
        )
        .padding([5, 8])
        .style(tooltip_box_style(palette)),
        tooltip::Position::Top,
    )
    .gap(6)
    .into()
}

fn rule_editor_card<'a>(
    editor: &'a RuleEditorDraft,
    lang: Lang,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let s = strings(lang);
    let is_editing = editor.editing_rule_id.is_some();
    let title = if is_editing {
        s.editor_title_edit
    } else {
        s.editor_title_new
    };

    let header = row![
        text(title)
            .size(13)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_primary)
            .width(Length::Fill),
        button(icons::lucide(IconKind::X, palette.text_muted, 13.0))
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .padding(5)
            .style(header_icon_button_style(palette, false))
            .on_press(Message::CloseRuleEditor),
    ]
    .align_y(Alignment::Center);

    let mut body = column![].spacing(10);

    {
        let mut preset_chips = row![].spacing(6);
        for preset in all_presets() {
            let selected = editor
                .preset_ids
                .iter()
                .any(|id| id.eq_ignore_ascii_case(preset.id));
            preset_chips = preset_chips.push(preset_chip_with_tooltip(
                preset,
                selected,
                lang,
                palette,
                Message::EditorTogglePreset(preset.id),
            ));
        }
        let mut templates_col = column![
            text(s.editor_lbl_templates)
                .size(11)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_muted),
            preset_chips.wrap(),
        ]
        .spacing(6);

        if !editor.preset_ids.is_empty() {
            let mut preview_domains = std::collections::BTreeSet::new();
            let mut preview_apps = std::collections::BTreeSet::new();
            for id in &editor.preset_ids {
                if let Some(p) = find_preset(id) {
                    preview_domains.extend(p.domains.iter().copied());
                    preview_apps.extend(p.apps.iter().copied());
                }
            }
            templates_col = templates_col.push(
                text(fmt_preset_summary_line(
                    lang,
                    editor.preset_ids.len(),
                    preview_domains.len(),
                    preview_apps.len(),
                ))
                .size(11)
                .font(FONT_UI_MEDIUM)
                .color(palette.break_accent),
            );
        }
        body = body.push(templates_col);
    }

    let name_row = column![
        text(s.editor_lbl_name)
            .size(11)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_muted),
        text_input(s.editor_name_placeholder, &editor.name)
            .on_input(Message::EditorNameChanged)
            .font(FONT_UI)
            .padding([6, 10])
            .size(12)
            .style(shadcn_input_style(palette)),
    ]
    .spacing(4);

    let mut mode_pills = row![].spacing(2);
    for mk in RuleModeKind::ALL {
        mode_pills = mode_pills.push(
            button(
                container(
                    text(rule_mode_kind_label(mk, s))
                        .size(11)
                        .font(FONT_UI_MEDIUM),
                )
                .width(Length::Fill)
                .align_x(Horizontal::Center),
            )
            .width(Length::Fill)
            .padding([5, 6])
            .style(segmented_pill_style(palette, editor.mode_kind == mk))
            .on_press(Message::EditorModeChanged(mk)),
        );
    }
    let mode_row = column![
        text(s.editor_lbl_mode)
            .size(11)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_muted),
        container(mode_pills)
            .width(Length::Fill)
            .padding(2)
            .style(capsule_style(palette, 8.0)),
    ]
    .spacing(4);

    let mut lock_pills = row![].spacing(2);
    for lvl in [LockLevel::Level1, LockLevel::Level2, LockLevel::Level3] {
        lock_pills = lock_pills.push(
            button(
                container(
                    text(lock_level_short(lvl, s))
                        .size(11)
                        .font(FONT_MONO_SEMIBOLD),
                )
                .width(Length::Fill)
                .align_x(Horizontal::Center),
            )
            .width(Length::Fill)
            .padding([5, 6])
            .style(segmented_pill_style(palette, editor.lock_level == lvl))
            .on_press(Message::EditorLockLevelChanged(lvl)),
        );
    }
    let lock_row = column![
        text(s.editor_lbl_lock_level)
            .size(11)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_muted),
        container(lock_pills)
            .width(Length::Fill)
            .padding(2)
            .style(capsule_style(palette, 8.0)),
    ]
    .spacing(4);

    body = body.push(name_row).push(mode_row).push(lock_row);

    match editor.mode_kind {
        RuleModeKind::DuringFocus => {
            body = body.push(
                row![
                    column![
                        text(s.editor_lbl_focus_include_breaks)
                            .size(12)
                            .font(FONT_UI_MEDIUM)
                            .color(palette.text_primary),
                        text(s.editor_hint_focus_include_breaks)
                            .size(10)
                            .font(FONT_UI)
                            .color(palette.text_muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    minimal_switch(
                        editor.include_breaks,
                        Message::EditorFocusIncludeBreaksToggled(!editor.include_breaks),
                        palette,
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        RuleModeKind::Always => {}
        RuleModeKind::Detox => {
            let presets = row![
                detox_preset_btn(s.editor_detox_1d, 24, &editor.detox_hours_input, palette),
                detox_preset_btn(s.editor_detox_3d, 72, &editor.detox_hours_input, palette),
                detox_preset_btn(s.editor_detox_7d, 168, &editor.detox_hours_input, palette),
                detox_preset_btn(s.editor_detox_30d, 720, &editor.detox_hours_input, palette),
            ]
            .spacing(6);
            body = body.push(
                column![
                    text(s.editor_lbl_detox_hours)
                        .size(11)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_muted),
                    row![
                        text_input("24", &editor.detox_hours_input)
                            .on_input(Message::EditorDetoxHoursChanged)
                            .font(FONT_MONO_SEMIBOLD)
                            .padding([6, 10])
                            .size(12)
                            .width(Length::Fixed(96.0))
                            .style(shadcn_input_style(palette)),
                        presets,
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(4),
            );
        }
        RuleModeKind::Quota => {
            let source_toggle = container(
                row![
                    button(
                        container(text(s.editor_quota_daily).size(11).font(FONT_UI_MEDIUM))
                            .width(Length::Fill)
                            .align_x(Horizontal::Center),
                    )
                    .width(Length::Fill)
                    .padding([5, 6])
                    .style(segmented_pill_style(
                        palette,
                        editor.quota_source_kind == EditorQuotaSourceKind::DailyFixed,
                    ))
                    .on_press(Message::EditorQuotaSourceChanged(
                        EditorQuotaSourceKind::DailyFixed
                    )),
                    button(
                        container(text(s.editor_quota_earned).size(11).font(FONT_UI_MEDIUM))
                            .width(Length::Fill)
                            .align_x(Horizontal::Center),
                    )
                    .width(Length::Fill)
                    .padding([5, 6])
                    .style(segmented_pill_style(
                        palette,
                        editor.quota_source_kind == EditorQuotaSourceKind::EarnedByFocus,
                    ))
                    .on_press(Message::EditorQuotaSourceChanged(
                        EditorQuotaSourceKind::EarnedByFocus
                    )),
                ]
                .spacing(2),
            )
            .width(Length::Fill)
            .padding(2)
            .style(capsule_style(palette, 8.0));

            let mut quota_fields = column![
                text(s.editor_lbl_quota_source)
                    .size(11)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_muted),
                source_toggle,
            ]
            .spacing(6);

            match editor.quota_source_kind {
                EditorQuotaSourceKind::DailyFixed => {
                    quota_fields = quota_fields.push(
                        row![
                            labeled_num_input(
                                s.editor_lbl_daily_mins,
                                &editor.quota_daily_mins_input,
                                Message::EditorQuotaDailyMinsChanged,
                                palette,
                            ),
                            labeled_num_input(
                                s.editor_lbl_pass_mins,
                                &editor.quota_pass_mins_input,
                                Message::EditorQuotaPassMinsChanged,
                                palette,
                            ),
                            labeled_num_input(
                                s.editor_lbl_reset_hour,
                                &editor.quota_reset_hour_input,
                                Message::EditorQuotaResetHourChanged,
                                palette,
                            ),
                        ]
                        .spacing(8),
                    );
                }
                EditorQuotaSourceKind::EarnedByFocus => {
                    quota_fields = quota_fields
                        .push(
                            row![
                                labeled_num_input(
                                    s.editor_lbl_pomodoros,
                                    &editor.quota_pomodoros_input,
                                    Message::EditorQuotaPomodorosChanged,
                                    palette,
                                ),
                                labeled_num_input(
                                    s.editor_lbl_reward_mins,
                                    &editor.quota_reward_mins_input,
                                    Message::EditorQuotaRewardMinsChanged,
                                    palette,
                                ),
                                labeled_num_input(
                                    s.editor_lbl_daily_cap,
                                    &editor.quota_daily_cap_input,
                                    Message::EditorQuotaCapMinsChanged,
                                    palette,
                                ),
                            ]
                            .spacing(8),
                        )
                        .push(
                            row![
                                labeled_num_input(
                                    s.editor_lbl_pass_mins,
                                    &editor.quota_pass_mins_input,
                                    Message::EditorQuotaPassMinsChanged,
                                    palette,
                                ),
                                labeled_num_input(
                                    s.editor_lbl_reset_hour,
                                    &editor.quota_reset_hour_input,
                                    Message::EditorQuotaResetHourChanged,
                                    palette,
                                ),
                            ]
                            .spacing(8),
                        );
                }
            }

            quota_fields = quota_fields.push(
                row![
                    text(s.editor_lbl_allow_breaks)
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary)
                        .width(Length::Fill),
                    minimal_switch(
                        editor.quota_allow_during_breaks,
                        Message::EditorQuotaAllowBreaksToggled(!editor.quota_allow_during_breaks),
                        palette,
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
            body = body.push(quota_fields);
        }
    }

    if !is_editing {
        body = body.push(
            row![
                column![
                    text(s.editor_lbl_initial_domains)
                        .size(11)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_muted),
                    text_input(s.add_web_placeholder, &editor.initial_domains_input)
                        .on_input(Message::EditorInitialDomainsChanged)
                        .font(FONT_UI)
                        .padding([6, 10])
                        .size(12)
                        .style(shadcn_input_style(palette)),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    text(s.editor_lbl_initial_apps)
                        .size(11)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_muted),
                    text_input(s.add_app_placeholder, &editor.initial_apps_input)
                        .on_input(Message::EditorInitialAppsChanged)
                        .font(FONT_UI)
                        .padding([6, 10])
                        .size(12)
                        .style(shadcn_input_style(palette)),
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .spacing(8),
        );
    }

    if let Some(err) = &editor.validation_error {
        body = body.push(
            text(err.as_str())
                .size(11)
                .font(FONT_UI_MEDIUM)
                .color(STRICT_WARNING_AMBER),
        );
    }

    let footer_btns = row![
        Space::with_width(Length::Fill),
        button(text(s.editor_btn_cancel).size(12).font(FONT_UI_MEDIUM))
            .padding([6, 12])
            .style(outline_button_style(palette, false))
            .on_press(Message::CloseRuleEditor),
        button(
            text(if is_editing {
                s.editor_btn_save
            } else {
                s.editor_btn_create
            })
            .size(12)
            .font(FONT_UI_SEMIBOLD),
        )
        .padding([6, 14])
        .style(neutral_primary_button_style(palette, 8.0))
        .on_press(Message::SaveRuleEditor),
    ]
    .spacing(8);

    container(column![
        container(header).padding([9, 12]),
        hairline(palette),
        container(column![body, footer_btns].spacing(12)).padding([10, 12]),
    ])
    .width(Length::Fill)
    .style(shadcn_card_style(palette, 10.0))
    .into()
}

fn detox_preset_btn<'a>(
    label: &'static str,
    hours: u32,
    current_val: &str,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let active = current_val.trim().parse::<u32>().ok() == Some(hours);
    button(text(label).size(11).font(FONT_UI_MEDIUM))
        .padding([4, 8])
        .style(outline_button_style(palette, active))
        .on_press(Message::EditorDetoxPreset(hours))
        .into()
}

fn labeled_num_input<'a, F>(
    label: &'static str,
    value: &'a str,
    on_input: F,
    palette: ThemePalette,
) -> Element<'a, Message>
where
    F: Fn(String) -> Message + 'static,
{
    column![
        text(label).size(11).font(FONT_UI).color(palette.text_muted),
        text_input("", value)
            .on_input(on_input)
            .font(FONT_MONO_SEMIBOLD)
            .padding([6, 8])
            .size(12)
            .style(shadcn_input_style(palette)),
    ]
    .spacing(3)
    .width(Length::Fill)
    .into()
}

fn l3_allowlist_card<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    let lang = app.lang();
    let s = strings(lang);
    let now_utc = chrono::Utc::now().timestamp();
    let kind_toggle = container(
        row![
            button(text(s.add_web).size(11).font(FONT_UI_MEDIUM))
                .padding([4, 8])
                .style(segmented_pill_style(
                    palette,
                    app.new_rule_kind == RuleKind::Domain,
                ))
                .on_press(Message::NewRuleKindChanged(RuleKind::Domain)),
            button(text(s.add_app).size(11).font(FONT_UI_MEDIUM))
                .padding([4, 8])
                .style(segmented_pill_style(
                    palette,
                    app.new_rule_kind == RuleKind::App,
                ))
                .on_press(Message::NewRuleKindChanged(RuleKind::App)),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(capsule_style(palette, 7.0));

    let add_bar = row![
        kind_toggle,
        text_input(
            if app.new_rule_kind == RuleKind::Domain {
                s.add_web_placeholder
            } else {
                s.add_app_placeholder
            },
            &app.new_rule_pattern,
        )
        .on_input(Message::NewRulePatternChanged)
        .on_submit(Message::AddRule)
        .font(FONT_UI)
        .padding([6, 10])
        .size(12)
        .style(shadcn_input_style(palette)),
        button(
            container(icons::lucide(IconKind::Plus, palette.accent_fg, 13.0))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(28.0))
        .height(Length::Fixed(28.0))
        .padding(0)
        .style(primary_button_style(palette, 7.0, None))
        .on_press(Message::AddRule),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let allowed: Vec<_> = app
        .rules
        .iter()
        .filter(|r| r.mode == RuleMode::Allowlist)
        .collect();

    let badges_area: Element<'a, Message> = if allowed.is_empty() {
        text(s.rules_empty)
            .size(12)
            .font(FONT_UI)
            .color(palette.text_muted)
            .into()
    } else {
        let mut badges = row![].spacing(6).align_y(Alignment::Center);
        for rule in allowed {
            let kind_prefix = match rule.kind {
                RuleKind::Domain => s.kind_web_badge,
                RuleKind::App => s.kind_app_badge,
            };
            let pat = rule.pattern.clone();
            let chip = button(
                row![
                    text(kind_prefix)
                        .size(10)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_muted),
                    text(rule.pattern.as_str())
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary),
                    icons::lucide(IconKind::X, palette.text_muted, 10.0),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding([4, 8])
            .style(badge_button_style(palette, palette.break_accent))
            .on_press(Message::DeleteRule(pat));

            let conflicts = find_allowlist_conflicts(
                rule.kind,
                &rule.pattern,
                &app.config.block_rules,
                now_utc,
            );
            if conflicts.is_empty() {
                badges = badges.push(chip);
            } else {
                let conflict_label = fmt_allowlist_item_conflict_badge(lang, &conflicts);
                let conflict_pill = tooltip(
                    container(
                        row![
                            icons::lucide(IconKind::ShieldAlert, STRICT_WARNING_AMBER, 10.0),
                            text(conflict_label)
                                .size(10)
                                .font(FONT_UI_MEDIUM)
                                .color(STRICT_WARNING_AMBER),
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center),
                    )
                    .padding([3, 7])
                    .style(capsule_style(palette, 6.0)),
                    container(
                        text(s.allowlist_conflict_tooltip)
                            .size(11)
                            .font(FONT_UI)
                            .color(palette.text_primary),
                    )
                    .padding([5, 8])
                    .style(tooltip_box_style(palette)),
                    tooltip::Position::Top,
                )
                .gap(6);

                badges = badges.push(
                    row![chip, conflict_pill]
                        .spacing(4)
                        .align_y(Alignment::Center),
                );
            }
        }
        badges.wrap().into()
    };

    let mut body_col = column![add_bar].spacing(8);

    if let Some(notice) = &app.allowlist_conflict_notice {
        body_col = body_col.push(
            container(
                row![
                    icons::lucide(IconKind::ShieldAlert, STRICT_WARNING_AMBER, 13.0),
                    text(notice.as_str())
                        .size(11)
                        .font(FONT_UI_MEDIUM)
                        .color(STRICT_WARNING_AMBER)
                        .width(Length::Fill),
                    button(icons::lucide(IconKind::X, palette.text_muted, 11.0))
                        .padding([2, 4])
                        .style(ghost_button_style(palette))
                        .on_press(Message::DismissAllowlistNotice),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 10])
            .style(capsule_style(palette, 7.0)),
        );
    }

    body_col = body_col.push(badges_area);

    container(column![
        container(
            column![
                text(s.allowlist_card_title)
                    .size(13)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_primary),
                text(s.allowlist_card_desc)
                    .size(11)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            ]
            .spacing(2),
        )
        .padding([9, 12]),
        hairline(palette),
        container(body_col).padding([10, 12]),
    ])
    .width(Length::Fill)
    .style(shadcn_card_style(palette, 10.0))
    .into()
}

fn ratchet_modal_overlay<'a>(
    modal: &'a RatchetModalState,
    lang: Lang,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let s = strings(lang);

    let (title, body_el, footer_el): (&'static str, Element<'a, Message>, Element<'a, Message>) =
        match &modal.kind {
            RatchetModalKind::ConfirmL1 => (
                s.ratchet_l1_title,
                column![
                    text(modal.rule_name.as_str())
                        .size(13)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_primary),
                    text(s.ratchet_l1_body)
                        .size(12)
                        .font(FONT_UI)
                        .color(palette.text_muted),
                ]
                .spacing(6)
                .into(),
                row![
                    Space::with_width(Length::Fill),
                    button(text(s.editor_btn_cancel).size(12).font(FONT_UI_MEDIUM))
                        .padding([6, 12])
                        .style(outline_button_style(palette, false))
                        .on_press(Message::RatchetDismiss),
                    button(text(s.ratchet_l1_confirm).size(12).font(FONT_UI_SEMIBOLD))
                        .padding([6, 14])
                        .style(neutral_primary_button_style(palette, 8.0))
                        .on_press(Message::RatchetConfirm),
                ]
                .spacing(8)
                .into(),
            ),
            RatchetModalKind::FrictionL2 {
                wait_secs,
                elapsed_secs,
                phrase_input,
                paste_blocked,
            } => {
                let remaining = wait_secs.saturating_sub(*elapsed_secs);
                let phrase_ok = phrase_input
                    .trim()
                    .eq_ignore_ascii_case(s.ratchet_l2_phrase);
                let can_apply = remaining == 0 && phrase_ok;

                let mut body = column![text(modal.rule_name.as_str())
                    .size(13)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_primary),]
                .spacing(8);

                if remaining > 0 {
                    body = body.push(
                        text(fmt_ratchet_l2_wait(lang, remaining))
                            .size(13)
                            .font(FONT_MONO_SEMIBOLD)
                            .color(STRICT_WARNING_AMBER),
                    );
                }

                body = body.push(
                    text(fmt_ratchet_l2_prompt(lang, s.ratchet_l2_phrase))
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_muted),
                );

                let mut input = text_input(s.ratchet_l2_placeholder, phrase_input)
                    .on_input(Message::RatchetPhraseChanged)
                    .on_paste(|_| Message::RatchetPasteBlocked)
                    .font(FONT_UI)
                    .padding([8, 10])
                    .size(12)
                    .style(shadcn_input_style(palette));
                if can_apply {
                    input = input.on_submit(Message::RatchetConfirm);
                }
                body = body.push(input);

                if *paste_blocked {
                    body = body.push(
                        text(s.ratchet_l2_paste_blocked)
                            .size(11)
                            .font(FONT_UI_MEDIUM)
                            .color(STRICT_WARNING_AMBER),
                    );
                }

                let apply_btn: Element<'a, Message> = if can_apply {
                    button(text(s.ratchet_l2_confirm).size(12).font(FONT_UI_SEMIBOLD))
                        .padding([6, 14])
                        .style(neutral_primary_button_style(palette, 8.0))
                        .on_press(Message::RatchetConfirm)
                        .into()
                } else {
                    button(text(s.ratchet_l2_confirm).size(12).font(FONT_UI_SEMIBOLD))
                        .padding([6, 14])
                        .style(outline_button_style(palette, false))
                        .into()
                };

                (
                    s.ratchet_l2_title,
                    body.into(),
                    row![
                        Space::with_width(Length::Fill),
                        button(text(s.editor_btn_cancel).size(12).font(FONT_UI_MEDIUM))
                            .padding([6, 12])
                            .style(outline_button_style(palette, false))
                            .on_press(Message::RatchetDismiss),
                        apply_btn,
                    ]
                    .spacing(8)
                    .into(),
                )
            }
            RatchetModalKind::CooldownL3Request { .. } => (
                s.ratchet_l3_title,
                column![
                    text(modal.rule_name.as_str())
                        .size(13)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_primary),
                    text(s.ratchet_l3_request_body)
                        .size(12)
                        .font(FONT_UI)
                        .color(palette.text_muted),
                ]
                .spacing(6)
                .into(),
                row![
                    Space::with_width(Length::Fill),
                    button(text(s.ratchet_l3_cancel_btn).size(12).font(FONT_UI_MEDIUM))
                        .padding([6, 12])
                        .style(outline_button_style(palette, false))
                        .on_press(Message::RatchetDismiss),
                    button(
                        text(s.ratchet_l3_request_btn)
                            .size(12)
                            .font(FONT_UI_SEMIBOLD),
                    )
                    .padding([6, 14])
                    .style(neutral_primary_button_style(palette, 8.0))
                    .on_press(Message::RatchetRequestL3Unlock),
                ]
                .spacing(8)
                .into(),
            ),
            RatchetModalKind::CooldownL3Pending { remaining_secs } => {
                let rem_str = format_cooldown_remaining(*remaining_secs, lang);
                (
                    s.ratchet_l3_title,
                    column![
                        text(modal.rule_name.as_str())
                            .size(13)
                            .font(FONT_UI_SEMIBOLD)
                            .color(palette.text_primary),
                        text(fmt_ratchet_l3_pending_body(lang, &rem_str))
                            .size(12)
                            .font(FONT_UI)
                            .color(STRICT_WARNING_AMBER),
                    ]
                    .spacing(6)
                    .into(),
                    row![
                        button(text(s.btn_cancel_l3_unlock).size(12).font(FONT_UI_MEDIUM),)
                            .padding([6, 12])
                            .style(outline_button_style(palette, false))
                            .on_press(Message::RatchetCancelL3Unlock(modal.rule_id.clone())),
                        Space::with_width(Length::Fill),
                        button(
                            text(s.ratchet_l3_cancel_btn)
                                .size(12)
                                .font(FONT_UI_SEMIBOLD)
                        )
                        .padding([6, 14])
                        .style(neutral_primary_button_style(palette, 8.0))
                        .on_press(Message::RatchetDismiss),
                    ]
                    .spacing(8)
                    .into(),
                )
            }
        };

    let dialog = container(column![
        container(
            row![
                icons::lucide(IconKind::ShieldAlert, STRICT_WARNING_AMBER, 15.0),
                text(title)
                    .size(13)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_primary)
                    .width(Length::Fill),
                button(icons::lucide(IconKind::X, palette.text_muted, 13.0))
                    .width(Length::Fixed(24.0))
                    .height(Length::Fixed(24.0))
                    .padding(5)
                    .style(header_icon_button_style(palette, false))
                    .on_press(Message::RatchetDismiss),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([10, 14]),
        hairline(palette),
        container(column![body_el, footer_el].spacing(14)).padding([12, 14]),
    ])
    .width(Length::Fixed(420.0))
    .style(shadcn_card_style(palette, 10.0));

    mouse_area(
        container(dialog)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .style(modal_backdrop_style(palette)),
    )
    .into()
}

fn notice_banner_style(
    palette: ThemePalette,
    accent: Color,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(palette.text_primary),
        background: Some(Background::Color(palette.card_bg)),
        border: Border {
            color: blend_opaque(accent, palette.border, 0.55),
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
    }
}

fn modal_backdrop_style(palette: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: None,
        background: Some(Background::Color(Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: if palette.is_dark { 0.62 } else { 0.36 },
        })),
        border: Border {
            radius: 0.0.into(),
            ..Border::default()
        },
        shadow: Shadow::default(),
    }
}

fn web_blocker_service_card<'a>(
    app: &'a HyperlockApp,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let s = strings(app.lang());
    let (dot_color, status_text): (Color, &'static str) = if cfg!(not(target_os = "windows")) {
        (palette.text_muted, s.svc_non_windows)
    } else {
        match app.service_status {
            ServiceStatus::Active => (palette.break_accent, s.svc_active),
            ServiceStatus::InstalledStopped => (palette.paused_accent, s.svc_stopped),
            ServiceStatus::NotInstalled => (palette.text_muted, s.svc_not_installed),
        }
    };

    let dot = container(Space::new(Length::Fixed(8.0), Length::Fixed(8.0))).style(move |_| {
        container::Style {
            background: Some(Background::Color(dot_color)),
            border: Border {
                radius: 4.0.into(),
                color: Color::TRANSPARENT,
                width: 0.0,
            },
            ..Default::default()
        }
    });

    let mut row_content = row![column![
        text(s.svc_title)
            .size(13)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_primary),
        row![
            dot,
            text(status_text)
                .size(12)
                .font(FONT_UI)
                .color(palette.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(4)
    .width(Length::Fill),]
    .spacing(8)
    .align_y(Alignment::Center);

    if cfg!(target_os = "windows") {
        if app.service_action_in_progress {
            row_content = row_content.push(
                text(s.svc_processing)
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_muted),
            );
        } else if app.service_status == ServiceStatus::Active {
            row_content = row_content.push(
                button(text(s.svc_uninstall).size(12).font(FONT_UI_MEDIUM))
                    .padding([5, 9])
                    .style(ghost_button_style(palette))
                    .on_press(Message::UninstallWebBlockerService),
            );
        } else {
            row_content = row_content.push(
                button(text(s.svc_enable).size(12).font(FONT_UI_SEMIBOLD))
                    .padding([6, 11])
                    .style(primary_button_style(palette, 6.0, None))
                    .on_press(Message::InstallWebBlockerService),
            );
        }
    }

    container(row_content)
        .width(Length::Fill)
        .padding([10, 12])
        .style(shadcn_card_style(palette, 10.0))
        .into()
}

// -----------------------------------------------------------------------------
// Tab 3: Apariencia (Idioma, Temas, Colores de estado y Posición)
// -----------------------------------------------------------------------------

fn appearance_tab<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    let lang = app.lang();
    let s = strings(lang);

    let language_row = row![
        text(s.lbl_language)
            .size(13)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary)
            .width(Length::Fill),
        container(
            row![
                language_option(
                    s.lang_system,
                    LanguagePreference::System,
                    app.config.language,
                    palette,
                ),
                language_option(
                    s.lang_es,
                    LanguagePreference::Es,
                    app.config.language,
                    palette,
                ),
                language_option(
                    s.lang_en,
                    LanguagePreference::En,
                    app.config.language,
                    palette,
                ),
            ]
            .spacing(2),
        )
        .padding(2)
        .style(capsule_style(palette, 8.0)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let active_family = app.config.theme.family();
    let active_mode = app.config.effective_theme_mode();

    let mode_row = row![
        text(s.lbl_theme_mode)
            .size(13)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary)
            .width(Length::Fill),
        container(
            row![
                theme_mode_option(s.theme_system, ThemeMode::System, active_mode, palette),
                theme_mode_option(s.theme_light, ThemeMode::Light, active_mode, palette),
                theme_mode_option(s.theme_dark, ThemeMode::Dark, active_mode, palette),
            ]
            .spacing(2),
        )
        .padding(2)
        .style(capsule_style(palette, 8.0)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let swatches_card = container(
        column![
            container(language_row).padding([10, 12]),
            hairline(palette),
            container(mode_row).padding([10, 12]),
            hairline(palette),
            container(
                column![
                    text(s.lbl_theme)
                        .size(13)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary),
                    row![
                        theme_family_swatch(
                            s.theme_neutral,
                            ThemeFamily::Neutral,
                            active_family,
                            active_mode,
                            palette,
                        ),
                        theme_family_swatch(
                            s.theme_paper,
                            ThemeFamily::Paper,
                            active_family,
                            active_mode,
                            palette,
                        ),
                        theme_family_swatch(
                            s.theme_nord,
                            ThemeFamily::Nord,
                            active_family,
                            active_mode,
                            palette,
                        ),
                        theme_family_swatch(
                            s.theme_midnight,
                            ThemeFamily::Midnight,
                            active_family,
                            active_mode,
                            palette,
                        ),
                    ]
                    .spacing(8),
                ]
                .spacing(8),
            )
            .padding([12, 12]),
        ]
        .spacing(0),
    )
    .width(Length::Fill)
    .style(shadcn_card_style(palette, 10.0));

    let always_on_top_row = container(
        row![
            column![
                text(s.lbl_always_on_top)
                    .size(13)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                text(s.desc_always_on_top)
                    .size(12)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            minimal_switch(
                app.config.always_on_top_by_default,
                Message::ConfigToggleAlwaysOnTopByDefault,
                palette,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([10, 12]);

    let active_anchor = match app.config.bubble_placement {
        BubblePlacement::Anchor(anchor) => Some(anchor),
        BubblePlacement::Free { .. } => None,
    };

    let anchor_status_widget: Element<'_, Message> = if let Some(anchor) = active_anchor {
        text(anchor_label(anchor, lang))
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_muted)
            .into()
    } else {
        container(
            text(s.anchor_free_position)
                .size(11)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_muted),
        )
        .padding([2, 8])
        .style(move |_| container::Style {
            background: Some(Background::Color(palette.muted_bg)),
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        })
        .into()
    };

    let magnetic_snap_row = container(
        row![
            column![
                text(s.lbl_magnetic_snap)
                    .size(13)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                text(s.desc_magnetic_snap)
                    .size(12)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            minimal_switch(
                app.config.magnetic_snap,
                Message::ConfigToggleMagneticSnap,
                palette,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([10, 12]);

    let transition_animations_row = container(
        row![
            column![
                text(s.lbl_transition_animations)
                    .size(13)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                text(s.desc_transition_animations)
                    .size(12)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            minimal_switch(
                app.config.transition_animations_enabled,
                Message::ConfigToggleTransitionAnimations,
                palette,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([10, 12]);

    let anchor_card = container(column![
        container(
            column![
                row![
                    text(s.lbl_anchor_screen)
                        .size(13)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary),
                    Space::with_width(Length::Fill),
                    anchor_status_widget,
                ]
                .align_y(Alignment::Center),
                column![
                    row![
                        anchor_screen_card(
                            s.anchor_short_tl,
                            BubbleAnchor::TopLeft,
                            active_anchor,
                            palette,
                        ),
                        anchor_screen_card(
                            s.anchor_short_tc,
                            BubbleAnchor::TopCenter,
                            active_anchor,
                            palette,
                        ),
                        anchor_screen_card(
                            s.anchor_short_tr,
                            BubbleAnchor::TopRight,
                            active_anchor,
                            palette,
                        ),
                    ]
                    .spacing(8),
                    row![
                        anchor_screen_card(
                            s.anchor_short_bl,
                            BubbleAnchor::BottomLeft,
                            active_anchor,
                            palette,
                        ),
                        anchor_screen_card(
                            s.anchor_short_bc,
                            BubbleAnchor::BottomCenter,
                            active_anchor,
                            palette,
                        ),
                        anchor_screen_card(
                            s.anchor_short_br,
                            BubbleAnchor::BottomRight,
                            active_anchor,
                            palette,
                        ),
                    ]
                    .spacing(8),
                ]
                .spacing(8),
            ]
            .spacing(10),
        )
        .padding([12, 12]),
        hairline(palette),
        magnetic_snap_row,
        hairline(palette),
        always_on_top_row,
        hairline(palette),
        transition_animations_row,
    ])
    .width(Length::Fill)
    .style(shadcn_card_style(palette, 10.0));

    let mut state_color_block = column![
        container(
            text(s.lbl_state_colors)
                .size(13)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary),
        )
        .padding([10, 12]),
        hairline(palette),
        state_palette_row(
            s.pal_standard,
            s.pal_standard_desc,
            StatePalette::Standard,
            app,
            palette,
        ),
        hairline(palette),
        state_palette_row(
            s.pal_heatmap,
            s.pal_heatmap_desc,
            StatePalette::Heatmap,
            app,
            palette,
        ),
        hairline(palette),
        state_palette_row(
            s.pal_mono,
            s.pal_mono_desc,
            StatePalette::Monochrome,
            app,
            palette,
        ),
        hairline(palette),
        state_palette_row(
            s.pal_custom,
            s.pal_custom_desc,
            StatePalette::Custom,
            app,
            palette,
        ),
    ];

    if app.config.state_palette == StatePalette::Custom {
        let custom_rows = column![
            custom_color_row(
                s.slot_focus,
                StateColorSlot::Focus,
                &app.config.custom_state_colors.focus,
                rgb8(59, 130, 246),
                palette,
            ),
            custom_color_row(
                s.slot_short_break,
                StateColorSlot::Break,
                &app.config.custom_state_colors.break_color,
                rgb8(16, 185, 129),
                palette,
            ),
            custom_color_row(
                s.slot_long_break,
                StateColorSlot::Flow,
                &app.config.custom_state_colors.flow,
                rgb8(139, 92, 246),
                palette,
            ),
            custom_color_row(
                s.slot_flow,
                StateColorSlot::Paused,
                &app.config.custom_state_colors.paused,
                rgb8(217, 119, 6),
                palette,
            ),
        ]
        .spacing(8);
        state_color_block = state_color_block
            .push(hairline(palette))
            .push(container(custom_rows).padding([10, 12]));
    }

    let state_colors_card = container(state_color_block)
        .width(Length::Fill)
        .style(shadcn_card_style(palette, 10.0));

    column![
        column![
            section_heading(s.sec_lang_theme, palette),
            column![swatches_card, state_colors_card].spacing(10),
        ]
        .spacing(8),
        column![section_heading(s.sec_window, palette), anchor_card].spacing(8),
    ]
    .spacing(16)
    .into()
}

fn language_option<'a>(
    label: &'static str,
    pref: LanguagePreference,
    active: LanguagePreference,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = pref == active;
    button(
        text(label)
            .size(12)
            .font(if selected {
                FONT_UI_SEMIBOLD
            } else {
                FONT_UI_MEDIUM
            })
            .color(if selected {
                palette.text_primary
            } else {
                palette.text_muted
            }),
    )
    .padding([4, 9])
    .style(segmented_pill_style(palette, selected))
    .on_press(Message::ConfigLanguageChanged(pref))
    .into()
}

fn state_palette_row<'a>(
    label: &'static str,
    description: &'static str,
    choice: StatePalette,
    app: &'a HyperlockApp,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = app.config.state_palette == choice;
    let (c1, c2, c3, c4) =
        resolve_palette_preview_colors(choice, palette.is_dark, &app.config.custom_state_colors);

    let radio = container(
        container(Space::new(Length::Fixed(6.0), Length::Fixed(6.0))).style(move |_| {
            container::Style {
                background: Some(Background::Color(if selected {
                    palette.focus_accent
                } else {
                    Color::TRANSPARENT
                })),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            }
        }),
    )
    .width(Length::Fixed(14.0))
    .height(Length::Fixed(14.0))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_| container::Style {
        background: None,
        border: Border {
            color: if selected {
                palette.focus_accent
            } else {
                palette.border
            },
            width: 1.5,
            radius: 7.0.into(),
        },
        ..Default::default()
    });

    let dots = row![mini_dot(c1), mini_dot(c2), mini_dot(c3), mini_dot(c4)]
        .spacing(5)
        .align_y(Alignment::Center);

    button(
        row![
            radio,
            column![
                text(label)
                    .size(13)
                    .font(if selected {
                        FONT_UI_SEMIBOLD
                    } else {
                        FONT_UI_MEDIUM
                    })
                    .color(palette.text_primary),
                text(description)
                    .size(12)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            dots,
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([10, 12])
    .style(move |_theme, status| {
        let hovered = matches!(status, iced::widget::button::Status::Hovered);
        iced::widget::button::Style {
            background: if selected || hovered {
                Some(Background::Color(palette.muted_bg))
            } else {
                Some(Background::Color(Color::TRANSPARENT))
            },
            text_color: palette.text_primary,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 0.0.into(),
            },
            shadow: Shadow::default(),
        }
    })
    .on_press(Message::ConfigStatePaletteChanged(choice))
    .into()
}

fn mini_dot<'a>(color: Color) -> Element<'a, Message> {
    container(Space::new(Length::Fixed(10.0), Length::Fixed(10.0)))
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 5.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn custom_color_row<'a>(
    label: &'static str,
    slot: StateColorSlot,
    value: &'a str,
    fallback: Color,
    palette: ThemePalette,
) -> Element<'a, Message> {
    const QUICK_SWATCHES: [(&str, (u8, u8, u8)); 6] = [
        ("#0D9488", (13, 148, 136)),
        ("#3B82F6", (59, 130, 246)),
        ("#8B5CF6", (139, 92, 246)),
        ("#EC4899", (236, 72, 153)),
        ("#10B981", (16, 185, 129)),
        ("#F59E0B", (245, 158, 11)),
    ];

    let preview_color = parse_hex_rgb(value)
        .map(|(r, g, b)| rgb8(r, g, b))
        .unwrap_or(fallback);

    let preview_dot =
        container(Space::new(Length::Fixed(14.0), Length::Fixed(14.0))).style(move |_| {
            container::Style {
                background: Some(Background::Color(preview_color)),
                border: Border {
                    color: palette.border,
                    width: 1.0,
                    radius: 7.0.into(),
                },
                ..Default::default()
            }
        });

    let mut swatches = row![].spacing(4).align_y(Alignment::Center);
    for (hex, (r, g, b)) in QUICK_SWATCHES {
        let swatch_color = rgb8(r, g, b);
        let active = value.trim().eq_ignore_ascii_case(hex);
        swatches = swatches.push(
            button(Space::new(Length::Fixed(14.0), Length::Fixed(14.0)))
                .width(Length::Fixed(20.0))
                .height(Length::Fixed(20.0))
                .padding(2)
                .style(move |_theme, _status| button::Style {
                    background: Some(Background::Color(swatch_color)),
                    text_color: Color::TRANSPARENT,
                    border: Border {
                        color: if active {
                            palette.text_primary
                        } else {
                            palette.border
                        },
                        width: 1.5,
                        radius: 10.0.into(),
                    },
                    shadow: Shadow::default(),
                })
                .on_press(Message::ConfigCustomColorChanged(slot, hex.to_string())),
        );
    }

    row![
        preview_dot,
        text(label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary)
            .width(Length::Fixed(68.0)),
        text_input("#RRGGBB", value)
            .on_input(move |s| Message::ConfigCustomColorChanged(slot, s))
            .font(FONT_MONO_SEMIBOLD)
            .size(12)
            .padding([5, 8])
            .width(Length::Fixed(86.0))
            .style(shadcn_input_style(palette)),
        Space::with_width(Length::Fill),
        swatches,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

// -----------------------------------------------------------------------------
// Tab 4: Integraciones / Webhooks
// -----------------------------------------------------------------------------

fn integrations_tab<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    let lang = app.lang();
    let s = strings(lang);
    let wh = &app.config.integrations.webhook;

    let header_row = container(
        row![
            column![
                text(s.wh_title)
                    .size(13)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_primary),
                text(s.wh_desc)
                    .size(12)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            minimal_switch(wh.enabled, Message::ConfigWebhookToggleEnabled, palette),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([10, 12]);

    let url_trimmed = wh.url.trim();
    let url_invalid = !url_trimmed.is_empty() && validate_webhook_url(url_trimmed).is_err();

    let mut url_col = column![
        text(s.wh_url_lbl)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        text_input(s.wh_url_placeholder, &wh.url)
            .on_input(Message::ConfigWebhookUrlChanged)
            .font(FONT_MONO_SEMIBOLD)
            .padding([7, 10])
            .size(12)
            .style(shadcn_input_style(palette)),
    ]
    .spacing(5);

    if url_invalid {
        url_col = url_col.push(
            text(s.wh_url_invalid)
                .size(11)
                .font(FONT_UI)
                .color(palette.friction_accent),
        );
    }

    let token_val = wh.auth_header.as_deref().unwrap_or("");
    let token_col = column![
        text(s.wh_token_lbl)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        text_input(s.wh_token_placeholder, token_val)
            .secure(true)
            .on_input(Message::ConfigWebhookTokenChanged)
            .font(FONT_MONO_SEMIBOLD)
            .padding([7, 10])
            .size(12)
            .style(shadcn_input_style(palette)),
    ]
    .spacing(5);

    let inputs_block = container(column![url_col, token_col].spacing(10)).padding([10, 12]);

    let mut event_pills = row![].spacing(6).align_y(Alignment::Center);
    for ev in HyperlockEvent::ALL {
        let checked = wh.allows_event(ev.as_str());
        let label = event_label(lang, ev);
        let check_fg = contrast_fg(palette.focus_accent);
        let checkbox_box = container(if checked {
            Element::from(icons::lucide(IconKind::Check, check_fg, 10.0))
        } else {
            Element::from(Space::new(Length::Fixed(10.0), Length::Fixed(10.0)))
        })
        .width(Length::Fixed(15.0))
        .height(Length::Fixed(15.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(if checked {
                palette.focus_accent
            } else {
                Color::TRANSPARENT
            })),
            border: Border {
                color: if checked {
                    palette.focus_accent
                } else {
                    palette.border
                },
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        });

        event_pills = event_pills.push(
            button(
                row![
                    checkbox_box,
                    text(label)
                        .size(12)
                        .font(if checked { FONT_UI_MEDIUM } else { FONT_UI }),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([5, 9])
            .style(outline_button_style(palette, checked))
            .on_press(Message::ConfigWebhookToggleEvent(ev)),
        );
    }

    let events_block = container(
        column![
            text(s.wh_events_lbl)
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary),
            event_pills.wrap(),
        ]
        .spacing(8),
    )
    .padding([10, 12]);

    let is_sending = matches!(app.webhook_test_status, WebhookTestStatus::Sending);
    let mut test_btn = button(
        row![
            icons::lucide(IconKind::ExternalLink, palette.text_primary, 12.0),
            text(if is_sending {
                s.wh_testing_btn
            } else {
                s.wh_test_btn
            })
            .size(12)
            .font(FONT_UI_MEDIUM),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([6, 11])
    .style(outline_button_style(palette, false));
    if !is_sending {
        test_btn = test_btn.on_press(Message::SendWebhookTestEvent);
    }

    let feedback_el: Element<'a, Message> = match &app.webhook_test_status {
        WebhookTestStatus::Idle => Space::with_width(Length::Fill).into(),
        WebhookTestStatus::Sending => text(s.wh_testing_btn)
            .size(12)
            .font(FONT_UI)
            .color(palette.text_muted)
            .into(),
        WebhookTestStatus::Success => text(s.wh_test_ok)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.break_accent)
            .into(),
        WebhookTestStatus::Error(err) => text(err.as_str())
            .size(12)
            .font(FONT_UI)
            .color(palette.friction_accent)
            .into(),
    };

    let test_row = container(
        row![test_btn, feedback_el]
            .spacing(10)
            .align_y(Alignment::Center),
    )
    .padding([10, 12]);

    let webhook_card = container(column![
        header_row,
        hairline(palette),
        inputs_block,
        hairline(palette),
        events_block,
        hairline(palette),
        test_row,
    ])
    .width(Length::Fill)
    .style(shadcn_card_style(palette, 10.0));

    let mqtt = &app.config.integrations.mqtt;
    let (state_label, state_color) = match app.mqtt_connection_state {
        MqttConnectionState::Connected => (s.mqtt_state_connected, palette.break_accent),
        MqttConnectionState::Connecting => (s.mqtt_state_connecting, palette.paused_accent),
        MqttConnectionState::Disconnected => (s.mqtt_state_disconnected, palette.text_muted),
    };

    let status_dot = container(Space::new(Length::Fixed(7.0), Length::Fixed(7.0)))
        .width(Length::Fixed(7.0))
        .height(Length::Fixed(7.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(state_color)),
            border: Border {
                color: state_color,
                width: 0.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        });

    let status_pill = container(
        row![
            status_dot,
            text(state_label)
                .size(11)
                .font(FONT_UI_MEDIUM)
                .color(state_color),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(capsule_style(palette, 999.0));

    let mqtt_header_row = container(
        row![
            column![
                text(s.mqtt_title)
                    .size(13)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_primary),
                text(s.mqtt_desc)
                    .size(12)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            status_pill,
            minimal_switch(mqtt.enabled, Message::ConfigMqttToggleEnabled, palette),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([10, 12]);

    let host_invalid = mqtt.enabled && mqtt.host.trim().is_empty();
    let mut host_col = column![
        text(s.mqtt_host_lbl)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        text_input("localhost", &mqtt.host)
            .on_input(Message::ConfigMqttHostChanged)
            .font(FONT_MONO_SEMIBOLD)
            .padding([7, 10])
            .size(12)
            .style(shadcn_input_style(palette)),
    ]
    .spacing(5)
    .width(Length::FillPortion(3));
    if host_invalid {
        host_col = host_col.push(
            text(s.mqtt_host_invalid)
                .size(11)
                .font(FONT_UI)
                .color(palette.friction_accent),
        );
    }

    let port_col = column![
        text(s.mqtt_port_lbl)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        text_input("1883", &app.mqtt_port_input)
            .on_input(Message::ConfigMqttPortChanged)
            .font(FONT_MONO_SEMIBOLD)
            .padding([7, 10])
            .size(12)
            .style(shadcn_input_style(palette)),
    ]
    .spacing(5)
    .width(Length::FillPortion(1));

    let tls_row = row![
        text(s.mqtt_tls_lbl)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        Space::with_width(Length::Fill),
        minimal_switch(mqtt.use_tls, Message::ConfigMqttToggleTls, palette),
    ]
    .align_y(Alignment::Center);

    let mqtt_user_col = column![
        text(s.mqtt_user_lbl)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        text_input("", mqtt.username.as_deref().unwrap_or(""))
            .on_input(Message::ConfigMqttUsernameChanged)
            .font(FONT_MONO_SEMIBOLD)
            .padding([7, 10])
            .size(12)
            .style(shadcn_input_style(palette)),
    ]
    .spacing(5)
    .width(Length::Fill);

    let mqtt_pass_col = column![
        text(s.mqtt_pass_lbl)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        text_input("", mqtt.password.as_deref().unwrap_or(""))
            .secure(true)
            .on_input(Message::ConfigMqttPasswordChanged)
            .font(FONT_MONO_SEMIBOLD)
            .padding([7, 10])
            .size(12)
            .style(shadcn_input_style(palette)),
    ]
    .spacing(5)
    .width(Length::Fill);

    let mqtt_conn_block = container(
        column![
            row![host_col, port_col].spacing(10),
            tls_row,
            row![mqtt_user_col, mqtt_pass_col].spacing(10),
        ]
        .spacing(10),
    )
    .padding([10, 12]);

    let base_topic_col = column![
        text(s.mqtt_base_topic_lbl)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        text_input("hyperlock", &mqtt.base_topic)
            .on_input(Message::ConfigMqttBaseTopicChanged)
            .font(FONT_MONO_SEMIBOLD)
            .padding([7, 10])
            .size(12)
            .style(shadcn_input_style(palette)),
    ]
    .spacing(5)
    .width(Length::Fill);

    let discovery_col = column![
        text(s.mqtt_discovery_lbl)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        text_input("homeassistant", &mqtt.discovery_prefix)
            .on_input(Message::ConfigMqttDiscoveryPrefixChanged)
            .font(FONT_MONO_SEMIBOLD)
            .padding([7, 10])
            .size(12)
            .style(shadcn_input_style(palette)),
    ]
    .spacing(5)
    .width(Length::Fill);

    let device_id_col = column![
        text(s.mqtt_device_id_lbl)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        text_input("hyperlock_pc", &mqtt.device_id)
            .on_input(Message::ConfigMqttDeviceIdChanged)
            .font(FONT_MONO_SEMIBOLD)
            .padding([7, 10])
            .size(12)
            .style(shadcn_input_style(palette)),
    ]
    .spacing(5)
    .width(Length::Fill);

    let topic_preview = format!(
        "{}/{}/{{event,state,availability,command}}",
        mqtt.effective_base_topic(),
        mqtt.effective_device_id()
    );

    let mqtt_topics_block = container(
        column![
            row![base_topic_col, discovery_col, device_id_col].spacing(10),
            text(topic_preview)
                .size(11)
                .font(FONT_MONO_SEMIBOLD)
                .color(palette.text_muted),
        ]
        .spacing(8),
    )
    .padding([10, 12]);

    let mqtt_testing = matches!(app.mqtt_test_status, WebhookTestStatus::Sending);
    let mut mqtt_test_btn = button(
        row![
            icons::lucide(IconKind::ExternalLink, palette.text_primary, 12.0),
            text(if mqtt_testing {
                s.mqtt_testing_btn
            } else {
                s.mqtt_test_btn
            })
            .size(12)
            .font(FONT_UI_MEDIUM),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([6, 11])
    .style(outline_button_style(palette, false));
    if !mqtt_testing {
        mqtt_test_btn = mqtt_test_btn.on_press(Message::TestMqttConnection);
    }

    let mqtt_feedback_el: Element<'a, Message> = match &app.mqtt_test_status {
        WebhookTestStatus::Idle => Space::with_width(Length::Fill).into(),
        WebhookTestStatus::Sending => text(s.mqtt_testing_btn)
            .size(12)
            .font(FONT_UI)
            .color(palette.text_muted)
            .into(),
        WebhookTestStatus::Success => text(s.mqtt_test_ok)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.break_accent)
            .into(),
        WebhookTestStatus::Error(err) => text(err.as_str())
            .size(12)
            .font(FONT_UI)
            .color(palette.friction_accent)
            .into(),
    };

    let mqtt_test_row = container(
        row![mqtt_test_btn, mqtt_feedback_el]
            .spacing(10)
            .align_y(Alignment::Center),
    )
    .padding([10, 12]);

    let mqtt_card = container(column![
        mqtt_header_row,
        hairline(palette),
        mqtt_conn_block,
        hairline(palette),
        mqtt_topics_block,
        hairline(palette),
        mqtt_test_row,
    ])
    .width(Length::Fill)
    .style(shadcn_card_style(palette, 10.0));

    let future_note = container(
        row![
            icons::lucide(IconKind::Plug, palette.text_muted, 13.0),
            text(s.wh_future_note)
                .size(11)
                .font(FONT_UI)
                .color(palette.text_muted),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([9, 12])
    .style(capsule_style(palette, 8.0));

    container(
        column![
            column![
                section_heading(s.sec_integrations, palette),
                column![webhook_card, mqtt_card].spacing(10),
            ]
            .spacing(8),
            future_note,
        ]
        .spacing(12),
    )
    .width(Length::Fill)
    .padding(iced::Padding {
        top: 0.0,
        right: 0.0,
        bottom: 28.0,
        left: 0.0,
    })
    .into()
}

// -----------------------------------------------------------------------------
// Tab 5: Acerca de y Actualizaciones
// -----------------------------------------------------------------------------

fn about_tab<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    const LOGO_RAW: &[u8] = include_bytes!("../../assets/icon.svg");
    const ABOUT_ICON_80_RGBA: &[u8] =
        include_bytes!(concat!(env!("OUT_DIR"), "/about_icon_80.rgba"));
    let lang = app.lang();
    let s = strings(lang);
    let version = env!("CARGO_PKG_VERSION");
    let build_target = format!("{} · {}", std::env::consts::OS, std::env::consts::ARCH);

    let logo_widget: Element<'a, Message> = if LOGO_RAW.starts_with(b"\x89PNG\r\n\x1a\n") {
        image(image::Handle::from_rgba(
            80,
            80,
            ABOUT_ICON_80_RGBA.to_vec(),
        ))
        .filter_method(image::FilterMethod::Linear)
        .width(Length::Fixed(40.0))
        .height(Length::Fixed(40.0))
        .into()
    } else {
        svg(svg::Handle::from_memory(LOGO_RAW))
            .width(Length::Fixed(40.0))
            .height(Length::Fixed(40.0))
            .into()
    };

    let identity_card = container(column![
        container(
            row![
                logo_widget,
                column![
                    row![
                        text("Hyperlock")
                            .size(16)
                            .font(FONT_UI_SEMIBOLD)
                            .color(palette.text_primary),
                        container(
                            text(format!("v{version}"))
                                .size(12)
                                .font(FONT_MONO_SEMIBOLD)
                                .color(palette.text_primary),
                        )
                        .padding([2, 7])
                        .style(capsule_style(palette, 6.0)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text(format!("MIT · {REPO_SLUG} · {build_target}"))
                        .size(12)
                        .font(FONT_UI)
                        .color(palette.text_muted),
                ]
                .spacing(4)
                .width(Length::Fill),
                button(
                    row![
                        icons::lucide(IconKind::ExternalLink, palette.text_muted, 12.0),
                        text("GitHub").size(12).font(FONT_UI_MEDIUM),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding([5, 10])
                .style(outline_button_style(palette, false))
                .on_press(Message::OpenReleasesPage),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding([12, 12]),
        hairline(palette),
        container(
            text(s.about_subtitle)
                .size(12)
                .font(FONT_UI)
                .color(palette.text_muted),
        )
        .padding([9, 12]),
    ])
    .style(shadcn_card_style(palette, 10.0));

    let (status_text, status_color) = match &app.update_status {
        UpdateStatus::Idle => (s.upd_idle.to_string(), palette.text_muted),
        UpdateStatus::Checking => (s.upd_checking.to_string(), palette.text_muted),
        UpdateStatus::UpToDate => (fmt_about_up_to_date(lang, version), palette.break_accent),
        UpdateStatus::Available(info) => {
            (fmt_about_available(lang, &info.tag), palette.focus_accent)
        }
        UpdateStatus::Unavailable => (s.upd_unavailable.to_string(), palette.text_muted),
        UpdateStatus::Downloading(info) => {
            (fmt_about_downloading(lang, &info.tag), palette.focus_accent)
        }
        UpdateStatus::Downloaded { saved_path, .. } => (
            fmt_about_downloaded_in(
                lang,
                saved_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(s.upd_downloads_dir),
            ),
            palette.break_accent,
        ),
    };

    let mut update_actions = row![].spacing(8).align_y(Alignment::Center);
    match &app.update_status {
        UpdateStatus::Checking => {
            update_actions = update_actions.push(
                text(s.upd_checking_btn)
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_muted),
            );
        }
        UpdateStatus::Downloading(_) => {
            update_actions = update_actions.push(
                text(s.upd_downloading_btn)
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.focus_accent),
            );
        }
        UpdateStatus::Available(info) => {
            if info.asset_download_url.is_some() {
                let btn_fg = contrast_fg(palette.focus_accent);
                update_actions = update_actions.push(
                    button(
                        row![
                            icons::lucide(IconKind::Download, btn_fg, 12.0),
                            text(s.upd_download_install)
                                .size(12)
                                .font(FONT_UI_SEMIBOLD)
                                .color(btn_fg),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([6, 11])
                    .style(primary_button_style(
                        palette,
                        6.0,
                        Some(palette.focus_accent),
                    ))
                    .on_press(Message::DownloadAndInstallUpdate),
                );
            }
            update_actions = update_actions.push(
                button(text(s.sidebar_view_release).size(12).font(FONT_UI_MEDIUM))
                    .padding([6, 10])
                    .style(outline_button_style(palette, false))
                    .on_press(Message::OpenReleasesPage),
            );
        }
        UpdateStatus::Downloaded {
            release,
            saved_path,
        } => {
            let p = saved_path.clone();
            let btn_fg = contrast_fg(palette.break_accent);
            update_actions = update_actions
                .push(
                    button(
                        row![
                            icons::lucide(IconKind::Download, btn_fg, 12.0),
                            text(fmt_about_install_tag(lang, &release.tag))
                                .size(12)
                                .font(FONT_UI_SEMIBOLD)
                                .color(btn_fg),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([6, 11])
                    .style(primary_button_style(
                        palette,
                        6.0,
                        Some(palette.break_accent),
                    ))
                    .on_press(Message::InstallDownloadedUpdate),
                )
                .push(
                    button(
                        row![
                            icons::lucide(IconKind::FolderOpen, palette.text_muted, 12.0),
                            text(s.upd_open_file).size(12).font(FONT_UI_MEDIUM),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([6, 10])
                    .style(outline_button_style(palette, false))
                    .on_press(Message::OpenPathInOs(p)),
                );
        }
        UpdateStatus::Idle | UpdateStatus::UpToDate | UpdateStatus::Unavailable => {
            update_actions = update_actions.push(
                button(
                    row![
                        icons::lucide(IconKind::RefreshCw, palette.text_muted, 12.0),
                        text(s.upd_check_btn).size(12).font(FONT_UI_MEDIUM),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .style(outline_button_style(palette, false))
                .on_press(Message::CheckForUpdates),
            );
        }
    }

    let updates_card = container(
        column![
            text(s.upd_title)
                .size(13)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_primary),
            text(status_text).size(12).font(FONT_UI).color(status_color),
            text(s.upd_auto_desc)
                .size(11)
                .font(FONT_UI)
                .color(palette.text_muted),
            update_actions,
        ]
        .spacing(7),
    )
    .width(Length::Fill)
    .padding([12, 12])
    .style(shadcn_card_style(palette, 10.0));

    let paths_card = container(
        column![
            text(s.paths_title)
                .size(13)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_primary),
            row![
                button(
                    row![
                        icons::lucide(IconKind::FolderOpen, palette.text_muted, 12.0),
                        text(s.path_config).size(12).font(FONT_UI_MEDIUM),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .style(outline_button_style(palette, false))
                .on_press(Message::OpenConfigFolder),
                button(
                    row![
                        icons::lucide(IconKind::FolderOpen, palette.text_muted, 12.0),
                        text(s.path_data).size(12).font(FONT_UI_MEDIUM),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .style(outline_button_style(palette, false))
                .on_press(Message::OpenDataFolder),
                button(
                    row![
                        icons::lucide(IconKind::ExternalLink, palette.text_muted, 12.0),
                        text("brain-dump.md").size(12).font(FONT_UI_MEDIUM),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .style(outline_button_style(palette, false))
                .on_press(Message::OpenBrainDumpFile),
                button(
                    row![
                        icons::lucide(IconKind::FolderOpen, palette.text_muted, 12.0),
                        text(s.path_logs).size(12).font(FONT_UI_MEDIUM),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .style(outline_button_style(palette, false))
                .on_press(Message::OpenDiagnosticsLog),
            ]
            .spacing(8)
            .wrap(),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding([12, 12])
    .style(shadcn_card_style(palette, 10.0));

    let feedback_card = container(
        column![
            text(s.fb_title)
                .size(13)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_primary),
            text(s.fb_desc)
                .size(11)
                .font(FONT_UI)
                .color(palette.text_muted),
            row![
                button(
                    row![
                        icons::lucide(IconKind::ExternalLink, palette.text_primary, 12.0),
                        text(s.fb_report_btn).size(12).font(FONT_UI_MEDIUM),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .style(outline_button_style(palette, false))
                .on_press(Message::OpenFeedbackIssue),
                button(
                    row![
                        icons::lucide(IconKind::Info, palette.text_muted, 12.0),
                        text(s.fb_copy_btn).size(12).font(FONT_UI_MEDIUM),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .style(outline_button_style(palette, false))
                .on_press(Message::CopyDiagnostics),
            ]
            .spacing(8)
            .wrap(),
        ]
        .spacing(7),
    )
    .width(Length::Fill)
    .padding([12, 12])
    .style(shadcn_card_style(palette, 10.0));

    let guide_card = container(
        column![
            text(s.about_help_title)
                .size(13)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_primary),
            text(s.about_help_desc)
                .size(11)
                .font(FONT_UI)
                .color(palette.text_muted),
            row![
                button(
                    row![
                        icons::lucide(IconKind::ExternalLink, palette.text_primary, 12.0),
                        text(s.about_whats_new_btn).size(12).font(FONT_UI_MEDIUM),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .style(outline_button_style(palette, false))
                .on_press(Message::OpenWhatsNew),
                button(
                    row![
                        icons::lucide(IconKind::RefreshCw, palette.text_muted, 12.0),
                        text(s.about_replay_guide_btn).size(12).font(FONT_UI_MEDIUM),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .style(outline_button_style(palette, false))
                .on_press(Message::OpenOnboardingReplay),
            ]
            .spacing(8)
            .wrap(),
        ]
        .spacing(7),
    )
    .width(Length::Fill)
    .padding([12, 12])
    .style(shadcn_card_style(palette, 10.0));

    column![
        column![section_heading(s.sec_about, palette), identity_card].spacing(8),
        column![
            section_heading(s.sec_about_updates, palette),
            column![guide_card, updates_card].spacing(10),
        ]
        .spacing(8),
        column![
            section_heading(s.sec_about_support, palette),
            column![feedback_card, paths_card].spacing(10),
        ]
        .spacing(8),
    ]
    .spacing(16)
    .into()
}

// -----------------------------------------------------------------------------
// Canvas helpers (Timeline & Monitor Anchor) + Shared widgets
// -----------------------------------------------------------------------------

struct TimelineBar {
    focus_mins: u64,
    short_break_mins: u64,
    long_break_mins: u64,
    max_flow_mins: u64,
    selected: TimelineSegment,
    palette: ThemePalette,
}

impl TimelineBar {
    fn segments(&self, width: f32) -> [(TimelineSegment, f32, f32, Color, u64); 4] {
        let gap = 4.0_f32;
        let total_gap = gap * 3.0;
        let avail = (width - total_gap).max(40.0);
        let min_seg = (avail * 0.10).min(26.0);
        let flex_pool = (avail - min_seg * 4.0).max(0.0);

        let vals = [
            self.focus_mins as f32,
            self.short_break_mins as f32,
            self.long_break_mins as f32,
            self.max_flow_mins as f32,
        ];
        let sum = vals.iter().sum::<f32>().max(1.0);

        let w0 = min_seg + flex_pool * (vals[0] / sum);
        let w1 = min_seg + flex_pool * (vals[1] / sum);
        let w2 = min_seg + flex_pool * (vals[2] / sum);
        let w3 = (avail - w0 - w1 - w2).max(min_seg);

        let x0 = 0.0;
        let x1 = x0 + w0 + gap;
        let x2 = x1 + w1 + gap;
        let x3 = x2 + w2 + gap;

        [
            (
                TimelineSegment::Focus,
                x0,
                w0,
                self.palette.focus_accent,
                self.focus_mins,
            ),
            (
                TimelineSegment::ShortBreak,
                x1,
                w1,
                self.palette.break_accent,
                self.short_break_mins,
            ),
            (
                TimelineSegment::LongBreak,
                x2,
                w2,
                self.palette.long_break_accent,
                self.long_break_mins,
            ),
            (
                TimelineSegment::MaxFlow,
                x3,
                w3,
                self.palette.flow_accent,
                self.max_flow_mins,
            ),
        ]
    }
}

impl canvas::Program<Message> for TimelineBar {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (event::Status, Option<Message>) {
        let Some(pos) = cursor.position_in(bounds) else {
            return (event::Status::Ignored, None);
        };

        match ev {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                for (seg, x, w, _, _) in self.segments(bounds.width) {
                    if pos.x >= x && pos.x <= x + w {
                        return (
                            event::Status::Captured,
                            Some(Message::SelectTimelineSegment(seg)),
                        );
                    }
                }
                (event::Status::Ignored, None)
            }
            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let dy = match delta {
                    mouse::ScrollDelta::Lines { y, x } => {
                        if y.abs() >= x.abs() {
                            y
                        } else {
                            x
                        }
                    }
                    mouse::ScrollDelta::Pixels { y, x } => {
                        if y.abs() >= x.abs() {
                            y
                        } else {
                            x
                        }
                    }
                };
                if dy > 0.0 {
                    (
                        event::Status::Captured,
                        Some(Message::StepSelectedTimelineSegment(1)),
                    )
                } else if dy < 0.0 {
                    (
                        event::Status::Captured,
                        Some(Message::StepSelectedTimelineSegment(-1)),
                    )
                } else {
                    (event::Status::Ignored, None)
                }
            }
            _ => (event::Status::Ignored, None),
        }
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let bar_h = 24.0_f32;
        let y = (bounds.height - bar_h) / 2.0;

        for (seg, x, w, color, mins) in self.segments(bounds.width) {
            let rect =
                canvas::Path::rounded_rectangle(Point::new(x, y), Size::new(w, bar_h), 6.0.into());
            frame.fill(&rect, color);

            if seg == self.selected {
                let outline = canvas::Path::rounded_rectangle(
                    Point::new(x + 0.5, y + 0.5),
                    Size::new((w - 1.0).max(4.0), bar_h - 1.0),
                    5.5.into(),
                );
                frame.stroke(
                    &outline,
                    canvas::Stroke::default()
                        .with_width(1.6)
                        .with_color(self.palette.text_primary),
                );
            }

            if w >= 28.0 {
                frame.fill_text(canvas::Text {
                    content: format!("{mins}"),
                    position: Point::new(x + w / 2.0, y + bar_h / 2.0 + 0.5),
                    color: contrast_fg(color),
                    size: 12.0.into(),
                    font: FONT_MONO_SEMIBOLD,
                    horizontal_alignment: Horizontal::Center,
                    vertical_alignment: Vertical::Center,
                    ..canvas::Text::default()
                });
            }
        }

        vec![frame.into_geometry()]
    }
}

fn anchor_label(anchor: BubbleAnchor, lang: Lang) -> &'static str {
    let s = strings(lang);
    match anchor {
        BubbleAnchor::TopLeft => s.anchor_full_tl,
        BubbleAnchor::TopCenter => s.anchor_full_tc,
        BubbleAnchor::TopRight => s.anchor_full_tr,
        BubbleAnchor::BottomLeft => s.anchor_full_bl,
        BubbleAnchor::BottomCenter => s.anchor_full_bc,
        BubbleAnchor::BottomRight => s.anchor_full_br,
    }
}

fn anchor_screen_card<'a>(
    label: &'static str,
    anchor: BubbleAnchor,
    active: Option<BubbleAnchor>,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = active == Some(anchor);
    let check_fg = contrast_fg(palette.focus_accent);

    let label_widget = text(label)
        .size(11)
        .font(if selected {
            FONT_UI_SEMIBOLD
        } else {
            FONT_UI_MEDIUM
        })
        .color(if selected {
            palette.text_primary
        } else {
            palette.text_muted
        });

    let footer_row: Element<'a, Message> = if selected {
        let badge = container(icons::lucide(IconKind::Check, check_fg, 9.0))
            .width(Length::Fixed(15.0))
            .height(Length::Fixed(15.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_| container::Style {
                background: Some(Background::Color(palette.focus_accent)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 8.0.into(),
                },
                ..Default::default()
            });
        row![
            Space::with_width(Length::Fill),
            label_widget,
            Space::with_width(Length::Fill),
            badge,
        ]
        .align_y(Alignment::Center)
        .into()
    } else {
        container(label_widget)
            .width(Length::Fill)
            .height(Length::Fixed(15.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
    };

    button(
        column![
            canvas(AnchorPreviewCanvas {
                card_anchor: anchor,
                selected,
                palette,
            })
            .width(Length::Fill)
            .height(Length::Fixed(56.0)),
            footer_row,
        ]
        .spacing(5),
    )
    .width(Length::Fill)
    .padding(6)
    .style(move |_theme, status| {
        let hovered = matches!(status, iced::widget::button::Status::Hovered);
        let bg = if selected {
            Color {
                a: if palette.is_dark { 0.14 } else { 0.08 },
                ..palette.focus_accent
            }
        } else if hovered {
            palette.muted_bg
        } else {
            palette.card_bg
        };
        iced::widget::button::Style {
            background: Some(Background::Color(bg)),
            text_color: palette.text_primary,
            border: Border {
                color: if selected {
                    palette.focus_accent
                } else {
                    palette.border
                },
                width: 1.5,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        }
    })
    .on_press(Message::ConfigBubbleAnchorChanged(anchor))
    .into()
}

struct AnchorPreviewCanvas {
    card_anchor: BubbleAnchor,
    selected: bool,
    palette: ThemePalette,
}

impl canvas::Program<Message> for AnchorPreviewCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width.max(40.0);
        let h = bounds.height.max(24.0);

        // 1) Scenic desktop wallpaper backdrop
        let screen_path =
            canvas::Path::rounded_rectangle(Point::new(0.0, 0.0), Size::new(w, h), 5.0.into());
        let wallpaper = if self.palette.is_dark {
            canvas::gradient::Linear::new(Point::new(0.0, 0.0), Point::new(w, h))
                .add_stop(0.0, rgb8(30, 58, 95))
                .add_stop(0.55, rgb8(31, 86, 92))
                .add_stop(1.0, rgb8(49, 46, 94))
        } else {
            canvas::gradient::Linear::new(Point::new(0.0, 0.0), Point::new(w, h))
                .add_stop(0.0, rgb8(125, 196, 232))
                .add_stop(0.5, rgb8(116, 198, 178))
                .add_stop(1.0, rgb8(232, 188, 128))
        };
        frame.fill(&screen_path, wallpaper);

        // 2) Top OS menu bar
        let menubar_color = if self.palette.is_dark {
            Color {
                r: 0.06,
                g: 0.07,
                b: 0.10,
                a: 0.52,
            }
        } else {
            Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.45,
            }
        };
        let menubar = canvas::Path::rounded_rectangle(
            Point::new(0.0, 0.0),
            Size::new(w, 6.0),
            iced::border::Radius {
                top_left: 5.0,
                top_right: 5.0,
                bottom_left: 0.0,
                bottom_right: 0.0,
            },
        );
        frame.fill(&menubar, menubar_color);

        // 3) Center frosted app window mockup
        let win_w = w * 0.48;
        let win_h = h * 0.46;
        let win_x = (w - win_w) / 2.0;
        let win_y = (h - win_h) / 2.0 + 1.0;
        let app_window = canvas::Path::rounded_rectangle(
            Point::new(win_x, win_y),
            Size::new(win_w, win_h),
            3.5.into(),
        );
        let win_bg = if self.palette.is_dark {
            Color {
                r: 0.10,
                g: 0.11,
                b: 0.14,
                a: 0.78,
            }
        } else {
            Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.80,
            }
        };
        frame.fill(&app_window, win_bg);
        frame.stroke(
            &app_window,
            canvas::Stroke::default().with_width(0.8).with_color(Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: if self.palette.is_dark { 0.18 } else { 0.65 },
            }),
        );

        let chrome_dot = Color {
            a: 0.45,
            ..self.palette.text_muted
        };
        for idx in 0..3 {
            frame.fill(
                &canvas::Path::circle(
                    Point::new(win_x + 4.5 + (idx as f32) * 3.5, win_y + 4.2),
                    1.0,
                ),
                chrome_dot,
            );
        }

        // Subtle screen border
        frame.stroke(
            &screen_path,
            canvas::Stroke::default()
                .with_width(0.8)
                .with_color(self.palette.border),
        );

        // 4) Draw 6 magnetic snap indicator points (4 corners + top center + bottom center)
        let pill_w = 34.0_f32;
        let pill_h = 9.0_f32;
        let edge_x = 4.5_f32;
        let edge_top = 8.0_f32;
        let edge_bottom = 4.5_f32;

        let magnetic_points = [
            (edge_x + 4.0, edge_top + pill_h / 2.0),
            (w / 2.0, edge_top + pill_h / 2.0),
            (w - edge_x - 4.0, edge_top + pill_h / 2.0),
            (edge_x + 4.0, h - edge_bottom - pill_h / 2.0),
            (w / 2.0, h - edge_bottom - pill_h / 2.0),
            (w - edge_x - 4.0, h - edge_bottom - pill_h / 2.0),
        ];
        let snap_dot_color = if self.palette.is_dark {
            Color {
                a: 0.28,
                ..Color::WHITE
            }
        } else {
            Color {
                a: 0.24,
                ..Color::BLACK
            }
        };
        for (mx, my) in magnetic_points {
            frame.fill(
                &canvas::Path::circle(Point::new(mx, my), 1.35),
                snap_dot_color,
            );
        }

        // 5) Miniature Hyperlock Focus Bubble pill docked at this anchor position
        let (px, py) = match self.card_anchor {
            BubbleAnchor::TopLeft => (edge_x, edge_top),
            BubbleAnchor::TopCenter => ((w - pill_w) / 2.0, edge_top),
            BubbleAnchor::TopRight => (w - pill_w - edge_x, edge_top),
            BubbleAnchor::BottomLeft => (edge_x, h - pill_h - edge_bottom),
            BubbleAnchor::BottomCenter => ((w - pill_w) / 2.0, h - pill_h - edge_bottom),
            BubbleAnchor::BottomRight => (w - pill_w - edge_x, h - pill_h - edge_bottom),
        };

        let pill_path = canvas::Path::rounded_rectangle(
            Point::new(px, py),
            Size::new(pill_w, pill_h),
            2.5.into(),
        );
        let pill_bg = if self.palette.is_dark {
            rgba_opaque_bg(24, 24, 27, 0.94)
        } else {
            rgba_opaque_bg(255, 255, 255, 0.95)
        };
        frame.fill(&pill_path, pill_bg);
        frame.stroke(
            &pill_path,
            canvas::Stroke::default()
                .with_width(if self.selected { 1.3 } else { 0.9 })
                .with_color(if self.selected {
                    self.palette.focus_accent
                } else {
                    self.palette.border
                }),
        );

        // Mini dot + simulated clock bar + mini HorizonBar accent inside the pill
        frame.fill(
            &canvas::Path::circle(Point::new(px + 4.5, py + pill_h / 2.0), 1.7),
            self.palette.focus_accent,
        );
        let line_color = Color {
            a: 0.75,
            ..self.palette.text_primary
        };
        let clock_bar = canvas::Path::rounded_rectangle(
            Point::new(px + 17.5, py + 3.2),
            Size::new(12.0, 2.2),
            1.0.into(),
        );
        frame.fill(&clock_bar, line_color);

        let horizon_strip = canvas::Path::rounded_rectangle(
            Point::new(px + 3.0, py + pill_h - 1.8),
            Size::new(pill_w - 6.0, 1.3),
            0.6.into(),
        );
        frame.fill(&horizon_strip, self.palette.focus_accent);

        vec![frame.into_geometry()]
    }
}

const fn rgba_opaque_bg(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

fn theme_mode_option<'a>(
    label: &'static str,
    mode: ThemeMode,
    active: ThemeMode,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = mode == active;
    button(
        text(label)
            .size(12)
            .font(if selected {
                FONT_UI_SEMIBOLD
            } else {
                FONT_UI_MEDIUM
            })
            .color(if selected {
                palette.text_primary
            } else {
                palette.text_muted
            }),
    )
    .padding([4, 9])
    .style(segmented_pill_style(palette, selected))
    .on_press(Message::ConfigThemeModeChanged(mode))
    .into()
}

fn family_preview_tokens(
    family: ThemeFamily,
) -> (
    ((u8, u8, u8), (u8, u8, u8), (u8, u8, u8)),
    ((u8, u8, u8), (u8, u8, u8), (u8, u8, u8)),
) {
    // Returns ((light_bg, light_border, light_bar), (dark_bg, dark_border, dark_bar))
    match family {
        ThemeFamily::Neutral => (
            ((250, 250, 250), (228, 228, 231), (24, 24, 27)),
            ((9, 9, 11), (46, 46, 52), (250, 250, 250)),
        ),
        ThemeFamily::Paper => (
            ((249, 245, 235), (221, 211, 192), (41, 37, 36)),
            ((20, 18, 16), (61, 54, 48), (245, 240, 230)),
        ),
        ThemeFamily::Nord => (
            ((236, 239, 244), (216, 222, 233), (46, 52, 64)),
            ((46, 52, 64), (76, 86, 106), (236, 239, 244)),
        ),
        ThemeFamily::Midnight => (
            ((241, 245, 249), (203, 213, 225), (15, 23, 42)),
            ((11, 17, 32), (51, 65, 85), (248, 250, 252)),
        ),
    }
}

fn theme_family_swatch<'a>(
    label: &'static str,
    family: ThemeFamily,
    active_family: ThemeFamily,
    active_mode: ThemeMode,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = family == active_family;
    let ((l_bg, l_border, l_bar), (d_bg, d_border, d_bar)) = family_preview_tokens(family);

    let preview: Element<'a, Message> = match active_mode {
        ThemeMode::Light => swatch_single_preview(l_bg, l_border, l_bar),
        ThemeMode::Dark => swatch_single_preview(d_bg, d_border, d_bar),
        ThemeMode::System => swatch_split_preview(l_bg, l_border, d_bg, d_border),
    };

    button(
        column![
            container(preview)
                .padding(2)
                .style(move |_| container::Style {
                    border: Border {
                        color: if selected {
                            palette.focus_accent
                        } else {
                            Color::TRANSPARENT
                        },
                        width: 1.5,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                }),
            container(
                text(label)
                    .size(12)
                    .font(if selected {
                        FONT_UI_SEMIBOLD
                    } else {
                        FONT_UI_MEDIUM
                    })
                    .color(if selected {
                        palette.text_primary
                    } else {
                        palette.text_muted
                    }),
            )
            .width(Length::Fill)
            .align_x(Alignment::Center),
        ]
        .spacing(4),
    )
    .width(Length::Fill)
    .padding(0)
    .style(ghost_button_style(palette))
    .on_press(Message::ConfigThemeFamilyChanged(family))
    .into()
}

fn swatch_split_preview<'a>(
    light_bg: (u8, u8, u8),
    light_border: (u8, u8, u8),
    dark_bg: (u8, u8, u8),
    dark_border: (u8, u8, u8),
) -> Element<'a, Message> {
    row![
        container(Space::with_width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fixed(38.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(
                    light_bg.0, light_bg.1, light_bg.2
                ))),
                border: Border {
                    color: Color::from_rgb8(light_border.0, light_border.1, light_border.2),
                    width: 1.0,
                    radius: iced::border::Radius {
                        top_left: 6.0,
                        bottom_left: 6.0,
                        top_right: 0.0,
                        bottom_right: 0.0,
                    },
                },
                ..Default::default()
            }),
        container(Space::with_width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fixed(38.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(
                    dark_bg.0, dark_bg.1, dark_bg.2
                ))),
                border: Border {
                    color: Color::from_rgb8(dark_border.0, dark_border.1, dark_border.2),
                    width: 1.0,
                    radius: iced::border::Radius {
                        top_left: 0.0,
                        bottom_left: 0.0,
                        top_right: 6.0,
                        bottom_right: 6.0,
                    },
                },
                ..Default::default()
            }),
    ]
    .width(Length::Fill)
    .into()
}

fn swatch_single_preview<'a>(
    bg: (u8, u8, u8),
    border: (u8, u8, u8),
    bar: (u8, u8, u8),
) -> Element<'a, Message> {
    container(
        container(Space::new(Length::Fill, Length::Fixed(9.0))).style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(bar.0, bar.1, bar.2))),
            border: Border {
                radius: 3.0.into(),
                color: Color::TRANSPARENT,
                width: 0.0,
            },
            ..Default::default()
        }),
    )
    .width(Length::Fill)
    .height(Length::Fixed(38.0))
    .padding(6)
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgb8(bg.0, bg.1, bg.2))),
        border: Border {
            color: Color::from_rgb8(border.0, border.1, border.2),
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    })
    .into()
}

fn section_heading<'a>(title: &'static str, palette: ThemePalette) -> Element<'a, Message> {
    text(title)
        .size(12)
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
    enabled: bool,
    on_press: Message,
    palette: ThemePalette,
) -> Element<'a, Message> {
    container(
        row![
            text(title)
                .size(13)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary)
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
        .style(minimal_switch_knob_style(palette, enabled));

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
