use std::time::{Duration, Instant};

use iced::Color;

use hyperlock_core::{BreakKind, TimerState};

use crate::theme::ThemePalette;

pub const ANIMATION_FRAME_MS: u64 = 33;
pub const STATE_CHANGE_DURATION_MS: u64 = 1600;
pub const FLOW_NUDGE_DURATION_MS: u64 = 3600;
pub const STRICT_REMINDER_DURATION_MS: u64 = 1600;
pub const STRICT_RESET_DURATION_MS: u64 = 1200;
pub const WASH_PEAK_ALPHA: f32 = 0.13;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateKind {
    Idle,
    Focus,
    Flow,
    AwaitingDecision,
    ShortBreak,
    LongBreak,
    Paused,
    CircuitBreaker,
}

impl StateKind {
    pub fn from_timer(state: &TimerState, paused: bool) -> Self {
        if paused
            && !matches!(
                state,
                TimerState::Idle | TimerState::AwaitingDecision { .. }
            )
        {
            return Self::Paused;
        }
        match state {
            TimerState::Idle => Self::Idle,
            TimerState::Focus { .. } => Self::Focus,
            TimerState::FlowExtension { .. } => Self::Flow,
            TimerState::AwaitingDecision { .. } => Self::AwaitingDecision,
            TimerState::ShortBreak { .. } => Self::ShortBreak,
            TimerState::LongBreak { .. } => Self::LongBreak,
            TimerState::CircuitBreaker { .. } => Self::CircuitBreaker,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionKind {
    StateChange,
    DoublePulse,
    EventPulse,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveTransition {
    pub kind: TransitionKind,
    pub started_at: Instant,
    pub duration: Duration,
    pub color: Color,
}

impl ActiveTransition {
    pub fn state_change(color: Color, now: Instant) -> Self {
        Self {
            kind: TransitionKind::StateChange,
            started_at: now,
            duration: Duration::from_millis(STATE_CHANGE_DURATION_MS),
            color,
        }
    }

    pub fn double_pulse(color: Color, duration_ms: u64, now: Instant) -> Self {
        Self {
            kind: TransitionKind::DoublePulse,
            started_at: now,
            duration: Duration::from_millis(duration_ms),
            color,
        }
    }

    pub fn event_pulse(color: Color, duration_ms: u64, now: Instant) -> Self {
        Self {
            kind: TransitionKind::EventPulse,
            started_at: now,
            duration: Duration::from_millis(duration_ms),
            color,
        }
    }

    pub fn progress(&self, now: Instant) -> f32 {
        let total = self.duration.as_secs_f32();
        if total <= 0.0 {
            return 1.0;
        }
        let elapsed = now.saturating_duration_since(self.started_at).as_secs_f32();
        (elapsed / total).clamp(0.0, 1.0)
    }

    pub fn is_finished(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started_at) >= self.duration
    }
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    1.0 - (1.0 - clamped).powi(3)
}

pub fn ease_in_out_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    if clamped < 0.5 {
        4.0 * clamped * clamped * clamped
    } else {
        1.0 - (-2.0 * clamped + 2.0).powi(3) / 2.0
    }
}

/// Slow organic wave: 30% ease_in_out rise (0.0 -> 1.0), 70% ease_out_cubic fall (1.0 -> 0.0).
pub fn slow_wave_envelope(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    if clamped <= 0.30 {
        ease_in_out_cubic(clamped / 0.30)
    } else {
        (1.0 - ease_out_cubic((clamped - 0.30) / 0.70)).clamp(0.0, 1.0)
    }
}

pub fn timer_state_color(state: &TimerState, paused: bool, palette: &ThemePalette) -> Color {
    if paused
        && !matches!(
            state,
            TimerState::Idle | TimerState::AwaitingDecision { .. }
        )
    {
        return palette.paused_accent;
    }
    match state {
        TimerState::Idle => palette.focus_accent,
        TimerState::Focus { .. } => palette.focus_accent,
        TimerState::FlowExtension { .. } => palette.flow_accent,
        TimerState::AwaitingDecision { next_break } => match next_break {
            BreakKind::Short => palette.break_accent,
            BreakKind::Long => palette.long_break_accent,
        },
        TimerState::ShortBreak { .. } => palette.break_accent,
        TimerState::LongBreak { .. } => palette.long_break_accent,
        TimerState::CircuitBreaker { .. } => palette.paused_accent,
    }
}

/// Universal state-change rule using exclusively the incoming state's color (zero crossfading),
/// returning `None` when animations are disabled, when state kind is unchanged, or upon entering `Idle`.
pub fn detect_state_transition(
    prev_state: &TimerState,
    prev_paused: bool,
    next_state: &TimerState,
    next_paused: bool,
    palette: &ThemePalette,
    animations_enabled: bool,
    now: Instant,
) -> Option<ActiveTransition> {
    if !animations_enabled {
        return None;
    }

    let prev_kind = StateKind::from_timer(prev_state, prev_paused);
    let next_kind = StateKind::from_timer(next_state, next_paused);
    if prev_kind == next_kind || next_kind == StateKind::Idle {
        return None;
    }

    let next_color = timer_state_color(next_state, next_paused, palette);
    Some(ActiveTransition::state_change(next_color, now))
}

/// Strictly transient bottom ambient wash: constant incoming state color with envelope alpha
/// (`0.0 -> peak -> 0.0`), returning `None` at rest or once finished.
pub fn transient_wash(transition: Option<&ActiveTransition>, now: Instant) -> Option<(Color, f32)> {
    let tr = transition?;
    if tr.is_finished(now) {
        return None;
    }
    let t = tr.progress(now);
    let alpha = match tr.kind {
        TransitionKind::StateChange | TransitionKind::EventPulse => {
            WASH_PEAK_ALPHA * slow_wave_envelope(t)
        }
        TransitionKind::DoublePulse => {
            let sub_t = if t < 0.5 { t * 2.0 } else { (t - 0.5) * 2.0 };
            WASH_PEAK_ALPHA * slow_wave_envelope(sub_t)
        }
    };

    if alpha <= 0.001 {
        None
    } else {
        Some((tr.color, alpha))
    }
}

pub const BOTTOM_GLOW_STOPS: [(f32, f32); 6] = [
    (0.00, 1.00),
    (0.18, 0.55),
    (0.42, 0.18),
    (0.70, 0.03),
    (0.90, 0.00),
    (1.00, 0.00),
];

/// Computes inner glow rectangle and corner radius matched seamlessly to the neutral shell border.
pub fn bottom_glow_rect_and_radius(
    width: f32,
    height: f32,
    border_width: f32,
    outer_radius: f32,
) -> (f32, f32, f32, f32) {
    let inset = (border_width * 0.5).max(0.0);
    let inner_w = (width - inset * 2.0).max(1.0);
    let inner_h = (height - inset * 2.0).max(1.0);
    let inner_radius = (outer_radius - inset).max(0.0);
    (inset, inner_w, inner_h, inner_radius)
}

/// Builds 5+ exponential bottom-to-top vertical gradient stops fading smoothly to 0.0 before reaching the clock.
pub fn bottom_glow_gradient_stops(color: Color, alpha: f32) -> [(f32, Color); 6] {
    let a = alpha.clamp(0.0, 1.0);
    let stop = |offset: f32, factor: f32| {
        (
            offset,
            Color {
                a: (a * factor).clamp(0.0, 1.0),
                ..color
            },
        )
    };
    [
        stop(BOTTOM_GLOW_STOPS[0].0, BOTTOM_GLOW_STOPS[0].1),
        stop(BOTTOM_GLOW_STOPS[1].0, BOTTOM_GLOW_STOPS[1].1),
        stop(BOTTOM_GLOW_STOPS[2].0, BOTTOM_GLOW_STOPS[2].1),
        stop(BOTTOM_GLOW_STOPS[3].0, BOTTOM_GLOW_STOPS[3].1),
        stop(BOTTOM_GLOW_STOPS[4].0, BOTTOM_GLOW_STOPS[4].1),
        stop(BOTTOM_GLOW_STOPS[5].0, BOTTOM_GLOW_STOPS[5].1),
    ]
}

#[cfg(test)]
mod tests {
    use hyperlock_config::{CustomStateColors, StatePalette, ThemePreference};
    use hyperlock_core::BreakKind;

    use super::*;

    fn test_palette() -> ThemePalette {
        ThemePalette::resolve(
            ThemePreference::Dark,
            StatePalette::Standard,
            &CustomStateColors::default(),
        )
    }

    #[test]
    fn progress_and_completion_boundaries_clamp_cleanly() {
        let start = Instant::now();
        let c = Color::from_rgb(0.05, 0.58, 0.53);
        let tr = ActiveTransition::state_change(c, start);

        assert!((tr.progress(start) - 0.0).abs() < f32::EPSILON);
        assert!(!tr.is_finished(start));

        let mid = start + Duration::from_millis(STATE_CHANGE_DURATION_MS / 2);
        let mid_p = tr.progress(mid);
        assert!(mid_p > 0.45 && mid_p < 0.55);
        assert!(!tr.is_finished(mid));

        let end = start + Duration::from_millis(STATE_CHANGE_DURATION_MS);
        assert!((tr.progress(end) - 1.0).abs() < f32::EPSILON);
        assert!(tr.is_finished(end));

        let past = start + Duration::from_millis(STATE_CHANGE_DURATION_MS * 3);
        assert!((tr.progress(past) - 1.0).abs() < f32::EPSILON);
        assert!(tr.is_finished(past));
    }

    #[test]
    fn active_transition_keeps_constant_incoming_color_across_entire_progress() {
        assert!((slow_wave_envelope(0.0) - 0.0).abs() < f32::EPSILON);
        assert!((slow_wave_envelope(0.30) - 1.0).abs() < f32::EPSILON);
        assert!((slow_wave_envelope(1.0) - 0.0).abs() < f32::EPSILON);

        let palette = test_palette();
        let tr = ActiveTransition::state_change(palette.flow_accent, Instant::now());
        assert_eq!(transient_wash(Some(&tr), tr.started_at), None);

        for pct in 1_u64..100 {
            let t = tr.started_at + Duration::from_millis((STATE_CHANGE_DURATION_MS * pct) / 100);
            if let Some((color, alpha)) = transient_wash(Some(&tr), t) {
                assert_eq!(color, palette.flow_accent);
                assert!(alpha > 0.0 && alpha <= WASH_PEAK_ALPHA + f32::EPSILON);
            }
        }
        for pct in [15_u64, 25, 30, 50, 75] {
            let t = tr.started_at + Duration::from_millis((STATE_CHANGE_DURATION_MS * pct) / 100);
            let (color, alpha) = transient_wash(Some(&tr), t).expect("active visible wash");
            assert_eq!(color, palette.flow_accent);
            assert!(alpha > 0.001);
        }

        let at_peak = tr.started_at + Duration::from_millis((STATE_CHANGE_DURATION_MS * 3) / 10);
        let (peak_color, peak_alpha) = transient_wash(Some(&tr), at_peak).expect("wash at 30%");
        assert_eq!(peak_color, palette.flow_accent);
        assert!((peak_alpha - WASH_PEAK_ALPHA).abs() < 0.002);

        let at_end = tr.started_at + Duration::from_millis(STATE_CHANGE_DURATION_MS);
        assert_eq!(transient_wash(Some(&tr), at_end), None);
    }

    #[test]
    fn universal_state_change_uses_incoming_color_and_idle_returns_none() {
        let palette = test_palette();
        let now = Instant::now();
        let focus = TimerState::Focus {
            remaining_secs: 1500,
            total_secs: 1500,
        };
        let awaiting = TimerState::AwaitingDecision {
            next_break: BreakKind::Short,
        };
        let flow = TimerState::FlowExtension {
            elapsed_extra_secs: 0,
            max_extension_secs: 3600,
        };
        let short_break = TimerState::ShortBreak {
            remaining_secs: 300,
            total_secs: 300,
        };
        let long_break = TimerState::LongBreak {
            remaining_secs: 900,
            total_secs: 900,
        };

        // Idle -> Focus uses focus_accent
        let tr =
            detect_state_transition(&TimerState::Idle, false, &focus, false, &palette, true, now)
                .expect("Idle -> Focus");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.color, palette.focus_accent);

        // Idle -> Flow uses flow_accent
        let tr =
            detect_state_transition(&TimerState::Idle, false, &flow, false, &palette, true, now)
                .expect("Idle -> Flow");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.color, palette.flow_accent);

        // Focus -> Flow uses purely flow_accent without color blending
        let tr = detect_state_transition(&focus, false, &flow, false, &palette, true, now)
            .expect("Focus -> Flow");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.color, palette.flow_accent);

