use std::collections::BTreeSet;

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{button, canvas, column, container, mouse_area, row, stack, text, Space};
use iced::{window, Alignment, Background, Border, Color, Element, Length, Shadow};

use hyperlock_config::{find_preset, AppConfig, DEFAULT_FOCUS_RULE_ID};
use hyperlock_core::blocking::{
    attach_preset_to_rule, detach_preset_from_rule, BlockRule, RuleMode,
};
use hyperlock_core::LockLevel;
use hyperlock_platform::ServiceStatus;

use crate::app::{HyperlockApp, Message};
use crate::i18n::{
    fmt_onb_s2_c4_desc, fmt_onb_s3_btn_protect, fmt_onb_step_progress, strings, Lang,
};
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
    let mut progress_bars = row![].spacing(4).align_y(Alignment::Center);
    for idx in 1..=4 {
        let filled = idx <= step_num;
        let bar_color = if filled {
            palette.focus_accent
        } else {
            palette.muted_bg
        };
        progress_bars = progress_bars.push(
            container(Space::new(Length::Fixed(18.0), Length::Fixed(4.0))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(bar_color)),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 2.0.into(),
                    },
                    ..Default::default()
                }
            }),
        );
    }

    let step_badge = container(
        text(fmt_onb_step_progress(step_num, 4))
            .size(11)
            .font(FONT_MONO_SEMIBOLD)
            .color(palette.text_muted),
    )
    .padding([2, 7])
    .style(capsule_style(palette, 6.0));

    let header = container(
        row![
            mouse_area(
                row![
                    icons::lucide(IconKind::ShieldCheck, palette.focus_accent, 15.0),
                    text(s.onb_header_title)
                        .size(14)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_primary),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .on_press(Message::DragWindow(window_id)),
            progress_bars,
            step_badge,
            button(text(s.onb_skip).size(12).font(FONT_UI_MEDIUM))
                .padding([5, 9])
                .style(ghost_button_style(palette))
                .on_press(Message::OnboardingSkip),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(48.0))
    .padding([0, 18])
    .align_y(Alignment::Center);

    let body_content: Element<'a, Message> = match state.step {
        OnboardingStep::FocusCycle => step_focus_cycle(state, lang, palette),
        OnboardingStep::PillAnatomy => step_pill_anatomy(app, lang, palette),
        OnboardingStep::OptionalBlock => step_optional_block(app, state, lang, palette),
        OnboardingStep::ConfigMap => step_config_map(lang, palette),
    };

    let body = container(body_content)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([18, 22]);

    let back_btn: Element<'a, Message> = if state.step.prev().is_some() {
        button(text(s.onb_back).size(12).font(FONT_UI_MEDIUM))
            .padding([7, 14])
            .style(outline_button_style(palette, false))
            .on_press(Message::OnboardingBack)
            .into()
    } else {
        Space::with_width(Length::Shrink).into()
    };

    let primary_btn: Element<'a, Message> = match state.step {
        OnboardingStep::FocusCycle | OnboardingStep::PillAnatomy => {
            button(text(s.onb_next).size(12).font(FONT_UI_SEMIBOLD))
                .padding([7, 16])
                .style(neutral_primary_button_style(palette, 8.0))
                .on_press(Message::OnboardingNext)
                .into()
        }
        OnboardingStep::OptionalBlock => {
            let count = state.selected_presets.len();
            let label = if count == 0 {
                s.onb_s3_btn_timer_only.to_string()
            } else {
                fmt_onb_s3_btn_protect(lang, count)
            };
            let btn_style = if count == 0 {
                neutral_primary_button_style(palette, 8.0)
            } else {
                neutral_primary_button_style(palette, 8.0)
            };
            button(text(label).size(12).font(FONT_UI_SEMIBOLD))
                .padding([7, 16])
                .style(btn_style)
                .on_press(Message::OnboardingNext)
                .into()
        }
        OnboardingStep::ConfigMap => {
            let label = match state.mode {
                OnboardingMode::FirstRun => s.onb_finish_first_run,
                OnboardingMode::Replay => s.onb_finish_replay,
            };
            let fg = contrast_fg(palette.focus_accent);
            button(text(label).size(12).font(FONT_UI_SEMIBOLD).color(fg))
                .padding([7, 18])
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
    .height(Length::Fixed(52.0))
    .padding([0, 18])
    .align_y(Alignment::Center);

    container(column![
        header,
        hairline(palette),
        body,
        hairline(palette),
        footer,
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(solid_shell_style(palette, 0.0))
    .into()
}

fn step_focus_cycle<'a>(
    state: &OnboardingState,
    lang: Lang,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let s = strings(lang);
    let sim = state.sim_state;

    let states_row = row![
        sim_state_pill(
            s.onb_s1_pomodoro,
            TourCycleSimState::Pomodoro,
            sim,
            palette.focus_accent,
            palette,
        ),
        sim_state_pill(
            s.onb_s1_flow,
            TourCycleSimState::Flow,
            sim,
            palette.flow_accent,
            palette,
        ),
        sim_state_pill(
            s.onb_s1_short_break,
            TourCycleSimState::ShortBreak,
            sim,
            palette.break_accent,
            palette,
        ),
        sim_state_pill(
            s.onb_s1_long_break,
            TourCycleSimState::LongBreak,
            sim,
            palette.long_break_accent,
            palette,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let (active_title, active_color, active_desc, active_badge) = match sim {
        TourCycleSimState::Pomodoro => (
            s.onb_s1_pomodoro,
            palette.focus_accent,
            s.onb_s1_desc_pomodoro,
            "45:00",
        ),
        TourCycleSimState::Flow => (
            s.onb_s1_flow,
            palette.flow_accent,
            s.onb_s1_desc_flow,
            "+12:00",
        ),
        TourCycleSimState::ShortBreak => (
            s.onb_s1_short_break,
            palette.break_accent,
            s.onb_s1_desc_short_break,
            "10:00",
        ),
        TourCycleSimState::LongBreak => (
            s.onb_s1_long_break,
            palette.long_break_accent,
            s.onb_s1_desc_long_break,
            "20:00",
        ),
    };

    let dot = container(Space::new(Length::Fixed(10.0), Length::Fixed(10.0))).style(move |_| {
        container::Style {
            background: Some(Background::Color(active_color)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 5.0.into(),
            },
            ..Default::default()
        }
    });

    let preview_card = container(
        column![
            row![
                dot,
                text(active_title)
                    .size(14)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_primary)
                    .width(Length::Fill),
                container(
                    text(active_badge)
                        .size(12)
                        .font(FONT_MONO_SEMIBOLD)
                        .color(active_color),
                )
                .padding([3, 8])
                .style(capsule_style(palette, 6.0)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(active_desc)
                .size(13)
                .font(FONT_UI)
                .color(palette.text_muted),
            HorizonBar::view(
                0.68,
                match sim {
                    TourCycleSimState::Pomodoro => HorizonPhase::Focus,
                    TourCycleSimState::Flow => HorizonPhase::FlowExtension,
                    TourCycleSimState::ShortBreak => HorizonPhase::ShortBreak,
                    TourCycleSimState::LongBreak => HorizonPhase::LongBreak,
                },
                palette
            ),
        ]
        .spacing(12),
    )
    .width(Length::Fill)
    .padding([16, 16])
    .style(move |_| container::Style {
        text_color: Some(palette.text_primary),
        background: Some(Background::Color(palette.card_bg)),
        border: Border {
            color: active_color,
            width: 1.5,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
    });

    column![
        text(s.onb_s1_title)
            .size(18)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_primary),
        text(s.onb_s1_subtitle)
            .size(13)
            .font(FONT_UI)
            .color(palette.text_muted),
        Space::with_height(Length::Fixed(4.0)),
        text(s.onb_s1_no_pause_note)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_muted),
        states_row,
        preview_card,
    ]
    .spacing(10)
    .into()
}

fn sim_state_pill<'a>(
    label: &'static str,
    target: TourCycleSimState,
    active: TourCycleSimState,
    accent: Color,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = target == active;
    let dot = container(Space::new(Length::Fixed(8.0), Length::Fixed(8.0))).style(move |_| {
        container::Style {
            background: Some(Background::Color(accent)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        }
    });

    button(
        row![
            dot,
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
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([8, 10])
    .style(move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if selected {
                palette.card_bg
            } else if hovered {
                palette.tonal_hover
            } else {
                palette.muted_bg
            })),
            text_color: palette.text_primary,
            border: Border {
                color: if selected { accent } else { palette.border },
                width: if selected { 1.5 } else { 1.0 },
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        }
    })
    .on_press(Message::OnboardingSelectSimState(target))
    .into()
}

fn step_pill_anatomy<'a>(
    app: &'a HyperlockApp,
    lang: Lang,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let s = strings(lang);
    let replica = pill_visual_replica(app, palette);

    let showcase = container(replica)
        .width(Length::Fill)
        .padding([14, 12])
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .style(capsule_style(palette, 10.0));

    let c1 = callout_card(
        "1",
        s.onb_s2_c1_title,
        s.onb_s2_c1_desc,
        palette.focus_accent,
        palette,
    );
    let c2 = callout_card(
        "2",
        s.onb_s2_c2_title,
        s.onb_s2_c2_desc,
        palette.break_accent,
        palette,
    );
    let c3 = callout_card(
        "3",
        s.onb_s2_c3_title,
        s.onb_s2_c3_desc,
        palette.flow_accent,
        palette,
    );
    let c4 = callout_card_owned(
        "4",
        s.onb_s2_c4_title,
        fmt_onb_s2_c4_desc(lang, &app.config.brain_dump_hotkey),
        palette.paused_accent,
        palette,
    );

    column![
        text(s.onb_s2_title)
            .size(18)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_primary),
        text(s.onb_s2_subtitle)
            .size(12.5)
            .font(FONT_UI)
            .color(palette.text_muted),
        showcase,
        row![c1, c2].spacing(8),
        row![c3, c4].spacing(8),
    ]
    .spacing(9)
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

    let horizon_layer = container(HorizonBar::view(0.62, HorizonPhase::Focus, palette))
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
    accent: Color,
    palette: ThemePalette,
) -> Element<'a, Message> {
    callout_card_owned(num, title, desc.to_string(), accent, palette)
}

