use std::collections::BTreeSet;

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{
    button, canvas, column, container, image, mouse_area, row, stack, svg, text, Space,
};
use iced::{window, Alignment, Background, Border, Color, Element, Length, Shadow};

use hyperlock_config::{find_preset, AppConfig, DEFAULT_FOCUS_RULE_ID};
use hyperlock_core::blocking::{
    attach_preset_to_rule, detach_preset_from_rule, BlockRule, RuleMode,
};
use hyperlock_core::LockLevel;
use hyperlock_platform::ServiceStatus;

use crate::app::{HyperlockApp, Message};
use crate::i18n::{fmt_onb_s3_btn_protect, fmt_onb_step_progress, strings, Lang};
use crate::theme::{
    bubble_border_overlay_style, bubble_solid_bg_style, capsule_style, contrast_fg,
    ghost_button_style, hairline_divider_style, neutral_primary_button_style, outline_button_style,
    primary_button_style, shadcn_card_style, solid_shell_style, ThemePalette, BUBBLE_CORNER_RADIUS,
    FONT_MONO_SEMIBOLD, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::ui::icons::{self, IconKind};
use crate::views::bubble::{
    PlayTriangleCanvas, CLOCK_FONT_SIZE, PILL_SIDE_PADDING, RIGHT_AIR_GAP, SLOT_RIGHT_WIDTH,
    SLOT_STATUS_WIDTH, SLOT_TIME_WIDTH, SUBSLOT_ADVANCE_WIDTH, SUBSLOT_GAP, SUBSLOT_STOP_WIDTH,
    SUBSLOT_UTILITY_GAP, SUBSLOT_UTILITY_WIDTH, UTILITY_ICON_GAP, UTILITY_ICON_WIDTH,
};
use crate::views::horizon_bar::{HorizonBar, HorizonPhase};

pub const ONBOARDING_WIDTH: f32 = 580.0;
pub const ONBOARDING_HEIGHT: f32 = 520.0;
pub const ONBOARDING_PRESET_IDS: [&str; 4] = ["social", "streaming", "gaming", "news"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnboardingMode {
    FirstRun,
    Replay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnboardingStep {
    #[default]
    FocusCycle,
    PillAnatomy,
    OptionalBlock,
    ConfigMap,
}

impl OnboardingStep {
    pub fn number(self) -> usize {
        match self {
            Self::FocusCycle => 1,
            Self::PillAnatomy => 2,
            Self::OptionalBlock => 3,
            Self::ConfigMap => 4,
        }
    }

    pub fn next(self) -> Option<Self> {
        match self {
            Self::FocusCycle => Some(Self::PillAnatomy),
            Self::PillAnatomy => Some(Self::OptionalBlock),
            Self::OptionalBlock => Some(Self::ConfigMap),
            Self::ConfigMap => None,
        }
    }

    pub fn prev(self) -> Option<Self> {
        match self {
            Self::FocusCycle => None,
            Self::PillAnatomy => Some(Self::FocusCycle),
            Self::OptionalBlock => Some(Self::PillAnatomy),
            Self::ConfigMap => Some(Self::OptionalBlock),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TourCycleSimState {
    #[default]
    Pomodoro,
    Flow,
    ShortBreak,
    LongBreak,
}

#[derive(Debug, Clone)]
pub struct OnboardingState {
    pub mode: OnboardingMode,
    pub step: OnboardingStep,
    pub sim_state: TourCycleSimState,
    pub selected_presets: BTreeSet<String>,
}

impl OnboardingState {
    pub fn new(mode: OnboardingMode, config: &AppConfig) -> Self {
        let mut selected_presets = BTreeSet::new();
        if mode == OnboardingMode::Replay {
            if let Some(rule) = config.default_focus_rule() {
                for &preset_id in &ONBOARDING_PRESET_IDS {
                    if rule
                        .preset_ids
                        .iter()
                        .any(|id| id.trim().eq_ignore_ascii_case(preset_id))
                    {
                        selected_presets.insert(preset_id.to_string());
                    }
                }
            }
        }
        Self {
            mode,
            step: OnboardingStep::FocusCycle,
            sim_state: TourCycleSimState::Pomodoro,
            selected_presets,
        }
    }

    pub fn toggle_preset(&mut self, preset_id: &str) {
        let norm = preset_id.trim().to_ascii_lowercase();
        if !ONBOARDING_PRESET_IDS.contains(&norm.as_str()) {
            return;
        }
        if !self.selected_presets.remove(&norm) {
            self.selected_presets.insert(norm);
        }
    }
}

pub fn hosts_helper_needs_setup(is_windows: bool, status: ServiceStatus) -> bool {
    is_windows && status != ServiceStatus::Active
}

/// Applies onboarding category selections to the `default-focus` rule without touching
/// manual domains/apps, exceptions, or other rules.
///
/// - In `FirstRun` mode: attaches selected onboarding presets and detaches unselected
///   onboarding presets (useful if user navigated Back and adjusted choices).
/// - In `Replay` mode: only attaches newly selected presets if `selected_presets` is non-empty,
///   never overwriting or deleting existing user rules, presets, or custom domains.
pub fn apply_onboarding_presets_to_config(
    config: &mut AppConfig,
    mode: OnboardingMode,
    selected_presets: &BTreeSet<String>,
) -> bool {
    if mode == OnboardingMode::Replay && selected_presets.is_empty() {
        return false;
    }

    if mode == OnboardingMode::FirstRun && selected_presets.is_empty() {
        let Some(rule) = config.default_focus_rule_mut() else {
            return false;
        };
        let mut changed = false;
        for &preset_id in &ONBOARDING_PRESET_IDS {
            if detach_preset_from_rule(rule, preset_id) {
                changed = true;
            }
        }
        return changed;
    }

    let default_lock = LockLevel::try_from(config.default_lock_level).unwrap_or(LockLevel::Level1);
    if config.default_focus_rule().is_none() {
        config.block_rules.insert(
            0,
            BlockRule {
                id: DEFAULT_FOCUS_RULE_ID.to_string(),
                name: "Focus".to_string(),
                enabled: true,
                mode: RuleMode::DuringFocus {
                    include_breaks: false,
                },
                lock_level: default_lock,
                domains: Vec::new(),
                apps: Vec::new(),
                preset_ids: Vec::new(),
                excluded_domains: Vec::new(),
                excluded_apps: Vec::new(),
                pending_unlock: None,
            },
        );
    }

    let Some(rule) = config.default_focus_rule_mut() else {
        return false;
    };

    let mut changed = false;
    for &preset_id in &ONBOARDING_PRESET_IDS {
        let should_attach = selected_presets.contains(preset_id);
        if should_attach {
            if attach_preset_to_rule(rule, preset_id) {
                changed = true;
            }
        } else if mode == OnboardingMode::FirstRun && detach_preset_from_rule(rule, preset_id) {
            changed = true;
        }
    }
    changed
}

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let palette = app.palette;
    let lang = app.lang();
    let s = strings(lang);
    let Some(state) = &app.onboarding else {
        return container(Space::new(Length::Fill, Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(solid_shell_style(palette, 0.0))
            .into();
    };

    let step_num = state.step.number();

    let header = container(
        row![
            mouse_area(
                row![
                    brand_logo_widget(18.0),
                    text("Hyperlock")
                        .size(13)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_primary),
                    text("·").size(12).font(FONT_UI).color(palette.text_muted),
                    text(s.onb_header_title)
                        .size(12)
                        .font(FONT_UI)
                        .color(palette.text_muted),
                ]
                .spacing(7)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .on_press(Message::DragWindow(window_id)),
            text(fmt_onb_step_progress(step_num, 4))
                .size(11.5)
                .font(FONT_MONO_SEMIBOLD)
                .color(palette.text_muted),
            button(text(s.onb_skip).size(12).font(FONT_UI_MEDIUM))
                .padding([5, 9])
                .style(ghost_button_style(palette))
                .on_press(Message::OnboardingSkip),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(46.0))
    .padding([0, 28])
    .align_y(Alignment::Center);

    let mut progress_track = row![].spacing(3).width(Length::Fill);
    for idx in 1..=4 {
        let seg_color = if idx <= step_num {
            palette.focus_accent
        } else {
            palette.border
        };
        progress_track = progress_track.push(
            container(Space::new(Length::Fill, Length::Fixed(2.0)))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(seg_color)),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                }),
        );
    }

    let body_content: Element<'a, Message> = match state.step {
        OnboardingStep::FocusCycle => step_focus_cycle(state, lang, palette),
        OnboardingStep::PillAnatomy => step_pill_anatomy(app, lang, palette),
        OnboardingStep::OptionalBlock => step_optional_block(app, state, lang, palette),
        OnboardingStep::ConfigMap => step_config_map(lang, palette),
    };

    let body = container(body_content)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([22, 28]);

    let back_btn: Element<'a, Message> = if state.step.prev().is_some() {
        button(text(s.onb_back).size(12.5).font(FONT_UI_MEDIUM))
            .padding([8, 15])
            .style(outline_button_style(palette, false))
            .on_press(Message::OnboardingBack)
            .into()
    } else {
        Space::with_width(Length::Shrink).into()
    };

    let primary_btn: Element<'a, Message> = match state.step {
        OnboardingStep::FocusCycle | OnboardingStep::PillAnatomy => {
            button(text(s.onb_next).size(12.5).font(FONT_UI_SEMIBOLD))
                .padding([8, 18])
                .style(neutral_primary_button_style(palette, 8.0))
                .on_press(Message::OnboardingNext)
                .into()
        }
        OnboardingStep::OptionalBlock => {
            let count = state.selected_presets.len();
            if count == 0 {
                button(
                    text(s.onb_s3_btn_timer_only)
                        .size(12.5)
                        .font(FONT_UI_SEMIBOLD),
                )
                .padding([8, 18])
                .style(neutral_primary_button_style(palette, 8.0))
                .on_press(Message::OnboardingNext)
                .into()
            } else {
                let fg = contrast_fg(palette.focus_accent);
                button(
                    text(fmt_onb_s3_btn_protect(lang, count))
                        .size(12.5)
                        .font(FONT_UI_SEMIBOLD)
                        .color(fg),
                )
                .padding([8, 18])
                .style(primary_button_style(
                    palette,
                    8.0,
                    Some(palette.focus_accent),
                ))
                .on_press(Message::OnboardingNext)
                .into()
            }
        }
        OnboardingStep::ConfigMap => {
            let label = match state.mode {
                OnboardingMode::FirstRun => s.onb_finish_first_run,
                OnboardingMode::Replay => s.onb_finish_replay,
            };
            let fg = contrast_fg(palette.focus_accent);
            button(text(label).size(12.5).font(FONT_UI_SEMIBOLD).color(fg))
                .padding([8, 20])
                .style(primary_button_style(
                    palette,
                    8.0,
                    Some(palette.focus_accent),
                ))
                .on_press(Message::OnboardingFinish)
                .into()
        }
    };

    let footer = container(
        row![back_btn, Space::with_width(Length::Fill), primary_btn]
            .spacing(10)
            .align_y(Alignment::Center),
    )
    .height(Length::Fixed(56.0))
    .padding([0, 28])
    .align_y(Alignment::Center);

    container(column![
        header,
        progress_track,
        body,
        hairline(palette),
        footer,
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(solid_shell_style(palette, 0.0))
    .into()
}

fn brand_logo_widget<'a>(size: f32) -> Element<'a, Message> {
    const LOGO_RAW: &[u8] = include_bytes!("../../assets/icon.svg");
    const ABOUT_ICON_80_RGBA: &[u8] =
        include_bytes!(concat!(env!("OUT_DIR"), "/about_icon_80.rgba"));

    if LOGO_RAW.starts_with(b"\x89PNG\r\n\x1a\n") {
        image(image::Handle::from_rgba(
            80,
            80,
            ABOUT_ICON_80_RGBA.to_vec(),
        ))
        .filter_method(image::FilterMethod::Linear)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
    } else {
        svg(svg::Handle::from_memory(LOGO_RAW))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into()
    }
}

fn step_focus_cycle<'a>(
    state: &OnboardingState,
    lang: Lang,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let s = strings(lang);
    let sim = state.sim_state;

    let segmented_states = container(
        row![
            sim_state_segment(
                s.onb_s1_pomodoro,
                TourCycleSimState::Pomodoro,
                sim,
                palette.focus_accent,
                palette,
            ),
            sim_state_segment(
                s.onb_s1_flow,
                TourCycleSimState::Flow,
                sim,
                palette.flow_accent,
                palette,
            ),
            sim_state_segment(
                s.onb_s1_short_break,
                TourCycleSimState::ShortBreak,
                sim,
                palette.break_accent,
                palette,
            ),
            sim_state_segment(
                s.onb_s1_long_break,
                TourCycleSimState::LongBreak,
                sim,
                palette.long_break_accent,
                palette,
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(4)
    .style(capsule_style(palette, 10.0));

    let (active_title, active_tag, active_color, active_desc, active_clock, progress, phase) =
        match sim {
            TourCycleSimState::Pomodoro => (
                s.onb_s1_pomodoro,
                s.onb_s1_tag_pomodoro,
                palette.focus_accent,
                s.onb_s1_desc_pomodoro,
                "45:00",
                0.68,
                HorizonPhase::Focus,
            ),
            TourCycleSimState::Flow => (
                s.onb_s1_flow,
                s.onb_s1_tag_flow,
                palette.flow_accent,
                s.onb_s1_desc_flow,
                "+12:00",
                1.0,
                HorizonPhase::FlowExtension,
            ),
            TourCycleSimState::ShortBreak => (
                s.onb_s1_short_break,
                s.onb_s1_tag_short_break,
                palette.break_accent,
                s.onb_s1_desc_short_break,
                "10:00",
                0.55,
                HorizonPhase::ShortBreak,
            ),
            TourCycleSimState::LongBreak => (
                s.onb_s1_long_break,
                s.onb_s1_tag_long_break,
                palette.long_break_accent,
                s.onb_s1_desc_long_break,
                "20:00",
                0.38,
                HorizonPhase::LongBreak,
            ),
        };

    let preview_card = container(
        column![
            row![
                color_dot(active_color, 9.0),
                text(active_title)
                    .size(15)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_primary),
                container(
                    text(active_tag)
                        .size(11)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_muted),
                )
                .padding([2, 8])
                .style(capsule_style(palette, 999.0)),
                Space::with_width(Length::Fill),
                text(active_clock)
                    .size(15)
                    .font(FONT_MONO_SEMIBOLD)
                    .color(active_color),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(active_desc)
                .size(13)
                .font(FONT_UI)
                .color(palette.text_primary),
            HorizonBar::view_with_inset(progress, phase, palette, 1.0),
        ]
        .spacing(14),
    )
    .width(Length::Fill)
    .padding([18, 20])
    .style(move |_| container::Style {
        text_color: Some(palette.text_primary),
        background: Some(Background::Color(palette.card_bg)),
        border: Border {
            color: active_color,
            width: 1.25,
            radius: 12.0.into(),
        },
        shadow: Shadow::default(),
    });

    let flow_strip = row![
        cycle_step_label(
            s.onb_s1_pomodoro,
            palette.focus_accent,
            sim == TourCycleSimState::Pomodoro,
            palette,
        ),
        text("→").size(11.5).color(palette.text_muted),
        cycle_step_label(
            s.onb_s1_flow,
            palette.flow_accent,
            sim == TourCycleSimState::Flow,
            palette,
        ),
        text("→").size(11.5).color(palette.text_muted),
        cycle_step_label(
            s.onb_s1_short_break,
            palette.break_accent,
            sim == TourCycleSimState::ShortBreak,
            palette,
        ),
        text("→").size(11.5).color(palette.text_muted),
        cycle_step_label(
            s.onb_s1_long_break,
            palette.long_break_accent,
            sim == TourCycleSimState::LongBreak,
            palette,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    column![
        column![
            text(s.onb_s1_title)
                .size(20)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_primary),
            text(s.onb_s1_subtitle)
                .size(13)
                .font(FONT_UI)
                .color(palette.text_muted),
        ]
        .spacing(5),
        Space::with_height(Length::Fixed(6.0)),
        segmented_states,
        preview_card,
        Space::with_height(Length::Fixed(4.0)),
        column![
            container(flow_strip)
                .width(Length::Fill)
                .align_x(Horizontal::Center),
            container(
                text(s.onb_s1_no_pause_note)
                    .size(11.5)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            )
            .width(Length::Fill)
            .align_x(Horizontal::Center),
        ]
        .spacing(6),
    ]
    .spacing(12)
    .into()
}

fn sim_state_segment<'a>(
    label: &'static str,
    target: TourCycleSimState,
    active: TourCycleSimState,
    accent: Color,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = target == active;

    button(
        container(
            row![
                color_dot(accent, 7.0),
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
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .align_x(Horizontal::Center),
    )
    .width(Length::Fill)
    .padding([7, 6])
    .style(move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered);
        let bg = if selected {
            Some(Background::Color(palette.card_bg))
        } else if hovered {
            Some(Background::Color(palette.tonal_hover))
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: if selected {
                palette.text_primary
            } else {
                palette.text_muted
            },
            border: Border {
                color: if selected {
                    palette.border
                } else {
                    Color::TRANSPARENT
                },
                width: if selected { 1.0 } else { 0.0 },
                radius: 7.0.into(),
            },
            shadow: Shadow::default(),
        }
    })
    .on_press(Message::OnboardingSelectSimState(target))
    .into()
}

fn cycle_step_label<'a>(
    label: &'static str,
    dot_color: Color,
    active: bool,
    palette: ThemePalette,
) -> Element<'a, Message> {
    row![
        color_dot(dot_color, 6.0),
        text(label)
            .size(11.5)
            .font(if active { FONT_UI_SEMIBOLD } else { FONT_UI })
            .color(if active {
                palette.text_primary
            } else {
                palette.text_muted
            }),
    ]
    .spacing(5)
    .align_y(Alignment::Center)
    .into()
}

fn color_dot<'a>(color: Color, size: f32) -> Element<'a, Message> {
    container(Space::new(Length::Fixed(size), Length::Fixed(size)))
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: (size / 2.0).into(),
            },
            ..Default::default()
        })
        .into()
}

