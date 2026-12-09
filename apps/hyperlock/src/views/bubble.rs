use std::time::Instant;

use iced::alignment::{Horizontal, Vertical};
use iced::border::Radius;
use iced::widget::{button, canvas, container, mouse_area, row, stack, text, tooltip, Space};
use iced::{
    event, mouse, window, Alignment, Background, Border, Color, Element, Length, Point, Rectangle,
    Renderer, Shadow, Size, Theme,
};

use hyperlock_core::{BreakKind, LockLevel, TimerState};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    bubble_border_overlay_style, bubble_border_spec, bubble_solid_bg_style, capsule_style,
    contrast_fg, flow_break_circle_style, header_icon_button_style, neutral_primary_button_style,
    pill_cta_button_style, pin_button_style, primary_button_style, segmented_pill_style,
    tooltip_box_style, ThemePalette, BUBBLE_CORNER_RADIUS, FONT_MONO_SEMIBOLD, FONT_UI_MEDIUM,
    FONT_UI_SEMIBOLD, STRICT_WARNING_AMBER,
};
use crate::ui::icons::{self, IconKind};
use crate::updater::UpdateStatus;
use crate::views::horizon_bar::{HorizonBar, HorizonPhase};
use crate::views::transitions::{
    bottom_glow_gradient_stops, bottom_glow_rect_and_radius, transient_wash,
};

