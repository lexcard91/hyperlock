use std::time::{Duration, Instant};

use iced::Color;

use hyperlock_core::{BreakKind, TimerState};

use crate::theme::ThemePalette;

pub const ANIMATION_FRAME_MS: u64 = 33;
pub const STATE_CHANGE_DURATION_MS: u64 = 1600;
pub const IDLE_FADE_DURATION_MS: u64 = 1200;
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
    IdleFade,
    DoublePulse,
    EventPulse,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveTransition {
    pub kind: TransitionKind,
    pub started_at: Instant,
    pub duration: Duration,
    pub from_color: Color,
    pub to_color: Color,
}

impl ActiveTransition {
    pub fn state_change(from_color: Color, to_color: Color, now: Instant) -> Self {
        Self {
            kind: TransitionKind::StateChange,
            started_at: now,
            duration: Duration::from_millis(STATE_CHANGE_DURATION_MS),
            from_color,
            to_color,
        }
    }

    pub fn idle_fade(outgoing_color: Color, now: Instant) -> Self {
        Self {
            kind: TransitionKind::IdleFade,
            started_at: now,
            duration: Duration::from_millis(IDLE_FADE_DURATION_MS),
            from_color: outgoing_color,
            to_color: outgoing_color,
        }
    }

    pub fn double_pulse(color: Color, duration_ms: u64, now: Instant) -> Self {
        Self {
            kind: TransitionKind::DoublePulse,
            started_at: now,
            duration: Duration::from_millis(duration_ms),
            from_color: color,
            to_color: color,
        }
    }

    pub fn event_pulse(color: Color, duration_ms: u64, now: Instant) -> Self {
        Self {
            kind: TransitionKind::EventPulse,
            started_at: now,
            duration: Duration::from_millis(duration_ms),
            from_color: color,
            to_color: color,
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

fn srgb_to_linear(c: f32) -> f32 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// Interpolates two sRGB colors in linear-light space to avoid muddy midtones during crossfades.
pub fn lerp_color(from: Color, to: Color, t: f32) -> Color {
    let u = t.clamp(0.0, 1.0);
    let r = linear_to_srgb(
        srgb_to_linear(from.r) + (srgb_to_linear(to.r) - srgb_to_linear(from.r)) * u,
    );
    let g = linear_to_srgb(
        srgb_to_linear(from.g) + (srgb_to_linear(to.g) - srgb_to_linear(from.g)) * u,
    );
    let b = linear_to_srgb(
        srgb_to_linear(from.b) + (srgb_to_linear(to.b) - srgb_to_linear(from.b)) * u,
    );
    let a = from.a + (to.a - from.a) * u;
    Color { r, g, b, a }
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

/// Universal state-change rule: any change `prev_kind != next_kind` triggers either `StateChange`
/// (`1600 ms` slow wave with new state's accent) or `IdleFade` (`1200 ms` fall from outgoing color).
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
    if prev_kind == next_kind {
        return None;
    }

    if next_kind == StateKind::Idle {
        let outgoing_color = timer_state_color(prev_state, prev_paused, palette);
        return Some(ActiveTransition::idle_fade(outgoing_color, now));
    }

    let next_color = timer_state_color(next_state, next_paused, palette);
    let from_color = if prev_kind == StateKind::Idle {
        next_color
    } else {
        timer_state_color(prev_state, prev_paused, palette)
    };

    Some(ActiveTransition::state_change(from_color, next_color, now))
}

/// Strictly transient bottom ambient wash: returns `None` (`0.0` opacity) at rest or once finished.
pub fn transient_wash(transition: Option<&ActiveTransition>, now: Instant) -> Option<(Color, f32)> {
    let tr = transition?;
    if tr.is_finished(now) {
        return None;
    }
    let t = tr.progress(now);
    let (color, alpha) = match tr.kind {
        TransitionKind::StateChange => {
            let color = lerp_color(tr.from_color, tr.to_color, ease_in_out_cubic(t));
            let alpha = WASH_PEAK_ALPHA * slow_wave_envelope(t);
            (color, alpha)
        }
        TransitionKind::IdleFade => {
            let decay = (1.0 - ease_out_cubic(t)).clamp(0.0, 1.0);
            (tr.from_color, WASH_PEAK_ALPHA * decay)
        }
        TransitionKind::DoublePulse => {
            let sub_t = if t < 0.5 { t * 2.0 } else { (t - 0.5) * 2.0 };
            (tr.to_color, WASH_PEAK_ALPHA * slow_wave_envelope(sub_t))
        }
        TransitionKind::EventPulse => (tr.to_color, WASH_PEAK_ALPHA * slow_wave_envelope(t)),
    };

    if alpha <= 0.0005 {
        None
    } else {
        Some((color, alpha))
    }
}

pub fn active_accent_override(
    transition: Option<&ActiveTransition>,
    now: Instant,
) -> Option<Color> {
    let tr = transition?;
    if tr.kind == TransitionKind::StateChange && !tr.is_finished(now) {
        let eased = ease_in_out_cubic(tr.progress(now));
        Some(lerp_color(tr.from_color, tr.to_color, eased))
    } else {
        None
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
        let tr = ActiveTransition::state_change(c, c, start);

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
    fn slow_wave_envelope_starts_at_zero_peaks_at_30_percent_and_returns_to_zero() {
        assert!((slow_wave_envelope(0.0) - 0.0).abs() < f32::EPSILON);
        assert!((slow_wave_envelope(0.30) - 1.0).abs() < f32::EPSILON);
        assert!((slow_wave_envelope(1.0) - 0.0).abs() < f32::EPSILON);

        let palette = test_palette();
        let tr = ActiveTransition::state_change(
            palette.focus_accent,
            palette.flow_accent,
            Instant::now(),
        );
        assert_eq!(transient_wash(Some(&tr), tr.started_at), None);

        let at_peak = tr.started_at + Duration::from_millis((STATE_CHANGE_DURATION_MS * 3) / 10);
        let (peak_color, peak_alpha) = transient_wash(Some(&tr), at_peak).expect("wash at 30%");
        assert!((peak_alpha - WASH_PEAK_ALPHA).abs() < 0.002);
        assert_ne!(peak_color, palette.focus_accent);

        let at_end = tr.started_at + Duration::from_millis(STATE_CHANGE_DURATION_MS);
        assert_eq!(transient_wash(Some(&tr), at_end), None);

        let mid = lerp_color(palette.focus_accent, palette.flow_accent, 0.5);
        let naive_mid_r = (palette.focus_accent.r + palette.flow_accent.r) * 0.5;
        let naive_mid_g = (palette.focus_accent.g + palette.flow_accent.g) * 0.5;
        let naive_mid_b = (palette.focus_accent.b + palette.flow_accent.b) * 0.5;
        let lum_linear = 0.2126 * mid.r + 0.7152 * mid.g + 0.0722 * mid.b;
        let lum_naive = 0.2126 * naive_mid_r + 0.7152 * naive_mid_g + 0.0722 * naive_mid_b;
        assert!(lum_linear > lum_naive);
    }

    #[test]
    fn universal_state_change_covers_all_kind_transitions_and_respects_toggle() {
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

        // Idle -> Focus uses focus_accent directly
        let tr =
            detect_state_transition(&TimerState::Idle, false, &focus, false, &palette, true, now)
                .expect("Idle -> Focus");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.from_color, palette.focus_accent);
        assert_eq!(tr.to_color, palette.focus_accent);

        // Idle -> Flow starts directly at flow_accent
        let tr =
            detect_state_transition(&TimerState::Idle, false, &flow, false, &palette, true, now)
                .expect("Idle -> Flow");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.from_color, palette.flow_accent);
        assert_eq!(tr.to_color, palette.flow_accent);

        // Focus -> Flow crossfades from focus_accent to flow_accent
        let tr = detect_state_transition(&focus, false, &flow, false, &palette, true, now)
            .expect("Focus -> Flow");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.from_color, palette.focus_accent);
        assert_eq!(tr.to_color, palette.flow_accent);

        // AwaitingDecision -> Flow crossfades from break_accent to flow_accent
        let tr = detect_state_transition(&awaiting, false, &flow, false, &palette, true, now)
            .expect("AwaitingDecision -> Flow");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.from_color, palette.break_accent);
        assert_eq!(tr.to_color, palette.flow_accent);

        // Focus -> Paused -> Focus triggers StateChange both directions
        let tr = detect_state_transition(&focus, false, &focus, true, &palette, true, now)
            .expect("Focus -> Paused");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.from_color, palette.focus_accent);
        assert_eq!(tr.to_color, palette.paused_accent);