fn step_pill_anatomy<'a>(
    app: &'a HyperlockApp,
    lang: Lang,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let s = strings(lang);
    let replica = pill_visual_replica(app, palette);

    // Pixel-aligned zone markers centered directly beneath each visual control of the 320px pill.
    let lock_capsule_width = 80.0;
    let lock_tail_gap = SLOT_STATUS_WIDTH - lock_capsule_width;
    let zone_markers = container(
        row![
            pill_zone_marker("1", lock_capsule_width, palette),
            Space::with_width(Length::Fixed(lock_tail_gap)),
            pill_zone_marker("2", SLOT_TIME_WIDTH, palette),
            Space::with_width(Length::Fixed(RIGHT_AIR_GAP)),
            pill_zone_marker("3", SUBSLOT_ADVANCE_WIDTH, palette),
            Space::with_width(Length::Fixed(
                SUBSLOT_GAP + SUBSLOT_STOP_WIDTH + SUBSLOT_UTILITY_GAP
            )),
            pill_zone_marker("4", SUBSLOT_UTILITY_WIDTH, palette),
        ]
        .spacing(0)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(320.0))
    .padding([0, PILL_SIDE_PADDING as u16]);

    let showcase = container(
        column![replica, zone_markers]
            .spacing(5)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([15, 16])
    .align_x(Horizontal::Center)
    .align_y(Vertical::Center)
    .style(shadcn_card_style(palette, 12.0));

    let c1 = callout_card("1", s.onb_s2_c1_title, s.onb_s2_c1_desc, palette);
    let c2 = callout_card("2", s.onb_s2_c2_title, s.onb_s2_c2_desc, palette);
    let c3 = callout_card("3", s.onb_s2_c3_title, s.onb_s2_c3_desc, palette);
    let c4 = callout_card_hotkey(
        "4",
        s.onb_s2_c4_title,
        s.onb_s2_c4_prefix,
        &app.config.brain_dump_hotkey,
        palette,
    );

    column![
        column![
            text(s.onb_s2_title)
                .size(20)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_primary),
            text(s.onb_s2_subtitle)
                .size(12.5)
                .font(FONT_UI)
                .color(palette.text_muted),
        ]
        .spacing(4),
        showcase,
        column![
            row![c1, c2].spacing(10).height(Length::Fixed(88.0)),
            row![c3, c4].spacing(10).height(Length::Fixed(88.0)),
        ]
        .spacing(10),
    ]
    .spacing(11)
    .into()
}

