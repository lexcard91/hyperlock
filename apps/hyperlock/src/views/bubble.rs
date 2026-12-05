use std::time::Instant;

use iced::alignment::{Horizontal, Vertical};
use iced::border::Radius;
use iced::widget::{
    button, canvas, column, container, mouse_area, row, stack, text, tooltip, Space,
};
use iced::{
    event, mouse, window, Alignment, Background, Border, Color, Element, Length, Point, Rectangle,
    Renderer, Shadow, Size, Theme,
};

use hyperlock_core::{BreakKind, LockLevel, TimerState};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    bubble_shell_style, capsule_style, contrast_fg, ghost_button_style, header_icon_button_style,
    neutral_primary_button_style, primary_button_style, segmented_pill_style, tooltip_box_style,
    ThemePalette, FONT_MONO_SEMIBOLD, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::ui::icons::{self, IconKind};
use crate::updater::UpdateStatus;
use crate::views::horizon_bar::{HorizonBar, HorizonPhase};
use crate::views::transitions::{active_accent_override, transient_glow, TransientGlow};

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let now = Instant::now();
    let palette = app.palette;
    let level = app.timer.lock_level();
    let state = app.timer.state();
    let strict_reset_active = app.is_strict_break_notice_active();
    let strict_reminder_active = app.is_strict_reminder_notice_active();
    let flow_nudge_active =
        app.is_flow_nudge_notice_active() && matches!(state, TimerState::FlowExtension { .. });

    let transition = app.active_transition.as_ref();
    let glow = transient_glow(transition, now);
    let accent_override = active_accent_override(transition, now);

    let body = match state {
        TimerState::Idle => idle_pill_view(app, window_id, palette),
        TimerState::AwaitingDecision { next_break } => {
            awaiting_decision_pill_view(app, window_id, *next_break, palette)
        }
        _ => active_pill_view(
            app,
            window_id,
            strict_reset_active,
            strict_reminder_active,
            flow_nudge_active,
            accent_override,
            palette,
        ),
    };

    let shell_layer = container(Space::new(Length::Fill, Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(bubble_shell_style(palette, 8.0, level));

    let glow_layer = canvas(GlowCanvas { glow })
        .width(Length::Fill)
        .height(Length::Fill);

    mouse_area(
        stack![shell_layer, glow_layer, body]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_press(Message::DragWindow(window_id))
    .into()
}

fn awaiting_decision_pill_view<'a>(
    app: &'a HyperlockApp,
    window_id: window::Id,
    next_break: BreakKind,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let lang = app.lang();
    let s = crate::i18n::strings(lang);
    let break_mins = app.timer.preview_next_break_secs().div_ceil(60).max(1);
    let break_label = crate::i18n::fmt_decision_break(lang, break_mins);
    let (break_color, horizon_phase) = match next_break {
        BreakKind::Short => (palette.break_accent, HorizonPhase::ShortBreak),
        BreakKind::Long => (palette.long_break_accent, HorizonPhase::LongBreak),
    };
    let dot_color = break_color;
    let btn_fg = if palette.is_dark {
        Color::from_rgb8(24, 24, 27)
    } else {
        Color::from_rgb8(250, 250, 250)
    };

    let dot = container(Space::new(Length::Fixed(8.0), Length::Fixed(8.0))).style(move |_theme| {
        container::Style {
            background: Some(Background::Color(dot_color)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 4.0.into(),
            },
            text_color: None,
            shadow: Shadow::default(),
        }
    });

    let break_btn = button(
        row![
            icons::lucide(IconKind::Coffee, btn_fg, 12.0),
            text(break_label)
                .size(11)
                .font(FONT_UI_SEMIBOLD)
                .color(btn_fg),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([4, 9])
    .style(neutral_primary_button_style(palette, 6.0))
    .on_press(Message::FinishToBreak);

    let flow_btn = button(
        text(s.bubble_flow_btn)
            .size(11)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
    )
    .padding([4, 8])
    .style(ghost_button_style(palette))
    .on_press(Message::ContinueFlow);

    let drag_gap =
        mouse_area(Space::new(Length::Fill, Length::Fill)).on_press(Message::DragWindow(window_id));

    let stop_btn = icon_tooltip(
        button(icons::lucide(IconKind::X, palette.text_muted, 13.0))
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .padding(5)
            .style(header_icon_button_style(palette, false))
            .on_press(Message::StopSession),
        s.bubble_stop_tip,
        tooltip::Position::Left,
        palette,
    );

    let content_row = container(
        row![dot, break_btn, flow_btn, drag_gap, stop_btn]
            .spacing(6)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([0, 12])
    .align_y(Alignment::Center);

    let horizon = HorizonBar::view(1.0, horizon_phase, palette);

    column![content_row, horizon]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn idle_pill_view<'a>(
    app: &'a HyperlockApp,
    window_id: window::Id,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let s = crate::i18n::strings(app.lang());
    let current_level = app.timer.lock_level();
    let lock_selector = container(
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
    .style(capsule_style(palette, 8.0));

    let left_drag =
        mouse_area(Space::new(Length::Fill, Length::Fill)).on_press(Message::DragWindow(window_id));

    let center_clock = canvas(IdleClockCanvas {
        label: app.idle_clock_label(),
        palette,
    })
    .width(Length::Fixed(74.0))
    .height(Length::Fixed(30.0));

    let right_drag =
        mouse_area(Space::new(Length::Fill, Length::Fill)).on_press(Message::DragWindow(window_id));

    let play_bg = palette.focus_accent;
    let play_fg = contrast_fg(play_bg);
    let play_btn = button(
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
    .on_press(Message::StartSession);

    let pin_btn = icon_tooltip(
        button(icons::lucide(
            if app.is_pinned {
                IconKind::Pin
            } else {
                IconKind::PinOff
            },
            if app.is_pinned {
                palette.focus_accent
            } else {
                palette.text_muted
            },
            14.0,
        ))
        .width(Length::Fixed(26.0))
        .height(Length::Fixed(26.0))
        .padding(6)
        .style(header_icon_button_style(palette, app.is_pinned))
        .on_press(Message::TogglePin),
        if app.is_pinned {
            s.bubble_unpin_tip
        } else {
            s.bubble_pin_tip
        },
        tooltip::Position::Left,
        palette,
    );

    let has_pending_update = matches!(
        app.update_status,
        UpdateStatus::Available(_) | UpdateStatus::Downloaded { .. }
    );
    let settings_btn = icon_tooltip(
        button(icons::lucide(
            IconKind::Settings,
            if has_pending_update {
                palette.focus_accent
            } else {
                palette.text_muted
            },
            14.0,
        ))
        .width(Length::Fixed(26.0))
        .height(Length::Fixed(26.0))
        .padding(6)
        .style(header_icon_button_style(palette, has_pending_update))
        .on_press(Message::OpenConfigurator),
        if has_pending_update {
            s.bubble_settings_update_tip
        } else {
            s.bubble_settings_tip
        },
        tooltip::Position::Left,
        palette,
    );

    container(
        row![
            lock_selector,
            left_drag,
            center_clock,
            right_drag,
            play_btn,
            pin_btn,
            settings_btn,
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([0, 12])
    .align_y(Alignment::Center)
    .into()
}

fn active_pill_view<'a>(
    app: &'a HyperlockApp,
    window_id: window::Id,
    strict_reset_active: bool,
    strict_reminder_active: bool,
    flow_nudge_active: bool,
    accent_override: Option<Color>,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let state = app.timer.state();
    let paused = app.timer.is_paused();
    let strict_amber_active = strict_reset_active || strict_reminder_active;
    let is_break = matches!(
        state,
        TimerState::ShortBreak { .. } | TimerState::LongBreak { .. }
    );
    let is_flow = matches!(state, TimerState::FlowExtension { .. });
    let is_circuit_breaker = matches!(state, TimerState::CircuitBreaker { .. });

    let (dot_color, phase, effective_horizon_override) = if strict_amber_active {
        (palette.paused_accent, HorizonPhase::Paused, None)
    } else if paused {
        (palette.paused_accent, HorizonPhase::Paused, None)
    } else {
        let base_phase = match state {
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
        };
        let color = match state {
            TimerState::Idle => palette.text_muted,
            TimerState::Focus { .. } => accent_override.unwrap_or(palette.focus_accent),
            TimerState::AwaitingDecision { next_break } => match next_break {
                BreakKind::Short => palette.break_accent,
                BreakKind::Long => palette.long_break_accent,
            },
            TimerState::ShortBreak { .. } => palette.break_accent,
            TimerState::LongBreak { .. } => palette.long_break_accent,
            TimerState::FlowExtension { .. } => accent_override.unwrap_or(palette.flow_accent),
            TimerState::CircuitBreaker { .. } => palette.paused_accent,
        };
        (color, base_phase, accent_override)
    };

    let dot = container(Space::new(Length::Fixed(8.0), Length::Fixed(8.0))).style(move |_theme| {
        container::Style {
            background: Some(Background::Color(dot_color)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 4.0.into(),
            },
            text_color: None,
            shadow: Shadow::default(),
        }
    });

    let leading_icon = if is_break {
        icons::lucide(
            IconKind::Coffee,
            if strict_amber_active {
                palette.paused_accent
            } else if matches!(state, TimerState::LongBreak { .. }) {
                palette.long_break_accent
            } else {
                palette.break_accent
            },
            14.0,
        )
    } else {
        let level_icon = match app.timer.lock_level() {
            LockLevel::Level1 => IconKind::ShieldAlert,
            LockLevel::Level2 => IconKind::Lock,
            LockLevel::Level3 => IconKind::ShieldCheck,
        };
        icons::lucide(level_icon, palette.text_muted, 14.0)
    };

    let clock_color = if is_circuit_breaker || paused || strict_amber_active {
        palette.paused_accent
    } else {
        palette.text_primary
    };
    let clock_text = app.timer.format_clock(app.config.show_seconds);

    let lang = app.lang();
    let s = crate::i18n::strings(lang);

    let top_row: Element<'a, Message> = if app.bubble_hovered {
        let compact_clock = text(clock_text)
            .size(15)
            .font(FONT_MONO_SEMIBOLD)
            .color(clock_color);

        let drag_gap = mouse_area(Space::new(Length::Fill, Length::Fill))
            .on_press(Message::DragWindow(window_id));

        let mut controls = row![dot, leading_icon, compact_clock, drag_gap]
            .spacing(5)
            .align_y(Alignment::Center);

        if is_circuit_breaker {
            let fg = contrast_fg(palette.paused_accent);
            controls = controls.push(
                button(
                    row![
                        icons::lucide(IconKind::Coffee, fg, 12.0),
                        text(s.bubble_break_btn).size(11).font(FONT_UI_SEMIBOLD),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding([3, 8])
                .style(primary_button_style(
                    palette,
                    6.0,
                    Some(palette.paused_accent),
                ))
                .on_press(Message::FinishToBreak),
            );
        } else if is_flow {
            let fg = contrast_fg(palette.flow_accent);
            controls = controls.push(
                button(
                    row![
                        icons::lucide(IconKind::Coffee, fg, 12.0),
                        text(s.bubble_break_btn).size(11).font(FONT_UI_SEMIBOLD),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding([3, 7])
                .style(primary_button_style(
                    palette,
                    6.0,
                    Some(palette.flow_accent),
                ))
                .on_press(Message::FinishToBreak),
            );
        } else if is_break {
            controls = controls.push(icon_tooltip(
                button(icons::lucide(
                    IconKind::SkipForward,
                    palette.text_muted,
                    13.0,
                ))
                .width(Length::Fixed(24.0))
                .height(Length::Fixed(24.0))
                .padding(5)
                .style(header_icon_button_style(palette, false))
                .on_press(Message::SkipBreak),
                s.bubble_skip_tip,
                tooltip::Position::Left,
                palette,
            ));
        } else {
            controls = controls.push(
                button(text("+5m").size(11).font(FONT_MONO_SEMIBOLD))
                    .padding([3, 6])
                    .style(ghost_button_style(palette))
                    .on_press(Message::ExtendFiveMinutes),
            );
        }

        if !is_circuit_breaker {
            controls = controls.push(
                button(icons::lucide(
                    if paused {
                        IconKind::Play
                    } else {
                        IconKind::Pause
                    },
                    if paused {
                        palette.paused_accent
                    } else {
                        palette.text_primary
                    },
                    13.0,
                ))
                .width(Length::Fixed(24.0))
                .height(Length::Fixed(24.0))
                .padding(5)
                .style(header_icon_button_style(palette, paused))
                .on_press(Message::TogglePauseSession),
            );
        }

        if !is_break {
            controls = controls.push(
                button(icons::lucide(IconKind::X, palette.text_muted, 13.0))
                    .width(Length::Fixed(24.0))
                    .height(Length::Fixed(24.0))
                    .padding(5)
                    .style(header_icon_button_style(palette, false))
                    .on_press(Message::StopSession),
            );
        }

        controls = controls.push(
            button(icons::lucide(
                if app.is_pinned {
                    IconKind::Pin
                } else {
                    IconKind::PinOff
                },
                if app.is_pinned {
                    palette.focus_accent
                } else {
                    palette.text_muted
                },
                13.0,
            ))
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .padding(5)
            .style(header_icon_button_style(palette, app.is_pinned))
            .on_press(Message::TogglePin),
        );

        controls = controls.push(
            button(icons::lucide(IconKind::Settings, palette.text_muted, 13.0))
                .width(Length::Fixed(24.0))
                .height(Length::Fixed(24.0))
                .padding(5)
                .style(header_icon_button_style(palette, false))
                .on_press(Message::OpenConfigurator),
        );

        controls.into()
    } else if strict_reset_active {
        let drag_gap = mouse_area(Space::new(Length::Fill, Length::Fill))
            .on_press(Message::DragWindow(window_id));

        let reset_badge = text(s.bubble_strict_reset)
            .size(11)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.paused_accent);

        let large_clock = text(clock_text)
            .size(17)
            .font(FONT_MONO_SEMIBOLD)
            .color(clock_color);

        row![dot, leading_icon, reset_badge, drag_gap, large_clock]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
    } else if strict_reminder_active {
        let drag_gap = mouse_area(Space::new(Length::Fill, Length::Fill))
            .on_press(Message::DragWindow(window_id));

        let reminder_badge = text(s.bubble_strict_reminder)
            .size(11)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.paused_accent);

        let large_clock = text(clock_text)
            .size(17)
            .font(FONT_MONO_SEMIBOLD)
            .color(clock_color);

        row![dot, leading_icon, reminder_badge, drag_gap, large_clock]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
    } else if flow_nudge_active {
        let drag_gap = mouse_area(Space::new(Length::Fill, Length::Fill))
            .on_press(Message::DragWindow(window_id));

        let nudge_btn = button(
            text(crate::i18n::fmt_flow_nudge_pill(
                lang,
                app.flow_nudge_minutes_shown,
            ))
            .size(11)
            .font(FONT_UI_MEDIUM)
            .color(palette.flow_accent),
        )
        .padding([2, 6])
        .style(ghost_button_style(palette))
        .on_press(Message::FinishToBreak);

        let large_clock = text(clock_text)
            .size(16)
            .font(FONT_MONO_SEMIBOLD)
            .color(clock_color);

        row![dot, leading_icon, nudge_btn, drag_gap, large_clock]
            .spacing(5)
            .align_y(Alignment::Center)
            .into()
    } else {
        let drag_gap = mouse_area(Space::new(Length::Fill, Length::Fill))
            .on_press(Message::DragWindow(window_id));

        let large_clock = text(clock_text)
            .size(18)
            .font(FONT_MONO_SEMIBOLD)
            .color(clock_color);

        row![dot, leading_icon, drag_gap, large_clock]
            .spacing(7)
            .align_y(Alignment::Center)
            .into()
    };

    let content_row = container(top_row)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([0, 12])
        .align_y(Alignment::Center);

    let horizon = HorizonBar::view_with_override(
        app.timer.progress_ratio(),
        phase,
        palette,
        effective_horizon_override,
    );

    mouse_area(
        column![content_row, horizon]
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
            size: 17.0.into(),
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
        container(icons::lucide(icon, icon_color, 13.0))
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

struct PlayTriangleCanvas {
    color: Color,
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
    glow: Option<TransientGlow>,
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
        let Some(glow) = self.glow else {
            return Vec::new();
        };
        let w = bounds.width;
        let h = bounds.height;
        if w <= 4.0 || h <= 4.0 {
            return Vec::new();
        }

        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let interior_clip = Rectangle {
            x: 1.5,
            y: 1.5,
            width: (w - 3.0).max(1.0),
            height: (h - 3.0).max(1.0),
        };
        let interior_path = canvas::Path::rounded_rectangle(
            Point::new(1.5, 1.5),
            Size::new((w - 3.0).max(1.0), (h - 3.0).max(1.0)),
            Radius::from(6.5),
        );

        frame.with_clip(interior_clip, |clipped| {
            // 1. Low bottom wash (45% height from HorizonBar upwards, fading to 0.0 before touching clock)
            if glow.wash_alpha > 0.0005 {
                let grad = canvas::gradient::Linear::new(
                    Point::new(w * 0.5, h - 1.5),
                    Point::new(w * 0.5, h * 0.55),
                )
                .add_stop(
                    0.0,
                    Color {
                        a: glow.wash_alpha,
                        ..glow.color
                    },
                )
                .add_stop(
                    0.45,
                    Color {
                        a: glow.wash_alpha * 0.35,
                        ..glow.color
                    },
                )
                .add_stop(
                    1.0,
                    Color {
                        a: 0.0,
                        ..glow.color
                    },
                );
                clipped.fill(
                    &interior_path,
                    canvas::Fill {
                        style: canvas::Style::Gradient(canvas::Gradient::Linear(grad)),
                        ..canvas::Fill::default()
                    },
                );
            }

            // 2. Subtle radial halo centered on the left semantic dot (~22 px radius)
            if glow.dot_halo_alpha > 0.0005 {
                let dot_center = Point::new(16.0, (h - 3.0) * 0.5);
                let halo_radius = 22.0;
                let steps = [
                    (1.00_f32, 0.08_f32),
                    (0.80_f32, 0.14_f32),
                    (0.62_f32, 0.18_f32),
                    (0.45_f32, 0.22_f32),
                    (0.30_f32, 0.22_f32),
                    (0.16_f32, 0.16_f32),
                ];
                for (r_frac, w_frac) in steps {
                    let ring = canvas::Path::circle(dot_center, halo_radius * r_frac);
                    clipped.fill(
                        &ring,
                        Color {
                            a: glow.dot_halo_alpha * w_frac,
                            ..glow.color
                        },
                    );
                }
            }
        });

        vec![frame.into_geometry()]
    }
}
