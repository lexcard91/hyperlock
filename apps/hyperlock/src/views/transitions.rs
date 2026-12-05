use std::time::{Duration, Instant};

use iced::Color;

use hyperlock_core::{BreakKind, TimerState};

use crate::theme::ThemePalette;

pub const ANIMATION_FRAME_MS: u64 = 33;
pub const IGNITION_DURATION_MS: u64 = 650;
pub const FLOW_CROSSFADE_DURATION_MS: u64 = 1800;
pub const IGNITION_WASH_PEAK_ALPHA: f32 = 0.22;
pub const STEADY_WASH_ALPHA: f32 = 0.07;
pub const IGNITION_BORDER_PEAK_ALPHA: f32 = 0.72;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionKind {
    Ignition,
    FlowCrossfade,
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

pub fn detect_phase1_transition(
    prev_state: &TimerState,
    next_state: &TimerState,
    palette: &ThemePalette,
    animations_enabled: bool,
    now: Instant,
) -> Option<ActiveTransition> {
    if !animations_enabled {
        return None;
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
        _ => None,
    }
}

pub fn state_wash_color(state: &TimerState, palette: &ThemePalette) -> Option<Color> {
    match state {
        TimerState::Idle => None,
        TimerState::Focus { .. } => Some(palette.focus_accent),
        TimerState::AwaitingDecision { next_break } => match next_break {
            BreakKind::Short => Some(palette.break_accent),
            BreakKind::Long => Some(palette.long_break_accent),
        },
        TimerState::FlowExtension { .. } => Some(palette.flow_accent),
        TimerState::CircuitBreaker { .. } => Some(palette.paused_accent),
        TimerState::ShortBreak { .. } => Some(palette.break_accent),
        TimerState::LongBreak { .. } => Some(palette.long_break_accent),
    }
}

pub fn ambient_wash(
    state: &TimerState,
    palette: &ThemePalette,
    transition: Option<&ActiveTransition>,
    now: Instant,
) -> Option<(Color, f32)> {
    if matches!(state, TimerState::Idle) {
        return None;
    }
    if let Some(tr) = transition {
        if !tr.is_finished(now) {
            let t = tr.progress(now);
            return match tr.kind {
                TransitionKind::Ignition => {
                    let eased = ease_out_cubic(t);
                    let alpha = IGNITION_WASH_PEAK_ALPHA
                        + (STEADY_WASH_ALPHA - IGNITION_WASH_PEAK_ALPHA) * eased;
                    Some((tr.to_color, alpha.clamp(0.0, IGNITION_WASH_PEAK_ALPHA)))
                }
                TransitionKind::FlowCrossfade => {
                    let eased = ease_in_out_cubic(t);
                    let color = lerp_color(tr.from_color, tr.to_color, eased);
                    Some((color, STEADY_WASH_ALPHA))
                }
            };
        }
    }
    state_wash_color(state, palette).map(|color| (color, STEADY_WASH_ALPHA))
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

pub fn ignition_border_sweep(
    transition: Option<&ActiveTransition>,
    now: Instant,
) -> Option<(f32, f32, Color)> {
    let tr = transition?;
    if tr.kind != TransitionKind::Ignition || tr.is_finished(now) {
        return None;
    }
    let t = tr.progress(now);
    let sweep_progress = ease_out_cubic(t);
    let alpha = (IGNITION_BORDER_PEAK_ALPHA * (1.0 - t)).clamp(0.0, IGNITION_BORDER_PEAK_ALPHA);
    Some((sweep_progress, alpha, tr.to_color))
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
    fn detect_phase1_transition_maps_states_and_respects_toggle() {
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

        let ig = detect_phase1_transition(&TimerState::Idle, &focus, &palette, true, now)
            .expect("Idle -> Focus triggers Ignition");
        assert_eq!(ig.kind, TransitionKind::Ignition);
        assert_eq!(ig.duration, Duration::from_millis(IGNITION_DURATION_MS));

        let cf1 = detect_phase1_transition(&focus, &flow, &palette, true, now)
            .expect("Focus -> FlowExtension triggers FlowCrossfade");
        assert_eq!(cf1.kind, TransitionKind::FlowCrossfade);
        assert_eq!(
            cf1.duration,
            Duration::from_millis(FLOW_CROSSFADE_DURATION_MS)
        );
        assert_eq!(cf1.from_color, palette.focus_accent);
        assert_eq!(cf1.to_color, palette.flow_accent);

        let cf2 = detect_phase1_transition(&awaiting, &flow, &palette, true, now)
            .expect("AwaitingDecision -> FlowExtension triggers FlowCrossfade");
        assert_eq!(cf2.kind, TransitionKind::FlowCrossfade);

        assert_eq!(
            detect_phase1_transition(&focus, &short_break, &palette, true, now),
            None
        );
        assert_eq!(
            detect_phase1_transition(&TimerState::Idle, &focus, &palette, false, now),
            None
        );
        assert_eq!(
            detect_phase1_transition(&focus, &flow, &palette, false, now),
            None
        );
    }

    #[test]
    fn ambient_wash_and_ignition_sweep_behave_per_spec() {
        let palette = test_palette();
        let now = Instant::now();
        let focus = TimerState::Focus {
            remaining_secs: 1500,
            total_secs: 1500,
        };
        let flow = TimerState::FlowExtension {
            elapsed_extra_secs: 10,
            max_extension_secs: 3600,
        };

        assert_eq!(ambient_wash(&TimerState::Idle, &palette, None, now), None);

        let ig = ActiveTransition::ignition(palette.focus_accent, now);
        let (_, peak_alpha) =
            ambient_wash(&focus, &palette, Some(&ig), now).expect("ignition wash");
        assert!((peak_alpha - IGNITION_WASH_PEAK_ALPHA).abs() < f32::EPSILON);
        let (_, sweep_alpha, _) =
            ignition_border_sweep(Some(&ig), now).expect("ignition border sweep at start");
        assert!((sweep_alpha - IGNITION_BORDER_PEAK_ALPHA).abs() < f32::EPSILON);

        let after_ig = now + Duration::from_millis(IGNITION_DURATION_MS);
        let (_, settled_alpha) =
            ambient_wash(&focus, &palette, Some(&ig), after_ig).expect("settled focus wash");
        assert!((settled_alpha - STEADY_WASH_ALPHA).abs() < f32::EPSILON);
        assert_eq!(ignition_border_sweep(Some(&ig), after_ig), None);

        let cf = ActiveTransition::flow_crossfade(palette.focus_accent, palette.flow_accent, now);
        let mid_cf = now + Duration::from_millis(FLOW_CROSSFADE_DURATION_MS / 2);
        let (_, cf_alpha) =
            ambient_wash(&flow, &palette, Some(&cf), mid_cf).expect("crossfade wash");
        assert!((cf_alpha - STEADY_WASH_ALPHA).abs() < f32::EPSILON);
        assert!(active_accent_override(Some(&cf), mid_cf).is_some());
        assert_eq!(ignition_border_sweep(Some(&cf), mid_cf), None);
    }
}