fn pill_zone_marker<'a>(
    num: &'static str,
    width: f32,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let stem = container(Space::new(Length::Fixed(1.0), Length::Fixed(6.0)))
        .style(hairline_divider_style(palette));
    container(
        column![stem, neutral_number_badge(num, palette)]
            .spacing(2)
            .align_x(Alignment::Center),
    )
    .width(Length::Fixed(width))
    .align_x(Horizontal::Center)
    .into()
}

fn neutral_number_badge<'a>(num: &'static str, palette: ThemePalette) -> Element<'a, Message> {
    container(
        text(num)
            .size(10)
            .font(FONT_MONO_SEMIBOLD)
            .color(palette.text_primary),
    )
    .width(Length::Fixed(18.0))
    .height(Length::Fixed(18.0))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_| container::Style {
        background: Some(Background::Color(palette.muted_bg)),
        border: Border {
            color: palette.border,
            width: 1.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    })
    .into()
}

fn pill_visual_replica<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    let lock_capsule = container(
        row![
            replica_lock_segment(IconKind::ShieldAlert, true, palette),
            replica_lock_segment(IconKind::Lock, false, palette),
            replica_lock_segment(IconKind::ShieldCheck, false, palette),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(28.0))
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let status_zone = container(lock_capsule)
        .width(Length::Fixed(SLOT_STATUS_WIDTH))
        .height(Length::Fill)
        .align_x(Alignment::Start)
        .align_y(Alignment::Center);

    let time_label = if app.config.show_seconds {
        format!("{:02}:00", app.config.focus_duration_mins)
    } else {
        format!("{}m", app.config.focus_duration_mins)
    };
    let time_zone = container(
        text(time_label)
            .size(CLOCK_FONT_SIZE)
            .font(FONT_MONO_SEMIBOLD)
            .color(palette.text_primary)
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center),
    )
    .width(Length::Fixed(SLOT_TIME_WIDTH))
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center);

    let play_bg = palette.focus_accent;
    let play_fg = contrast_fg(play_bg);
    let play_circle = container(
        canvas(PlayTriangleCanvas { color: play_fg })
            .width(Length::Fixed(14.0))
            .height(Length::Fixed(14.0)),
    )
    .width(Length::Fixed(30.0))
    .height(Length::Fixed(30.0))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_| container::Style {
        background: Some(Background::Color(play_bg)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 15.0.into(),
        },
        ..Default::default()
    });

    let advance_slot = container(play_circle)
        .width(Length::Fixed(SUBSLOT_ADVANCE_WIDTH))
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);

    let stop_slot = container(Space::new(
        Length::Fixed(SUBSLOT_STOP_WIDTH),
        Length::Fixed(24.0),
    ))
    .width(Length::Fixed(SUBSLOT_STOP_WIDTH))
    .height(Length::Fill);

    let utility_slot = container(
        row![
            container(icons::lucide(IconKind::PinOff, palette.text_muted, 13.5))
                .width(Length::Fixed(UTILITY_ICON_WIDTH))
                .height(Length::Fixed(UTILITY_ICON_WIDTH))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
            Space::new(Length::Fixed(UTILITY_ICON_GAP), Length::Shrink),
            container(icons::lucide(IconKind::Settings, palette.text_muted, 13.5))
                .width(Length::Fixed(UTILITY_ICON_WIDTH))
                .height(Length::Fixed(UTILITY_ICON_WIDTH))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        ]
        .spacing(0)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(SUBSLOT_UTILITY_WIDTH))
    .height(Length::Fill)
    .align_x(Alignment::End)
    .align_y(Alignment::Center);

    let right_zone = row![
        Space::new(Length::Fixed(RIGHT_AIR_GAP), Length::Shrink),
        advance_slot,
        Space::new(Length::Fixed(SUBSLOT_GAP), Length::Shrink),
        stop_slot,
        Space::new(Length::Fixed(SUBSLOT_UTILITY_GAP), Length::Shrink),
        utility_slot,
    ]
    .width(Length::Fixed(SLOT_RIGHT_WIDTH))
    .height(Length::Fill)
    .spacing(0)
    .align_y(Alignment::Center);

    let top_row = container(
        row![status_zone, time_zone, right_zone]
            .width(Length::Fill)
            .height(Length::Fill)
            .spacing(0)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([0, PILL_SIDE_PADDING as u16])
    .align_y(Alignment::Center);

    let horizon_layer = container(HorizonBar::view_with_inset(
        0.62,
        HorizonPhase::Focus,
        palette,
        1.0,
    ))
    .width(Length::Fill)
    .height(Length::Fill)
    .align_y(Alignment::End);

    let bg_layer = container(Space::new(Length::Fill, Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(bubble_solid_bg_style(palette, BUBBLE_CORNER_RADIUS));

    let border_layer = container(Space::new(Length::Fill, Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(bubble_border_overlay_style(
            palette,
            BUBBLE_CORNER_RADIUS,
            LockLevel::Level1,
        ));

    container(
        stack![bg_layer, border_layer, top_row, horizon_layer]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fixed(320.0))
    .height(Length::Fixed(52.0))
    .into()
}

fn replica_lock_segment<'a>(
    icon: IconKind,
    selected: bool,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let icon_color = if selected {
        palette.text_primary
    } else {
        palette.text_muted
    };
    container(icons::lucide(icon, icon_color, 13.0))
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: if selected {
                Some(Background::Color(palette.card_bg))
            } else {
                None
            },
            border: Border {
                color: if selected {
                    palette.border
                } else {
                    Color::TRANSPARENT
                },
                width: if selected { 1.0 } else { 0.0 },
                radius: 6.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn callout_card<'a>(
    num: &'static str,
    title: &'static str,
    desc: &'static str,
    palette: ThemePalette,
) -> Element<'a, Message> {
    container(
        column![
            row![
                neutral_number_badge(num, palette),
                text(title)
                    .size(12.5)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_primary),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
            text(desc)
                .size(11.5)
                .font(FONT_UI)
                .color(palette.text_muted),
        ]
        .spacing(6),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([11, 13])
    .style(shadcn_card_style(palette, 10.0))
    .into()
}

fn callout_card_hotkey<'a>(
    num: &'static str,
    title: &'static str,
    prefix: &'static str,
    hotkey: &str,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let kbd_cap = container(
        text(hotkey.to_string())
            .size(10.5)
            .font(FONT_MONO_SEMIBOLD)
            .color(palette.text_primary),
    )
    .padding([2, 6])
    .style(capsule_style(palette, 5.0));

    container(
        column![
            row![
                neutral_number_badge(num, palette),
                text(title)
                    .size(12.5)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_primary),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
            column![
                text(prefix)
                    .size(11.5)
                    .font(FONT_UI)
                    .color(palette.text_muted),
                kbd_cap,
            ]
            .spacing(4),
        ]
        .spacing(6),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([11, 13])
    .style(shadcn_card_style(palette, 10.0))
    .into()
}

fn step_optional_block<'a>(
    app: &'a HyperlockApp,
    state: &OnboardingState,
    lang: Lang,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let s = strings(lang);

    let levels_strip = container(
        row![
            level_pill(
                IconKind::ShieldAlert,
                s.onb_s3_lvl_soft,
                s.onb_s3_lvl_soft_hint,
                palette,
            ),
            Space::with_width(Length::Fill),
            level_pill(
                IconKind::Lock,
                s.onb_s3_lvl_firm,
                s.onb_s3_lvl_firm_hint,
                palette,
            ),
            Space::with_width(Length::Fill),
            level_pill(
                IconKind::ShieldCheck,
                s.onb_s3_lvl_vault,
                s.onb_s3_lvl_vault_hint,
                palette,
            ),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([8, 12])
    .style(capsule_style(palette, 9.0));

    let social_chip = category_chip(
        "social",
        s.onb_s3_cat_social,
        s.onb_s3_cat_social_sub,
        state.selected_presets.contains("social"),
        palette,
    );
    let streaming_chip = category_chip(
        "streaming",
        s.onb_s3_cat_streaming,
        s.onb_s3_cat_streaming_sub,
        state.selected_presets.contains("streaming"),
        palette,
    );
    let gaming_chip = category_chip(
        "gaming",
        s.onb_s3_cat_gaming,
        s.onb_s3_cat_gaming_sub,
        state.selected_presets.contains("gaming"),
        palette,
    );
    let news_chip = category_chip(
        "news",
        s.onb_s3_cat_news,
        s.onb_s3_cat_news_sub,
        state.selected_presets.contains("news"),
        palette,
    );

    let mut content = column![
        column![
            text(s.onb_s3_title)
                .size(20)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_primary),
            text(s.onb_s3_subtitle)
                .size(12.5)
                .font(FONT_UI)
                .color(palette.text_muted),
        ]
        .spacing(4),
        levels_strip,
        column![
            row![social_chip, streaming_chip].spacing(10),
            row![gaming_chip, news_chip].spacing(10),
        ]
        .spacing(10),
    ]
    .spacing(12);

    let has_selection = !state.selected_presets.is_empty();
    let needs_helper = hosts_helper_needs_setup(cfg!(target_os = "windows"), app.service_status);
    if has_selection && needs_helper {
        let action_btn: Element<'a, Message> = if app.service_action_in_progress {
            text(s.svc_processing)
                .size(11.5)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_muted)
                .into()
        } else {
            button(text(s.svc_enable).size(11.5).font(FONT_UI_SEMIBOLD))
                .padding([5, 11])
                .style(outline_button_style(palette, false))
                .on_press(Message::InstallWebBlockerService)
                .into()
        };

        let helper_notice = container(
            row![
                icons::lucide(IconKind::ShieldAlert, palette.paused_accent, 14.0),
                text(s.onb_s3_hosts_notice)
                    .size(11.5)
                    .font(FONT_UI)
                    .color(palette.text_primary)
                    .width(Length::Fill),
                action_btn,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 12])
        .style(move |_| container::Style {
            text_color: Some(palette.text_primary),
            background: Some(Background::Color(palette.card_bg)),
            border: Border {
                color: palette.paused_accent,
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        });

        content = content.push(helper_notice);
    }

    content.into()
}

fn level_pill<'a>(
    icon: IconKind,
    name: &'static str,
    hint: &'static str,
    palette: ThemePalette,
) -> Element<'a, Message> {
    row![
        icons::lucide(icon, palette.text_muted, 12.0),
        text(name)
            .size(11.5)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_primary),
        text(hint).size(11).font(FONT_UI).color(palette.text_muted),
    ]
    .spacing(5)
    .align_y(Alignment::Center)
    .into()
}