fn callout_card_owned<'a>(
    num: &'static str,
    title: &'static str,
    desc: String,
    accent: Color,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let badge_fg = contrast_fg(accent);
    let badge = container(text(num).size(10).font(FONT_MONO_SEMIBOLD).color(badge_fg))
        .width(Length::Fixed(18.0))
        .height(Length::Fixed(18.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(accent)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        });

    container(
        column![
            row![
                badge,
                text(title)
                    .size(12)
                    .font(FONT_UI_SEMIBOLD)
                    .color(palette.text_primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            text(desc)
                .size(11.5)
                .font(FONT_UI)
                .color(palette.text_muted),
        ]
        .spacing(5),
    )
    .width(Length::Fill)
    .height(Length::Fixed(86.0))
    .padding([10, 12])
    .style(shadcn_card_style(palette, 9.0))
    .into()
}

fn step_optional_block<'a>(
    app: &'a HyperlockApp,
    state: &OnboardingState,
    lang: Lang,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let s = strings(lang);

    let levels_ref = container(
        text(s.onb_s3_levels_line)
            .size(11.5)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_muted),
    )
    .width(Length::Fill)
    .padding([8, 11])
    .style(capsule_style(palette, 8.0));

    let social_chip = category_chip(
        "social",
        s.onb_s3_cat_social,
        state.selected_presets.contains("social"),
        lang,
        palette,
    );
    let streaming_chip = category_chip(
        "streaming",
        s.onb_s3_cat_streaming,
        state.selected_presets.contains("streaming"),
        lang,
        palette,
    );
    let gaming_chip = category_chip(
        "gaming",
        s.onb_s3_cat_gaming,
        state.selected_presets.contains("gaming"),
        lang,
        palette,
    );
    let news_chip = category_chip(
        "news",
        s.onb_s3_cat_news,
        state.selected_presets.contains("news"),
        lang,
        palette,
    );

    let mut content = column![
        text(s.onb_s3_title)
            .size(18)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_primary),
        text(s.onb_s3_subtitle)
            .size(13)
            .font(FONT_UI)
            .color(palette.text_muted),
        levels_ref,
        row![social_chip, streaming_chip].spacing(8),
        row![gaming_chip, news_chip].spacing(8),
    ]
    .spacing(10);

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
                .padding([5, 10])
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
            .spacing(8)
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
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        });

        content = content.push(helper_notice);
    }

    content.into()
}