        // AwaitingDecision -> Flow uses purely flow_accent
        let tr = detect_state_transition(&awaiting, false, &flow, false, &palette, true, now)
            .expect("AwaitingDecision -> Flow");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.color, palette.flow_accent);

        // Focus -> Paused -> Focus uses incoming accent
        let tr = detect_state_transition(&focus, false, &focus, true, &palette, true, now)
            .expect("Focus -> Paused");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.color, palette.paused_accent);

        let tr = detect_state_transition(&focus, true, &focus, false, &palette, true, now)
            .expect("Paused -> Focus");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.color, palette.focus_accent);

        // ShortBreak / LongBreak
        let tr = detect_state_transition(&flow, false, &long_break, false, &palette, true, now)
            .expect("Flow -> LongBreak");
        assert_eq!(tr.color, palette.long_break_accent);

        let tr = detect_state_transition(&focus, false, &short_break, false, &palette, true, now)
            .expect("Focus -> ShortBreak");
        assert_eq!(tr.color, palette.break_accent);

        // Returning to Idle returns None (zero residual glow)
        assert_eq!(
            detect_state_transition(&flow, false, &TimerState::Idle, false, &palette, true, now),
            None
        );
        assert_eq!(
            detect_state_transition(&focus, false, &TimerState::Idle, false, &palette, true, now),
            None
        );

        // Same StateKind returns None
        let focus_next_sec = TimerState::Focus {
            remaining_secs: 1499,
            total_secs: 1500,
        };
        assert_eq!(
            detect_state_transition(&focus, false, &focus_next_sec, false, &palette, true, now),
            None
        );

        // Disabled animations returns None
        assert_eq!(
            detect_state_transition(
                &TimerState::Idle,
                false,
                &focus,
                false,
                &palette,
                false,
                now
            ),
            None
        );
        assert_eq!(
            detect_state_transition(&focus, false, &flow, false, &palette, false, now),
            None
        );
    }

    #[test]
    fn all_transitions_settle_to_zero_and_double_pulse_cycles_twice() {
        let palette = test_palette();
        let now = Instant::now();

        assert_eq!(transient_wash(None, now), None);

        let all = [
            ActiveTransition::state_change(palette.flow_accent, now),
            ActiveTransition::double_pulse(palette.flow_accent, FLOW_NUDGE_DURATION_MS, now),
            ActiveTransition::event_pulse(palette.paused_accent, STRICT_REMINDER_DURATION_MS, now),
            ActiveTransition::event_pulse(palette.paused_accent, STRICT_RESET_DURATION_MS, now),
        ];

        for tr in all {
            let end = tr.started_at + tr.duration;
            assert!(tr.is_finished(end));
            assert_eq!(transient_wash(Some(&tr), end), None);

            let after = end + Duration::from_secs(5);
            assert!(tr.is_finished(after));
            assert_eq!(transient_wash(Some(&tr), after), None);
        }

        // DoublePulse hits two clean 0 -> WASH_PEAK_ALPHA -> 0 cycles in 3600 ms with constant flow_accent
        let nudge =
            ActiveTransition::double_pulse(palette.flow_accent, FLOW_NUDGE_DURATION_MS, now);
        let (c1, p1) = transient_wash(
            Some(&nudge),
            now + Duration::from_millis((FLOW_NUDGE_DURATION_MS * 15) / 100),
        )
        .expect("first wave peak");
        assert_eq!(c1, palette.flow_accent);
        assert!((p1 - WASH_PEAK_ALPHA).abs() < 0.002);
        assert_eq!(
            transient_wash(
                Some(&nudge),
                now + Duration::from_millis(FLOW_NUDGE_DURATION_MS / 2),
            ),
            None
        );
        let (c2, p2) = transient_wash(
            Some(&nudge),
            now + Duration::from_millis((FLOW_NUDGE_DURATION_MS * 65) / 100),
        )
        .expect("second wave peak");
        assert_eq!(c2, palette.flow_accent);
        assert!((p2 - WASH_PEAK_ALPHA).abs() < 0.002);
    }

    #[test]
    fn bottom_glow_geometry_and_exponential_stops_are_flush_and_smooth() {
        let (inset, inner_w, inner_h, inner_radius) =
            bottom_glow_rect_and_radius(320.0, 52.0, 1.5, 8.0);
        assert!((inset - 0.75).abs() < f32::EPSILON);
        assert!((inner_w - 318.5).abs() < f32::EPSILON);
        assert!((inner_h - 50.5).abs() < f32::EPSILON);
        assert!((inner_radius - 7.25).abs() < f32::EPSILON);

        let palette = test_palette();
        let stops = bottom_glow_gradient_stops(palette.focus_accent, WASH_PEAK_ALPHA);
        assert!((stops[0].0 - 0.00).abs() < f32::EPSILON);
        assert!((stops[0].1.a - WASH_PEAK_ALPHA).abs() < f32::EPSILON);
        assert!((stops[1].1.a - WASH_PEAK_ALPHA * 0.55).abs() < 0.0001);
        assert!((stops[2].1.a - WASH_PEAK_ALPHA * 0.18).abs() < 0.0001);
        assert!((stops[3].1.a - WASH_PEAK_ALPHA * 0.03).abs() < 0.0001);
        assert!((stops[4].0 - 0.90).abs() < f32::EPSILON);
        assert!((stops[4].1.a - 0.0).abs() < f32::EPSILON);
        assert!((stops[5].0 - 1.00).abs() < f32::EPSILON);
        assert!((stops[5].1.a - 0.0).abs() < f32::EPSILON);

        let zero_stops = bottom_glow_gradient_stops(palette.focus_accent, 0.0);
        assert!(zero_stops.iter().all(|(_, c)| c.a == 0.0));
    }
}