fn category_chip<'a>(
    preset_id: &'static str,
    short_label: &'static str,
    examples: &'static str,
    selected: bool,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let domain_count = find_preset(preset_id).map(|p| p.domains.len()).unwrap_or(0);
    let check_fg = contrast_fg(palette.focus_accent);

    let checkbox = container(if selected {
        Element::from(icons::lucide(IconKind::Check, check_fg, 11.0))
    } else {
        Element::from(Space::new(Length::Fixed(11.0), Length::Fixed(11.0)))
    })
    .width(Length::Fixed(18.0))
    .height(Length::Fixed(18.0))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_| container::Style {
        background: Some(Background::Color(if selected {
            palette.focus_accent
        } else {
            palette.canvas_bg
        })),
        border: Border {
            color: if selected {
                palette.focus_accent
            } else {
                palette.border
            },
            width: 1.0,
            radius: 5.0.into(),
        },
        ..Default::default()
    });

    button(
        row![
            checkbox,
            column![
                row![
                    text(short_label)
                        .size(13.5)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_primary),
                    Space::with_width(Length::Fill),
                    text(format!("{domain_count}"))
                        .size(11)
                        .font(FONT_MONO_SEMIBOLD)
                        .color(palette.text_muted),
                ]
                .align_y(Alignment::Center),
                text(examples)
                    .size(11.5)
                    .font(FONT_UI)
                    .color(palette.text_muted),
            ]
            .spacing(3)
            .width(Length::Fill),
        ]
        .spacing(11)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([13, 14])
    .style(move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered);
        let bg = if selected {
            palette.card_bg
        } else if hovered {
            palette.muted_bg
        } else {
            palette.card_bg
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: palette.text_primary,
            border: Border {
                color: if selected {
                    palette.focus_accent
                } else {
                    palette.border
                },
                width: if selected { 1.25 } else { 1.0 },
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        }
    })
    .on_press(Message::OnboardingTogglePreset(preset_id))
    .into()
}