fn category_chip<'a>(
    preset_id: &'static str,
    short_label: &'static str,
    selected: bool,
    lang: Lang,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let preset_opt = find_preset(preset_id);
    let desc = preset_opt
        .map(|p| match lang {
            Lang::Es => p.description_es,
            Lang::En => p.description_en,
        })
        .unwrap_or("");
    let domain_count = preset_opt.map(|p| p.domains.len()).unwrap_or(0);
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
            palette.muted_bg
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
                        .size(13)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_primary),
                    Space::with_width(Length::Fill),
                    text(format!("{domain_count}"))
                        .size(11)
                        .font(FONT_MONO_SEMIBOLD)
                        .color(palette.text_muted),
                ]
                .align_y(Alignment::Center),
                text(desc).size(11).font(FONT_UI).color(palette.text_muted),
            ]
            .spacing(3)
            .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([11, 12])
    .style(move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if selected || hovered {
                palette.card_bg
            } else {
                palette.muted_bg
            })),
            text_color: palette.text_primary,
            border: Border {
                color: if selected {
                    palette.focus_accent
                } else {
                    palette.border
                },
                width: if selected { 1.5 } else { 1.0 },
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
            palette.focus_accent,
            s.onb_s4_b1_title,
            s.onb_s4_b1_desc,
            palette,
        ),
        hairline(palette),
        map_item_row(
            IconKind::Shield,
            palette.break_accent,
            s.onb_s4_b2_title,
            s.onb_s4_b2_desc,
            palette,
        ),
        hairline(palette),
        map_item_row(
            IconKind::Palette,
            palette.flow_accent,
            s.onb_s4_b3_title,
            s.onb_s4_b3_desc,
            palette,
        ),
    ])
    .width(Length::Fill)
    .style(shadcn_card_style(palette, 10.0));

    column![
        text(s.onb_s4_title)
            .size(18)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_primary),
        text(s.onb_s4_subtitle)
            .size(13)
            .font(FONT_UI)
            .color(palette.text_muted),
        Space::with_height(Length::Fixed(6.0)),
        map_card,
    ]
    .spacing(10)
    .into()
}

fn map_item_row<'a>(
    icon: IconKind,
    accent: Color,
    title: &'static str,
    desc: &'static str,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let icon_badge = container(icons::lucide(icon, accent, 16.0))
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
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([14, 14])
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