pub const PILL_SIDE_PADDING: f32 = 10.0;
pub const SLOT_STATUS_WIDTH: f32 = 110.0;
pub const SLOT_TIME_WIDTH: f32 = 80.0;
pub const SLOT_RIGHT_WIDTH: f32 = 110.0;
pub const RIGHT_AIR_GAP: f32 = 2.0;
pub const SUBSLOT_ADVANCE_WIDTH: f32 = 34.0;
pub const SUBSLOT_GAP: f32 = 4.0;
pub const SUBSLOT_STOP_WIDTH: f32 = 20.0;
pub const SUBSLOT_UTILITY_GAP: f32 = 4.0;
pub const SUBSLOT_UTILITY_WIDTH: f32 = 46.0;
pub const UTILITY_ICON_WIDTH: f32 = 22.0;
pub const UTILITY_ICON_GAP: f32 = 2.0;
pub const CLOCK_FONT_SIZE: f32 = 16.0;

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let now = Instant::now();
    let palette = app.palette;
    let level = app.timer.lock_level();
    let (_, border_width) = bubble_border_spec(palette, level);
    let wash = transient_wash(app.active_transition.as_ref(), now);

    let body = pill_grid_layout(app, palette, border_width);

    let bg_layer = container(Space::new(Length::Fill, Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(0)
        .style(bubble_solid_bg_style(palette, BUBBLE_CORNER_RADIUS));

    let glow_layer = canvas(GlowCanvas { wash, border_width })
        .width(Length::Fill)
        .height(Length::Fill);

    let border_layer = container(Space::new(Length::Fill, Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(0)
        .style(bubble_border_overlay_style(
            palette,
            BUBBLE_CORNER_RADIUS,
            level,
        ));

    mouse_area(
        stack![bg_layer, glow_layer, border_layer, body]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_press(Message::DragWindow(window_id))
    .into()
}

fn format_mm_ss(total_secs: u64) -> String {
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

fn semantic_dot<'a>(color: Color) -> Element<'a, Message> {
    container(Space::new(Length::Fixed(7.0), Length::Fixed(7.0)))
        .style(move |_theme| container::Style {
            background: Some(Background::Color(color)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 3.5.into(),
            },
            text_color: None,
            shadow: Shadow::default(),
        })
        .into()
}

fn pin_button<'a>(
    app: &HyperlockApp,
    s: &crate::i18n::Strings,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let icon_color = if app.is_pinned {
        palette.text_primary
    } else {
        palette.text_muted
    };

    icon_tooltip(
        button(
            container(icons::icon(
                if app.is_pinned {
                    IconKind::Pin
                } else {
                    IconKind::PinOff
                },
                app.is_pinned,
                icon_color,
                14.0,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
        )
        .width(Length::Fixed(UTILITY_ICON_WIDTH))
        .height(Length::Fixed(UTILITY_ICON_WIDTH))
        .padding(0)
        .style(pin_button_style(palette, app.is_pinned))
        .on_press(Message::TogglePin),
        if app.is_pinned {
            s.bubble_unpin_tip
        } else {
            s.bubble_pin_tip
        },
        tooltip::Position::Left,
        palette,
    )
}

fn settings_button<'a>(
    app: &HyperlockApp,
    s: &crate::i18n::Strings,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let has_pending_update = matches!(
        app.update_status,
        UpdateStatus::Available(_) | UpdateStatus::Downloaded { .. }
    );
    let show_whats_new_dot = matches!(app.timer.state(), TimerState::Idle) && app.has_unseen_update;

    let gear_icon = container(icons::icon(
        IconKind::Settings,
        has_pending_update,
        if has_pending_update {
            palette.focus_accent
        } else {
            palette.text_muted
        },
        14.0,
    ))
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center);

    let button_content: Element<'a, Message> = if show_whats_new_dot {
        let dot = container(Space::new(Length::Fixed(5.0), Length::Fixed(5.0))).style(move |_| {
            container::Style {
                background: Some(Background::Color(palette.focus_accent)),
                border: Border {
                    color: palette.canvas_bg,
                    width: 1.0,
                    radius: 3.5.into(),
                },
                ..Default::default()
            }
        });
        let dot_overlay = container(dot)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(2)
            .align_x(Alignment::End)
            .align_y(Alignment::Start);
        stack![gear_icon, dot_overlay]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    } else {
        gear_icon.into()
    };

    let tip = if has_pending_update {
        s.bubble_settings_update_tip
    } else if show_whats_new_dot {
        s.bubble_settings_whats_new_tip
    } else {
        s.bubble_settings_tip
    };

    icon_tooltip(
        button(button_content)
            .width(Length::Fixed(UTILITY_ICON_WIDTH))
            .height(Length::Fixed(UTILITY_ICON_WIDTH))
            .padding(0)
            .style(header_icon_button_style(palette, has_pending_update))
            .on_press(Message::OpenConfigurator),
        tip,
        tooltip::Position::Left,
        palette,
    )
}

fn stop_square_button<'a>(s: &crate::i18n::Strings, palette: ThemePalette) -> Element<'a, Message> {
    icon_tooltip(
        button(
            container(icons::lucide(
                IconKind::StopSquare,
                palette.text_muted,
                11.5,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
        )
        .width(Length::Fixed(SUBSLOT_STOP_WIDTH))
        .height(Length::Fixed(22.0))
        .padding(0)
        .style(header_icon_button_style(palette, false))
        .on_press(Message::StopSession),
        s.bubble_stop_tip,
        tooltip::Position::Left,
        palette,
    )
}

fn skip_break_button<'a>(s: &crate::i18n::Strings, palette: ThemePalette) -> Element<'a, Message> {
    icon_tooltip(
        button(
            container(icons::lucide(
                IconKind::SkipForward,
                palette.text_muted,
                13.0,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
        )
        .width(Length::Fixed(SUBSLOT_STOP_WIDTH))
        .height(Length::Fixed(22.0))
        .padding(0)
        .style(header_icon_button_style(palette, false))
        .on_press(Message::SkipBreak),
        s.bubble_skip_tip,
        tooltip::Position::Left,
        palette,
    )
}

fn high_contrast_coffee_button<'a>(
    s: &crate::i18n::Strings,
    palette: ThemePalette,
) -> Element<'a, Message> {
    icon_tooltip(
        button(
            container(icons::icon(IconKind::Coffee, true, palette.accent_fg, 14.5))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(30.0))
        .height(Length::Fixed(30.0))
        .padding(0)
        .style(neutral_primary_button_style(palette, 15.0))
        .on_press(Message::FinishToBreak),
        s.bubble_break_btn,
        tooltip::Position::Left,
        palette,
    )
}

fn subtle_coffee_button<'a>(
    s: &crate::i18n::Strings,
    palette: ThemePalette,
) -> Element<'a, Message> {
    icon_tooltip(
        button(
            container(icons::lucide(IconKind::Coffee, palette.text_primary, 14.0))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(30.0))
        .height(Length::Fixed(30.0))
        .padding(0)
        .style(flow_break_circle_style(palette))
        .on_press(Message::FinishToBreak),
        s.bubble_break_btn,
        tooltip::Position::Left,
        palette,
    )
}

fn pill_grid_layout<'a>(
    app: &'a HyperlockApp,
    palette: ThemePalette,
    border_width: f32,
) -> Element<'a, Message> {
    let state = app.timer.state();
    let lang = app.lang();
    let s = crate::i18n::strings(lang);
    let hovered = app.bubble_hovered;

    let strict_reset_active = app.is_strict_break_notice_active();
    let strict_reminder_active = app.is_strict_reminder_notice_active();
    let strict_amber_active = strict_reset_active || strict_reminder_active;
    let flow_nudge_active =
        app.is_flow_nudge_notice_active() && matches!(state, TimerState::FlowExtension { .. });

    let current_level = app.timer.lock_level();
    let level_icon = match current_level {
        LockLevel::Level1 => IconKind::ShieldAlert,
        LockLevel::Level2 => IconKind::Lock,
        LockLevel::Level3 => IconKind::ShieldCheck,
    };

    // --- 1. Zona Estado (110 px, alineado a la izquierda) ---
    let status_zone_inner: Element<'a, Message> = match state {
        TimerState::Idle => container(
            row![
                lock_icon_segment(
                    s.lock_l1_tip,
                    IconKind::ShieldAlert,
                    LockLevel::Level1,
                    current_level,
                    palette,
                ),
                lock_icon_segment(
                    s.lock_l2_tip,
                    IconKind::Lock,
                    LockLevel::Level2,
                    current_level,
                    palette,
                ),
                lock_icon_segment(
                    s.lock_l3_tip,
                    IconKind::ShieldCheck,
                    LockLevel::Level3,
                    current_level,
                    palette,
                ),
            ]
            .spacing(2)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(28.0))
        .padding(2)
        .style(capsule_style(palette, 8.0))
        .into(),

        TimerState::Focus { .. } => icon_tooltip(
            container(
                row![
                    semantic_dot(palette.focus_accent),
                    icons::icon(level_icon, true, palette.text_muted, 14.5),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([0, 3]),
            crate::i18n::lock_level_label(lang, current_level),
            tooltip::Position::Right,
            palette,
        ),

        TimerState::FlowExtension { .. } => {
            if flow_nudge_active {
                container(
                    row![
                        semantic_dot(palette.flow_accent),
                        text(s.bubble_flow_nudge_short)
                            .size(11)
                            .font(FONT_UI_SEMIBOLD)
                            .color(palette.flow_accent),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([0, 3])
                .into()
            } else {
                icon_tooltip(
                    container(
                        row![
                            semantic_dot(palette.flow_accent),
                            icons::icon(level_icon, true, palette.text_muted, 14.5),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([0, 3]),
                    crate::i18n::lock_level_label(lang, current_level),
                    tooltip::Position::Right,
                    palette,
                )
            }
        }

        TimerState::CircuitBreaker { .. } => icon_tooltip(
            container(
                row![
                    semantic_dot(STRICT_WARNING_AMBER),
                    icons::icon(level_icon, true, palette.text_muted, 14.5),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([0, 3]),
            crate::i18n::lock_level_label(lang, current_level),
            tooltip::Position::Right,
            palette,
        ),

        TimerState::AwaitingDecision { next_break } => {
            let break_color = match next_break {
                BreakKind::Short => palette.break_accent,
                BreakKind::Long => palette.long_break_accent,
            };
            container(
                row![
                    semantic_dot(break_color),
                    text(s.bubble_break_btn)
                        .size(11)
                        .font(FONT_UI_SEMIBOLD)
                        .color(break_color),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([0, 3])
            .into()
        }

        TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => {
            let break_color = if strict_amber_active {
                STRICT_WARNING_AMBER
            } else if matches!(state, TimerState::LongBreak { .. }) {
                palette.long_break_accent
            } else {
                palette.break_accent
            };
            if strict_reset_active {
                container(
                    row![
                        semantic_dot(STRICT_WARNING_AMBER),
                        text(s.bubble_strict_reset)
                            .size(10)
                            .font(FONT_UI_SEMIBOLD)
                            .color(STRICT_WARNING_AMBER),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding([0, 3])
                .into()
            } else if strict_reminder_active {
                container(
                    row![
                        semantic_dot(STRICT_WARNING_AMBER),
                        icons::icon(IconKind::Coffee, true, STRICT_WARNING_AMBER, 13.5),
                        text(s.bubble_strict_reminder)
                            .size(10.5)
                            .font(FONT_UI_SEMIBOLD)
                            .color(STRICT_WARNING_AMBER),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding([0, 3])
                .into()
            } else {
                icon_tooltip(
                    container(
                        row![
                            semantic_dot(break_color),
                            icons::icon(IconKind::Coffee, true, break_color, 14.5),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([0, 3]),
                    s.bubble_break_btn,
                    tooltip::Position::Right,
                    palette,
                )
            }
        }
    };

    let status_zone = container(status_zone_inner)
        .width(Length::Fixed(SLOT_STATUS_WIDTH))
        .height(Length::Fill)
        .padding(0)
        .align_x(Alignment::Start)
        .align_y(Alignment::Center)
        .clip(true);

    // --- 2. Zona Tiempo (80 px, alineado a la derecha exacto x = 200 px) ---
    let time_zone_inner: Element<'a, Message> = match state {
        TimerState::Idle => canvas(IdleClockCanvas {
            label: app.idle_clock_label(),
            palette,
        })
        .width(Length::Fixed(SLOT_TIME_WIDTH))
        .height(Length::Fixed(30.0))
        .into(),

        TimerState::AwaitingDecision { next_break } => {
            let break_color = match next_break {
                BreakKind::Short => palette.break_accent,
                BreakKind::Long => palette.long_break_accent,
            };
            let break_clock = format_mm_ss(app.timer.preview_next_break_secs());
            text(break_clock)
                .size(CLOCK_FONT_SIZE)
                .font(FONT_MONO_SEMIBOLD)
                .color(break_color)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .wrapping(text::Wrapping::None)
                .into()
        }

        _ => {
            let is_circuit_breaker = matches!(state, TimerState::CircuitBreaker { .. });
            let clock_color = if is_circuit_breaker || strict_amber_active {
                STRICT_WARNING_AMBER
            } else {
                palette.text_primary
            };
            text(app.timer.format_clock(app.config.show_seconds))
                .size(CLOCK_FONT_SIZE)
                .font(FONT_MONO_SEMIBOLD)
                .color(clock_color)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .wrapping(text::Wrapping::None)
                .into()
        }
    };

    let time_zone = container(time_zone_inner)
        .width(Length::Fixed(SLOT_TIME_WIDTH))
        .height(Length::Fill)
        .padding(0)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);

    // --- 3. Zona Derecha (110 px exactos: 2 | 34 | 4 | 20 | 4 | 46) ---
    let advance_widget: Element<'a, Message> = match state {
        TimerState::Idle => {
            let play_bg = palette.focus_accent;
            let play_fg = contrast_fg(play_bg);
            icon_tooltip(
                button(
                    container(
                        canvas(PlayTriangleCanvas { color: play_fg })
                            .width(Length::Fixed(14.0))
                            .height(Length::Fixed(14.0)),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fixed(30.0))
                .height(Length::Fixed(30.0))
                .padding(0)
                .style(primary_button_style(palette, 15.0, Some(play_bg)))
                .on_press(Message::StartSession),
                s.bubble_start_tip,
                tooltip::Position::Left,
                palette,
            )
        }
        TimerState::Focus { .. } => {
            if hovered {
                icon_tooltip(
                    button(
                        container(
                            text("+5m")
                                .size(10.5)
                                .font(FONT_MONO_SEMIBOLD)
                                .wrapping(text::Wrapping::None),
                        )
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fixed(SUBSLOT_ADVANCE_WIDTH))
                    .height(Length::Fixed(22.0))
                    .padding(0)
                    .style(pill_cta_button_style(palette, 6.0))
                    .on_press(Message::ExtendFiveMinutes),
                    s.bubble_extend_tip,
                    tooltip::Position::Left,
                    palette,
                )
            } else {
                Space::new(Length::Fixed(SUBSLOT_ADVANCE_WIDTH), Length::Fixed(30.0)).into()
            }
        }
        TimerState::FlowExtension { .. } => {
            if flow_nudge_active {
                high_contrast_coffee_button(s, palette)
            } else if hovered {
                subtle_coffee_button(s, palette)
            } else {
                Space::new(Length::Fixed(SUBSLOT_ADVANCE_WIDTH), Length::Fixed(30.0)).into()
            }
        }
        TimerState::CircuitBreaker { .. } => {
            if hovered {
                subtle_coffee_button(s, palette)
            } else {
                Space::new(Length::Fixed(SUBSLOT_ADVANCE_WIDTH), Length::Fixed(30.0)).into()
            }
        }
        TimerState::AwaitingDecision { .. } => high_contrast_coffee_button(s, palette),
        TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => {
            Space::new(Length::Fixed(SUBSLOT_ADVANCE_WIDTH), Length::Fixed(30.0)).into()
        }
    };

    let advance_slot = container(advance_widget)
        .width(Length::Fixed(SUBSLOT_ADVANCE_WIDTH))
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);

    let stop_widget: Element<'a, Message> = match state {
        TimerState::Idle => {
            Space::new(Length::Fixed(SUBSLOT_STOP_WIDTH), Length::Fixed(22.0)).into()
        }
        TimerState::Focus { .. } | TimerState::CircuitBreaker { .. } => {
            if hovered {
                stop_square_button(s, palette)
            } else {
                Space::new(Length::Fixed(SUBSLOT_STOP_WIDTH), Length::Fixed(22.0)).into()
            }
        }
        TimerState::FlowExtension { .. } => {
            if flow_nudge_active || hovered {
                stop_square_button(s, palette)
            } else {
                Space::new(Length::Fixed(SUBSLOT_STOP_WIDTH), Length::Fixed(22.0)).into()
            }
        }
        TimerState::AwaitingDecision { .. } => stop_square_button(s, palette),
        TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => {
            if hovered {
                skip_break_button(s, palette)
            } else {
                Space::new(Length::Fixed(SUBSLOT_STOP_WIDTH), Length::Fixed(22.0)).into()
            }
        }
    };

    let stop_slot = container(stop_widget)
        .width(Length::Fixed(SUBSLOT_STOP_WIDTH))
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);

    let utility_widget: Element<'a, Message> = match state {
        TimerState::AwaitingDecision { .. } => button(
            container(
                text(s.bubble_flow_btn)
                    .size(10.5)
                    .font(FONT_UI_SEMIBOLD)
                    .wrapping(text::Wrapping::None),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
        )
        .width(Length::Fixed(SUBSLOT_UTILITY_WIDTH))
        .height(Length::Fixed(22.0))
        .padding(0)
        .style(pill_cta_button_style(palette, 6.0))
        .on_press(Message::ContinueFlow)
        .into(),

        TimerState::Idle => row![
            pin_button(app, s, palette),
            Space::new(Length::Fixed(UTILITY_ICON_GAP), Length::Shrink),
            settings_button(app, s, palette),
        ]
        .spacing(0)
        .align_y(Alignment::Center)
        .into(),

        _ => {
            if hovered {
                row![
                    pin_button(app, s, palette),
                    Space::new(Length::Fixed(UTILITY_ICON_GAP), Length::Shrink),
                    settings_button(app, s, palette),
                ]
                .spacing(0)
                .align_y(Alignment::Center)
                .into()
            } else {
                Space::new(Length::Fixed(SUBSLOT_UTILITY_WIDTH), Length::Fixed(22.0)).into()
            }
        }
    };

    let utility_slot = container(utility_widget)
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

    // --- Barra inferior HorizonBar (insertada dentro del borde exterior para no pisarlo) ---
    let bottom_bar: Element<'a, Message> = match state {
        TimerState::Idle => Space::new(Length::Fill, Length::Shrink).into(),
        TimerState::AwaitingDecision { next_break } => {
            let phase = match next_break {
                BreakKind::Short => HorizonPhase::ShortBreak,
                BreakKind::Long => HorizonPhase::LongBreak,
            };
            HorizonBar::view_with_inset(1.0, phase, palette, border_width)
        }
        _ => {
            let phase = if strict_amber_active {
                HorizonPhase::CircuitBreaker
            } else {
                match state {
                    TimerState::Idle => HorizonPhase::Focus,
                    TimerState::Focus { .. } => HorizonPhase::Focus,
                    TimerState::AwaitingDecision { next_break } => match next_break {
                        BreakKind::Short => HorizonPhase::ShortBreak,
                        BreakKind::Long => HorizonPhase::LongBreak,
                    },
                    TimerState::FlowExtension { .. } => HorizonPhase::FlowExtension,
                    TimerState::CircuitBreaker { .. } => HorizonPhase::CircuitBreaker,
                    TimerState::ShortBreak { .. } => HorizonPhase::ShortBreak,
                    TimerState::LongBreak { .. } => HorizonPhase::LongBreak,
                }
            };
            HorizonBar::view_with_inset(app.timer.progress_ratio(), phase, palette, border_width)
        }
    };

    let horizon_layer = container(bottom_bar)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(0)
        .align_y(Alignment::End);

    mouse_area(
        stack![top_row, horizon_layer]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_enter(Message::BubbleHovered(true))
    .on_exit(Message::BubbleHovered(false))
    .into()
}

struct IdleClockCanvas {
    label: String,
    palette: ThemePalette,
}

#[derive(Default)]
struct IdleClockState {
    hovered: bool,
}

impl canvas::Program<Message> for IdleClockCanvas {
    type State = IdleClockState;

    fn update(
        &self,
        state: &mut Self::State,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (event::Status, Option<Message>) {
        let over = cursor.is_over(bounds);
        if state.hovered != over {
            state.hovered = over;
        }
        if !over {
            return (event::Status::Ignored, None);
        }

        match ev {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                (event::Status::Captured, Some(Message::ToggleShowSeconds))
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
                    (event::Status::Captured, Some(Message::DialStep(1)))
                } else if dy < 0.0 {
                    (event::Status::Captured, Some(Message::DialStep(-1)))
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
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        if state.hovered {
            let pill = canvas::Path::rounded_rectangle(Point::ORIGIN, bounds.size(), 6.0.into());
            frame.fill(&pill, self.palette.muted_bg);
        }
        frame.fill_text(canvas::Text {
            content: self.label.clone(),
            position: Point::new(bounds.width / 2.0, bounds.height / 2.0 + 0.5),
            color: self.palette.text_primary,
            size: CLOCK_FONT_SIZE.into(),
            font: FONT_MONO_SEMIBOLD,
            horizontal_alignment: Horizontal::Center,
            vertical_alignment: Vertical::Center,
            ..canvas::Text::default()
        });
        vec![frame.into_geometry()]
    }
}

fn lock_icon_segment<'a>(
    tip: &'static str,
    icon: IconKind,
    level: LockLevel,
    active: LockLevel,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = level == active;
    let icon_color = if selected {
        palette.text_primary
    } else {
        palette.text_muted
    };

    let btn = button(
        container(icons::icon(icon, selected, icon_color, 13.5))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .width(Length::Fixed(24.0))
    .height(Length::Fixed(24.0))
    .padding(0)
    .style(segmented_pill_style(palette, selected))
    .on_press(Message::SelectLockLevel(level));

    icon_tooltip(btn, tip, tooltip::Position::Right, palette)
}

fn icon_tooltip<'a>(
    content: impl Into<Element<'a, Message>>,
    tip: &'static str,
    position: tooltip::Position,
    palette: ThemePalette,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(
            text(tip)
                .size(10)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary),
        )
        .padding([3, 7])
        .style(tooltip_box_style(palette)),
        position,
    )
    .gap(4)
    .into()
}

pub(crate) struct PlayTriangleCanvas {
    pub color: Color,
}

impl canvas::Program<Message> for PlayTriangleCanvas {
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
        let w = bounds.width;
        let h = bounds.height;
        // Optically center equilateral play triangle inside circular button
        let path = canvas::Path::new(|b| {
            b.move_to(Point::new(w * 0.28, h * 0.16));
            b.line_to(Point::new(w * 0.86, h * 0.50));
            b.line_to(Point::new(w * 0.28, h * 0.84));
            b.close();
        });
        frame.fill(&path, self.color);
        vec![frame.into_geometry()]
    }
}

struct GlowCanvas {
    wash: Option<(Color, f32)>,
    border_width: f32,
}

impl canvas::Program<Message> for GlowCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let Some((color, alpha)) = self.wash else {
            return Vec::new();
        };
        if alpha <= 0.001 {
            return Vec::new();
        }
        let w = bounds.width;
        let h = bounds.height;
        if w <= 4.0 || h <= 4.0 {
            return Vec::new();
        }

        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (inset, inner_w, inner_h, inner_radius) =
            bottom_glow_rect_and_radius(w, h, self.border_width, BUBBLE_CORNER_RADIUS);
        let glow_path = canvas::Path::rounded_rectangle(
            Point::new(inset, inset),
            Size::new(inner_w, inner_h),
            Radius::from(inner_radius),
        );

        let mut grad = canvas::gradient::Linear::new(Point::new(0.0, h), Point::new(0.0, 0.0));
        for (offset, stop_color) in bottom_glow_gradient_stops(color, alpha) {
            grad = grad.add_stop(offset, stop_color);
        }

        frame.fill(
            &glow_path,
            canvas::Fill {
                style: canvas::Style::Gradient(canvas::Gradient::Linear(grad)),
                ..canvas::Fill::default()
            },
        );

        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemePalette;
    use hyperlock_config::{CustomStateColors, StatePalette, ThemeMode, ThemePreference};
    use iced::widget::button::Status;
    use iced::Background;

    #[test]
    fn pill_grid_sums_match_320_px() {
        const PILL_WIDTH: f32 = 320.0;
        let total =
            PILL_SIDE_PADDING * 2.0 + SLOT_STATUS_WIDTH + SLOT_TIME_WIDTH + SLOT_RIGHT_WIDTH;
        assert!((total - PILL_WIDTH).abs() < f32::EPSILON);

        let clock_center_x = PILL_SIDE_PADDING + SLOT_STATUS_WIDTH + (SLOT_TIME_WIDTH / 2.0);
        assert!((clock_center_x - 160.0).abs() < f32::EPSILON);

        let right_sum = RIGHT_AIR_GAP
            + SUBSLOT_ADVANCE_WIDTH
            + SUBSLOT_GAP
            + SUBSLOT_STOP_WIDTH
            + SUBSLOT_UTILITY_GAP
            + SUBSLOT_UTILITY_WIDTH;
        assert!((right_sum - SLOT_RIGHT_WIDTH).abs() < f32::EPSILON);

        let utility_sum = UTILITY_ICON_WIDTH * 2.0 + UTILITY_ICON_GAP;
        assert!((utility_sum - SUBSLOT_UTILITY_WIDTH).abs() < f32::EPSILON);
    }

    #[test]
    fn max_clock_label_fits_inside_80_px() {
        let max_flow_label = "+180:00";
        let estimated_mono_width =
            (max_flow_label.chars().count() as f32) * (CLOCK_FONT_SIZE * 0.62);
        assert!(
            estimated_mono_width <= SLOT_TIME_WIDTH,
            "estimated width {estimated_mono_width} exceeds {SLOT_TIME_WIDTH}"
        );
        assert_eq!(format_mm_ss(600), "10:00");
        assert_eq!(format_mm_ss(1500), "25:00");
    }

    #[test]
    fn pin_button_active_style_stays_monochrome() {
        let custom = CustomStateColors::default();
        for (pref, mode) in [
            (ThemePreference::Dark, ThemeMode::Dark),
            (ThemePreference::Light, ThemeMode::Light),
        ] {
            let palette = ThemePalette::resolve(pref, mode, StatePalette::Standard, &custom);
            let style_fn = pin_button_style(palette, true);
            let active = style_fn(&Theme::Dark, Status::Active);
            let Some(Background::Color(bg)) = active.background else {
                panic!("pinned state must have neutral subtle background");
            };
            assert!(
                (bg.r - bg.g).abs() < 0.02 && (bg.g - bg.b).abs() < 0.02,
                "bg={bg:?}"
            );
            assert!(
                (bg.r - palette.focus_accent.r).abs() > 0.05
                    || (bg.b - palette.focus_accent.b).abs() > 0.05
            );
            assert!(
                (active.text_color.r - active.text_color.g).abs() < 0.02
                    && (active.text_color.g - active.text_color.b).abs() < 0.02,
                "text_color={:?}",
                active.text_color
            );
        }
    }
}