fn step_config_map<'a>(lang: Lang, palette: ThemePalette) -> Element<'a, Message> {
    let s = strings(lang);

    let map_card = container(column![
        map_item_row(
            IconKind::Clock,
            s.onb_s4_b1_title,
            s.onb_s4_b1_desc,
            palette,
        ),
        hairline(palette),
        map_item_row(
            IconKind::Shield,
            s.onb_s4_b2_title,
            s.onb_s4_b2_desc,
            palette,
        ),
        hairline(palette),
        map_item_row(
            IconKind::Palette,
            s.onb_s4_b3_title,
            s.onb_s4_b3_desc,
            palette,
        ),
    ])
    .width(Length::Fill)
    .style(shadcn_card_style(palette, 12.0));

    let replay_hint = row![
        icons::lucide(IconKind::Info, palette.text_muted, 13.0),
        text(s.onb_s4_replay_hint)
            .size(11.5)
            .font(FONT_UI)
            .color(palette.text_muted),
    ]
    .spacing(7)
    .align_y(Alignment::Center);

    column![
        column![
            text(s.onb_s4_title)
                .size(20)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_primary),
            text(s.onb_s4_subtitle)
                .size(12.5)
                .font(FONT_UI)
                .color(palette.text_muted),
        ]
        .spacing(4),
        Space::with_height(Length::Fixed(4.0)),
        map_card,
        Space::with_height(Length::Fixed(2.0)),
        replay_hint,
    ]
    .spacing(10)
    .into()
}

