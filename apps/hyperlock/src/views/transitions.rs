use std::time::{Duration, Instant};

use iced::Color;

use hyperlock_core::{BreakKind, TimerState};

use crate::theme::ThemePalette;

pub const ANIMATION_FRAME_MS: u64 = 33;

pub const IGNITION_DURATION_MS: u64 = 650;
pub const FLOW_CROSSFADE_DURATION_MS: u64 = 1600;
pub const AWAITING_PROMPT_DURATION_MS: u64 = 1200;
pub const PAUSE_TRANSITION_DURATION_MS: u64 = 500;
pub const BREAK_ENTER_DURATION_MS: u64 = 850;
pub const SESSION_END_DURATION_MS: u64 = 600;
pub const FLOW_NUDGE_DURATION_MS: u64 = 2200;
pub const STRICT_REMINDER_DURATION_MS: u64 = 1000;
pub const STRICT_RESET_DURATION_MS: u64 = 500;

pub const IGNITION_WASH_PEAK_ALPHA: f32 = 0.14;
pub const FLOW_WASH_PEAK_ALPHA: f32 = 0.09;
pub const BREAK_WASH_PEAK_ALPHA: f32 = 0.14;
pub const NUDGE_WASH_PEAK_ALPHA: f32 = 0.12;
pub const AWAITING_PULSE_PEAK_ALPHA: f32 = 0.12;
pub const PAUSE_WASH_PEAK_ALPHA: f32 = 0.11;
pub const SESSION_END_WASH_PEAK_ALPHA: f32 = 0.10;
pub const STRICT_WASH_PEAK_ALPHA: f32 = 0.14;
pub const DOT_HALO_PEAK_ALPHA: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionKind {
    Ignition,
    FlowCrossfade,
    AwaitingPrompt,
    PauseTransition,
    BreakEnter,
    SessionEnd,
    FlowNudge,
    StrictReminder,
    StrictReset,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientGlow {
    pub color: Color,
    pub wash_alpha: f32,
    pub dot_halo_alpha: f32,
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
    pub fn ignition(focus_color: Color, now: Instant) -> Self {
        Self {
            kind: TransitionKind::Ignition,
            started_at: now,
            duration: Duration::from_millis(IGNITION_DURATION_MS),
            from_color: focus_color,
            to_color: focus_color,
        }
    }

    pub fn flow_crossfade(focus_color: Color, flow_color: Color, now: Instant) -> Self {
        Self {
            kind: TransitionKind::FlowCrossfade,
            started_at: now,
            duration: Duration::from_millis(FLOW_CROSSFADE_DURATION_MS),
            from_color: focus_color,
            to_color: flow_color,
        }
    }

    pub fn awaiting_prompt(break_color: Color, now: Instant) -> Self {
        Self {
            kind: TransitionKind::AwaitingPrompt,
            started_at: now,
            duration: Duration::from_millis(AWAITING_PROMPT_DURATION_MS),
            from_color: break_color,
            to_color: break_color,
        }
    }

    pub fn pause_transition(paused_color: Color, now: Instant) -> Self {
        Self {
            kind: TransitionKind::PauseTransition,
            started_at: now,
            duration: Duration::from_millis(PAUSE_TRANSITION_DURATION_MS),
            from_color: paused_color,
            to_color: paused_color,
        }
    }

    pub fn break_enter(break_color: Color, now: Instant) -> Self {
        Self {
            kind: TransitionKind::BreakEnter,
            started_at: now,
            duration: Duration::from_millis(BREAK_ENTER_DURATION_MS),
            from_color: break_color,
            to_color: break_color,
        }
    }

    pub fn session_end(outgoing_color: Color, now: Instant) -> Self {
        Self {
            kind: TransitionKind::SessionEnd,
            started_at: now,
            duration: Duration::from_millis(SESSION_END_DURATION_MS),
            from_color: outgoing_color,
            to_color: outgoing_color,
        }
    }

    pub fn flow_nudge(flow_color: Color, now: Instant) -> Self {
        Self {
            kind: TransitionKind::FlowNudge,
            started_at: now,
            duration: Duration::from_millis(FLOW_NUDGE_DURATION_MS),
            from_color: flow_color,
            to_color: flow_color,
        }
    }

    pub fn strict_reminder(amber_color: Color, now: Instant) -> Self {
        Self {
            kind: TransitionKind::StrictReminder,
            started_at: now,
            duration: Duration::from_millis(STRICT_REMINDER_DURATION_MS),
            from_color: amber_color,
            to_color: amber_color,
        }
    }

    pub fn strict_reset(amber_color: Color, now: Instant) -> Self {
        Self {
            kind: TransitionKind::StrictReset,
            started_at: now,
            duration: Duration::from_millis(STRICT_RESET_DURATION_MS),
            from_color: amber_color,
            to_color: amber_color,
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

/// Rises cleanly from 0.0 to 1.0 during the first 20% and decays via `ease_out_cubic` back to 0.0 at t = 1.0.
pub fn rise_decay_envelope(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    if clamped <= 0.20 {
        ease_out_cubic(clamped / 0.20)
    } else {
        (1.0 - ease_out_cubic((clamped - 0.20) / 0.80)).clamp(0.0, 1.0)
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

pub fn outgoing_state_color(state: &TimerState, paused: bool, palette: &ThemePalette) -> Color {
    if paused {
        return palette.paused_accent;
    }
    match state {
        TimerState::Idle => palette.focus_accent,
        TimerState::Focus { .. } => palette.focus_accent,
        TimerState::AwaitingDecision { next_break } => match next_break {
            BreakKind::Short => palette.break_accent,
            BreakKind::Long => palette.long_break_accent,
        },
        TimerState::FlowExtension { .. } => palette.flow_accent,
        TimerState::CircuitBreaker { .. } => palette.paused_accent,
        TimerState::ShortBreak { .. } => palette.break_accent,
        TimerState::LongBreak { .. } => palette.long_break_accent,
    }
}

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

    if !prev_paused
        && next_paused
        && matches!(
            next_state,
            TimerState::Focus { .. } | TimerState::FlowExtension { .. }
        )
    {
        return Some(ActiveTransition::pause_transition(
            palette.paused_accent,
            now,
        ));
    }

    match (prev_state, next_state) {
        (TimerState::Idle, TimerState::Focus { .. }) => {
            Some(ActiveTransition::ignition(palette.focus_accent, now))
        }
        (
            TimerState::Focus { .. } | TimerState::AwaitingDecision { .. },
            TimerState::FlowExtension { .. },
        ) => Some(ActiveTransition::flow_crossfade(
            palette.focus_accent,
            palette.flow_accent,
            now,
        )),
        (TimerState::Focus { .. }, TimerState::AwaitingDecision { next_break }) => {
            let color = match next_break {
                BreakKind::Short => palette.break_accent,
                BreakKind::Long => palette.long_break_accent,
            };
            Some(ActiveTransition::awaiting_prompt(color, now))
        }
        (
            TimerState::Focus { .. }
            | TimerState::FlowExtension { .. }
            | TimerState::AwaitingDecision { .. },
            TimerState::ShortBreak { .. },
        ) => Some(ActiveTransition::break_enter(palette.break_accent, now)),
        (
            TimerState::Focus { .. }
            | TimerState::FlowExtension { .. }
            | TimerState::AwaitingDecision { .. },
            TimerState::LongBreak { .. },
        ) => Some(ActiveTransition::break_enter(
            palette.long_break_accent,
            now,
        )),
        (prev, TimerState::Idle) if !matches!(prev, TimerState::Idle) => {
            let outgoing = outgoing_state_color(prev, prev_paused, palette);
            Some(ActiveTransition::session_end(outgoing, now))
        }
        _ => None,
    }
}

/// Strictly transient glow: returns `None` (0.0 opacity) whenever no transition is running or once finished.
pub fn transient_glow(
    transition: Option<&ActiveTransition>,
    now: Instant,
) -> Option<TransientGlow> {
    let tr = transition?;
    if tr.is_finished(now) {
        return None;
    }
    let t = tr.progress(now);
    let (color, wash_alpha, dot_halo_alpha) = match tr.kind {
        TransitionKind::Ignition => {
            let env = rise_decay_envelope(t);
            (
                tr.to_color,
                IGNITION_WASH_PEAK_ALPHA * env,
                DOT_HALO_PEAK_ALPHA * env,
            )
        }
        TransitionKind::FlowCrossfade => {
            let env = rise_decay_envelope(t);
            let color = lerp_color(tr.from_color, tr.to_color, ease_in_out_cubic(t));
            (
                color,
                FLOW_WASH_PEAK_ALPHA * env,
                DOT_HALO_PEAK_ALPHA * (FLOW_WASH_PEAK_ALPHA / IGNITION_WASH_PEAK_ALPHA) * env,
            )
        }
        TransitionKind::AwaitingPrompt => {
            let env = rise_decay_envelope(t);
            (
                tr.to_color,
                AWAITING_PULSE_PEAK_ALPHA * env,
                DOT_HALO_PEAK_ALPHA * env,
            )
        }
        TransitionKind::PauseTransition => {
            let env = rise_decay_envelope(t);
            (
                tr.to_color,
                PAUSE_WASH_PEAK_ALPHA * env,
                DOT_HALO_PEAK_ALPHA * env,
            )
        }
        TransitionKind::BreakEnter => {
            let env = rise_decay_envelope(t);
            (
                tr.to_color,
                BREAK_WASH_PEAK_ALPHA * env,
                DOT_HALO_PEAK_ALPHA * env,
            )
        }
        TransitionKind::SessionEnd => {
            let decay = (1.0 - ease_out_cubic(t)).clamp(0.0, 1.0);
            (
                tr.from_color,
                SESSION_END_WASH_PEAK_ALPHA * decay,
                DOT_HALO_PEAK_ALPHA * decay,
            )
        }
        TransitionKind::FlowNudge => {
            let sub_t = if t < 0.5 { t * 2.0 } else { (t - 0.5) * 2.0 };
            let env = rise_decay_envelope(sub_t);
            (
                tr.to_color,
                NUDGE_WASH_PEAK_ALPHA * env,
                DOT_HALO_PEAK_ALPHA * env,
            )
        }
        TransitionKind::StrictReminder | TransitionKind::StrictReset => {
            let env = rise_decay_envelope(t);
            (
                tr.to_color,
                STRICT_WASH_PEAK_ALPHA * env,
                DOT_HALO_PEAK_ALPHA * env,
            )
        }
    };

    if wash_alpha <= 0.0005 && dot_halo_alpha <= 0.0005 {
        return None;
    }

    Some(TransientGlow {
        color,
        wash_alpha,
        dot_halo_alpha,
    })
}

pub fn active_accent_override(
    transition: Option<&ActiveTransition>,
    now: Instant,
) -> Option<Color> {
    let tr = transition?;
    if tr.kind == TransitionKind::FlowCrossfade && !tr.is_finished(now) {
        let eased = ease_in_out_cubic(tr.progress(now));
        Some(lerp_color(tr.from_color, tr.to_color, eased))
    } else {
        None
    }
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
        let tr = ActiveTransition::ignition(Color::from_rgb(0.05, 0.58, 0.53), start);

        assert!((tr.progress(start) - 0.0).abs() < f32::EPSILON);
        assert!(!tr.is_finished(start));

        let mid = start + Duration::from_millis(IGNITION_DURATION_MS / 2);
        let mid_p = tr.progress(mid);
        assert!(mid_p > 0.45 && mid_p < 0.55);
        assert!(!tr.is_finished(mid));

        let end = start + Duration::from_millis(IGNITION_DURATION_MS);
        assert!((tr.progress(end) - 1.0).abs() < f32::EPSILON);
        assert!(tr.is_finished(end));

        let past = start + Duration::from_millis(IGNITION_DURATION_MS * 3);
        assert!((tr.progress(past) - 1.0).abs() < f32::EPSILON);
        assert!(tr.is_finished(past));
    }

    #[test]
    fn easing_curves_are_monotonic_and_linear_rgb_crossfade_avoids_muddy_midpoint() {
        let mut prev_out = -0.1_f32;
        let mut prev_in_out = -0.1_f32;
        for step in 0..=20 {
            let t = step as f32 / 20.0;
            let o = ease_out_cubic(t);
            let io = ease_in_out_cubic(t);
            assert!(o >= prev_out && (0.0..=1.0).contains(&o));
            assert!(io >= prev_in_out && (0.0..=1.0).contains(&io));
            prev_out = o;
            prev_in_out = io;
        }
        assert!((ease_out_cubic(0.0) - 0.0).abs() < f32::EPSILON);
        assert!((ease_out_cubic(1.0) - 1.0).abs() < f32::EPSILON);
        assert!((ease_in_out_cubic(0.0) - 0.0).abs() < f32::EPSILON);
        assert!((ease_in_out_cubic(1.0) - 1.0).abs() < f32::EPSILON);

        assert!((rise_decay_envelope(0.0) - 0.0).abs() < f32::EPSILON);
        assert!((rise_decay_envelope(0.20) - 1.0).abs() < f32::EPSILON);
        assert!((rise_decay_envelope(1.0) - 0.0).abs() < f32::EPSILON);

        let palette = test_palette();
        let mid = lerp_color(palette.focus_accent, palette.flow_accent, 0.5);
        let naive_mid_r = (palette.focus_accent.r + palette.flow_accent.r) * 0.5;
        let naive_mid_g = (palette.focus_accent.g + palette.flow_accent.g) * 0.5;
        let naive_mid_b = (palette.focus_accent.b + palette.flow_accent.b) * 0.5;
        // Linear-light interpolation produces strictly brighter perceptual luminance than naive sRGB mix.
        let lum_linear = 0.2126 * mid.r + 0.7152 * mid.g + 0.0722 * mid.b;
        let lum_naive = 0.2126 * naive_mid_r + 0.7152 * naive_mid_g + 0.0722 * naive_mid_b;
        assert!(lum_linear > lum_naive);
    }

    #[test]
    fn detect_state_transition_covers_all_phase_transitions_and_respects_toggle() {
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

        let ig =
            detect_state_transition(&TimerState::Idle, false, &focus, false, &palette, true, now)
                .expect("Idle -> Focus triggers Ignition");
        assert_eq!(ig.kind, TransitionKind::Ignition);
        assert_eq!(ig.duration, Duration::from_millis(IGNITION_DURATION_MS));

        let cf1 = detect_state_transition(&focus, false, &flow, false, &palette, true, now)
            .expect("Focus -> FlowExtension triggers FlowCrossfade");
        assert_eq!(cf1.kind, TransitionKind::FlowCrossfade);
        assert_eq!(
            cf1.duration,
            Duration::from_millis(FLOW_CROSSFADE_DURATION_MS)
        );
        assert_eq!(cf1.from_color, palette.focus_accent);
        assert_eq!(cf1.to_color, palette.flow_accent);

        let cf2 = detect_state_transition(&awaiting, false, &flow, false, &palette, true, now)
            .expect("AwaitingDecision -> FlowExtension triggers FlowCrossfade");
        assert_eq!(cf2.kind, TransitionKind::FlowCrossfade);

        let ap = detect_state_transition(&focus, false, &awaiting, false, &palette, true, now)
            .expect("Focus -> AwaitingDecision triggers AwaitingPrompt");
        assert_eq!(ap.kind, TransitionKind::AwaitingPrompt);
        assert_eq!(
            ap.duration,
            Duration::from_millis(AWAITING_PROMPT_DURATION_MS)
        );

        let pause = detect_state_transition(&focus, false, &focus, true, &palette, true, now)
            .expect("Focus -> Paused triggers PauseTransition");
        assert_eq!(pause.kind, TransitionKind::PauseTransition);
        assert_eq!(pause.to_color, palette.paused_accent);

        let pause_flow = detect_state_transition(&flow, false, &flow, true, &palette, true, now)
            .expect("Flow -> Paused triggers PauseTransition");
        assert_eq!(pause_flow.kind, TransitionKind::PauseTransition);

        let be_short =
            detect_state_transition(&focus, false, &short_break, false, &palette, true, now)
                .expect("Focus -> ShortBreak triggers BreakEnter");
        assert_eq!(be_short.kind, TransitionKind::BreakEnter);
        assert_eq!(be_short.to_color, palette.break_accent);

        let be_long =
            detect_state_transition(&awaiting, false, &long_break, false, &palette, true, now)
                .expect("Awaiting -> LongBreak triggers BreakEnter");
        assert_eq!(be_long.kind, TransitionKind::BreakEnter);
        assert_eq!(be_long.to_color, palette.long_break_accent);

        let se =
            detect_state_transition(&flow, false, &TimerState::Idle, false, &palette, true, now)
                .expect("Active -> Idle triggers SessionEnd");
        assert_eq!(se.kind, TransitionKind::SessionEnd);
        assert_eq!(se.from_color, palette.flow_accent);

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
        assert_eq!(
            detect_state_transition(&focus, false, &awaiting, false, &palette, false, now),
            None
        );
        assert_eq!(
            detect_state_transition(&focus, false, &focus, false, &palette, true, now),
            None
        );
    }

    #[test]
    fn all_transition_kinds_are_finite_and_return_zero_alpha_when_finished() {
        let palette = test_palette();
        let now = Instant::now();

        assert_eq!(transient_glow(None, now), None);

        let transitions = [
            ActiveTransition::ignition(palette.focus_accent, now),
            ActiveTransition::flow_crossfade(palette.focus_accent, palette.flow_accent, now),
            ActiveTransition::awaiting_prompt(palette.break_accent, now),
            ActiveTransition::pause_transition(palette.paused_accent, now),
            ActiveTransition::break_enter(palette.break_accent, now),
            ActiveTransition::session_end(palette.flow_accent, now),
            ActiveTransition::flow_nudge(palette.flow_accent, now),
            ActiveTransition::strict_reminder(palette.paused_accent, now),
            ActiveTransition::strict_reset(palette.paused_accent, now),
        ];

        for tr in transitions {
            let peak_sample = tr.started_at + tr.duration / 5;
            let sample = transient_glow(Some(&tr), peak_sample)
                .expect("active transition emits transient wash and dot halo before end");
            assert!(sample.wash_alpha > 0.0);
            assert!(sample.dot_halo_alpha > 0.0);

            let end = tr.started_at + tr.duration;
            assert!(tr.is_finished(end));
            assert_eq!(transient_glow(Some(&tr), end), None);

            let after = end + Duration::from_secs(5);
            assert!(tr.is_finished(after));
            assert_eq!(transient_glow(Some(&tr), after), None);
        }

        // Verify SessionEnd fades monotonically from 0.10 to 0.0
        let se = ActiveTransition::session_end(palette.flow_accent, now);
        let se_start = transient_glow(Some(&se), now).expect("session end starts at peak");
        assert!((se_start.wash_alpha - SESSION_END_WASH_PEAK_ALPHA).abs() < f32::EPSILON);
        assert!((se_start.dot_halo_alpha - DOT_HALO_PEAK_ALPHA).abs() < f32::EPSILON);

        // Verify FlowNudge pulses twice within its 2200 ms window
        let nudge = ActiveTransition::flow_nudge(palette.flow_accent, now);
        let pulse1 = transient_glow(
            Some(&nudge),
            now + Duration::from_millis(FLOW_NUDGE_DURATION_MS / 10),
        )
        .expect("first nudge pulse");
        assert!((pulse1.wash_alpha - NUDGE_WASH_PEAK_ALPHA).abs() < 0.005);
        assert!(transient_glow(
            Some(&nudge),
            now + Duration::from_millis(FLOW_NUDGE_DURATION_MS / 2),
        )
        .is_none());
        let pulse2 = transient_glow(
            Some(&nudge),
            now + Duration::from_millis((FLOW_NUDGE_DURATION_MS * 6) / 10),
        )
        .expect("second nudge pulse");
        assert!((pulse2.wash_alpha - NUDGE_WASH_PEAK_ALPHA).abs() < 0.005);
    }
}