        let tr = detect_state_transition(&focus, true, &focus, false, &palette, true, now)
            .expect("Paused -> Focus");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.from_color, palette.paused_accent);
        assert_eq!(tr.to_color, palette.focus_accent);

        // ShortBreak / LongBreak
        let tr = detect_state_transition(&flow, false, &long_break, false, &palette, true, now)
            .expect("Flow -> LongBreak");
        assert_eq!(tr.kind, TransitionKind::StateChange);
        assert_eq!(tr.from_color, palette.flow_accent);
        assert_eq!(tr.to_color, palette.long_break_accent);

        let tr = detect_state_transition(&focus, false, &short_break, false, &palette, true, now)
            .expect("Focus -> ShortBreak");
        assert_eq!(tr.to_color, palette.break_accent);

        // Active -> Idle triggers IdleFade using outgoing color
        let tr =
            detect_state_transition(&flow, false, &TimerState::Idle, false, &palette, true, now)
                .expect("Flow -> Idle");
        assert_eq!(tr.kind, TransitionKind::IdleFade);
        assert_eq!(tr.duration, Duration::from_millis(IDLE_FADE_DURATION_MS));
        assert_eq!(tr.from_color, palette.flow_accent);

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
            ActiveTransition::state_change(palette.focus_accent, palette.flow_accent, now),
            ActiveTransition::idle_fade(palette.flow_accent, now),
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

        // IdleFade starts at WASH_PEAK_ALPHA and decays to 0.0
        let idle_fade = ActiveTransition::idle_fade(palette.flow_accent, now);
        let (_, start_alpha) = transient_wash(Some(&idle_fade), now).expect("idle fade start");
        assert!((start_alpha - WASH_PEAK_ALPHA).abs() < f32::EPSILON);

        // DoublePulse hits two clean 0 -> WASH_PEAK_ALPHA -> 0 cycles in 3600 ms
        let nudge =
            ActiveTransition::double_pulse(palette.flow_accent, FLOW_NUDGE_DURATION_MS, now);
        let (_, p1) = transient_wash(
            Some(&nudge),
            now + Duration::from_millis((FLOW_NUDGE_DURATION_MS * 15) / 100),
        )
        .expect("first wave peak");
        assert!((p1 - WASH_PEAK_ALPHA).abs() < 0.002);
        assert_eq!(
            transient_wash(
                Some(&nudge),
                now + Duration::from_millis(FLOW_NUDGE_DURATION_MS / 2),
            ),
            None
        );
        let (_, p2) = transient_wash(
            Some(&nudge),
            now + Duration::from_millis((FLOW_NUDGE_DURATION_MS * 65) / 100),
        )
        .expect("second wave peak");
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