fn map_item_row<'a>(
    icon: IconKind,
    title: &'static str,
    desc: &'static str,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let icon_badge = container(icons::lucide(icon, palette.text_primary, 15.0))
        .width(Length::Fixed(34.0))
        .height(Length::Fixed(34.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(capsule_style(palette, 8.0));

    container(
        row![
            icon_badge,
            column![
                text(title)
                    .size(13.5)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_primary),
                text(desc).size(12).font(FONT_UI).color(palette.text_muted),
            ]
            .spacing(3)
            .width(Length::Fill),
        ]
        .spacing(13)
        .align_y(Alignment::Center),
    )
    .padding([15, 16])
    .into()
}

fn hairline<'a>(palette: ThemePalette) -> Element<'a, Message> {
    container(Space::new(Length::Fill, Length::Fixed(1.0)))
        .style(hairline_divider_style(palette))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyperlock_config::default_focus_rule_with_targets;

    #[test]
    fn first_run_starts_with_zero_preselected_categories_and_applies_cleanly() {
        let mut cfg = AppConfig {
            onboarding_completed: false,
            ..AppConfig::default()
        };
        cfg.migrate_legacy_blocks();

        let mut state = OnboardingState::new(OnboardingMode::FirstRun, &cfg);
        assert!(state.selected_presets.is_empty());

        // 0 categories selected -> default-focus stays empty.
        assert!(!apply_onboarding_presets_to_config(
            &mut cfg,
            OnboardingMode::FirstRun,
            &state.selected_presets,
        ));
        assert!(cfg
            .default_focus_rule()
            .expect("default focus")
            .preset_ids
            .is_empty());

        // Select 2 categories -> attached to default-focus.
        state.toggle_preset("social");
        state.toggle_preset("gaming");
        assert!(apply_onboarding_presets_to_config(
            &mut cfg,
            OnboardingMode::FirstRun,
            &state.selected_presets,
        ));
        let rule = cfg.default_focus_rule().expect("default focus");
        assert_eq!(rule.preset_ids, vec!["gaming", "social"]);
    }

    #[test]
    fn replay_reflects_existing_presets_and_never_deletes_custom_rules_or_domains() {
        let mut focus_rule = default_focus_rule_with_targets(
            LockLevel::Level2,
            &["custom-site.com".to_string()],
            &["custom-app".to_string()],
        );
        attach_preset_to_rule(&mut focus_rule, "social");
        attach_preset_to_rule(&mut focus_rule, "adult");

        let mut cfg = AppConfig {
            onboarding_completed: true,
            block_rules: vec![focus_rule],
            ..AppConfig::default()
        };

        let mut state = OnboardingState::new(OnboardingMode::Replay, &cfg);
        assert_eq!(
            state.selected_presets,
            BTreeSet::from(["social".to_string()])
        );

        // Even if user unchecks all 4 chips in Replay, custom presets/domains stay untouched.
        state.toggle_preset("social");
        assert!(state.selected_presets.is_empty());
        assert!(!apply_onboarding_presets_to_config(
            &mut cfg,
            OnboardingMode::Replay,
            &state.selected_presets,
        ));
        let rule_after_zero = cfg.default_focus_rule().expect("default focus");
        assert_eq!(rule_after_zero.preset_ids, vec!["adult", "social"]);
        assert_eq!(rule_after_zero.domains, vec!["custom-site.com"]);
        assert_eq!(rule_after_zero.apps, vec!["custom-app"]);

        // Selecting an additional category attaches it while preserving everything else.
        state.toggle_preset("news");
        assert!(apply_onboarding_presets_to_config(
            &mut cfg,
            OnboardingMode::Replay,
            &state.selected_presets,
        ));
        let rule_after_add = cfg.default_focus_rule().expect("default focus");
        assert_eq!(rule_after_add.preset_ids, vec!["adult", "news", "social"]);
        assert_eq!(rule_after_add.domains, vec!["custom-site.com"]);
        assert_eq!(rule_after_add.apps, vec!["custom-app"]);
    }

    #[test]
    fn hosts_helper_setup_notice_only_triggers_on_windows_when_service_not_active() {
        assert!(hosts_helper_needs_setup(true, ServiceStatus::NotInstalled));
        assert!(hosts_helper_needs_setup(
            true,
            ServiceStatus::InstalledStopped
        ));
        assert!(!hosts_helper_needs_setup(true, ServiceStatus::Active));
        assert!(!hosts_helper_needs_setup(
            false,
            ServiceStatus::NotInstalled
        ));
    }
}
