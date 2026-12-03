use hyperlock_config::{BubbleAnchor, BubblePlacement};

use crate::MonitorWorkArea;

const MIN_FREE_CLAMP_MARGIN: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapResolution {
    pub x: f32,
    pub y: f32,
    pub placement: BubblePlacement,
}

fn sanitize_margin(margin: f32) -> f32 {
    if margin.is_finite() {
        margin.max(0.0)
    } else {
        16.0
    }
}

fn monitor_contains_point(monitor: &MonitorWorkArea, px: f32, py: f32) -> bool {
    px >= monitor.x
        && px <= monitor.x + monitor.width
        && py >= monitor.y
        && py <= monitor.y + monitor.height
}

/// Computes the exact logical top-left coordinate for an anchor inside a monitor work area.
pub fn anchor_point_in_monitor(
    anchor: BubbleAnchor,
    monitor: &MonitorWorkArea,
    pill_size: (f32, f32),
    margin: f32,
) -> (f32, f32) {
    let m = sanitize_margin(margin);
    let pw = pill_size.0.max(1.0);
    let ph = pill_size.1.max(1.0);

    let left_x = monitor.x + m;
    let center_x = monitor.x + ((monitor.width - pw) * 0.5).max(0.0);
    let right_x = (monitor.x + monitor.width - pw - m).max(left_x);

    let top_y = monitor.y + m;
    let bottom_y = (monitor.y + monitor.height - ph - m).max(top_y);

    match anchor {
        BubbleAnchor::TopLeft => (left_x, top_y),
        BubbleAnchor::TopCenter => (center_x, top_y),
        BubbleAnchor::TopRight => (right_x, top_y),
        BubbleAnchor::BottomLeft => (left_x, bottom_y),
        BubbleAnchor::BottomCenter => (center_x, bottom_y),
        BubbleAnchor::BottomRight => (right_x, bottom_y),
    }
}

/// Selects the monitor whose work area contains the pill center, or the nearest monitor if outside.
pub fn select_target_monitor<'a>(
    current_pos: (f32, f32),
    pill_size: (f32, f32),
    monitors: &'a [MonitorWorkArea],
) -> Option<&'a MonitorWorkArea> {
    if monitors.is_empty() {
        return None;
    }

    let cx = current_pos.0 + pill_size.0.max(1.0) * 0.5;
    let cy = current_pos.1 + pill_size.1.max(1.0) * 0.5;

    if let Some(containing) = monitors.iter().find(|m| monitor_contains_point(m, cx, cy)) {
        return Some(containing);
    }

    let mut best: Option<(&MonitorWorkArea, f32)> = None;
    for monitor in monitors {
        let clamped_x = cx.clamp(monitor.x, monitor.x + monitor.width);
        let clamped_y = cy.clamp(monitor.y, monitor.y + monitor.height);
        let dist_sq = (cx - clamped_x).powi(2) + (cy - clamped_y).powi(2);
        let replace = match best {
            None => true,
            Some((_, best_dist_sq)) => dist_sq < best_dist_sq,
        };
        if replace {
            best = Some((monitor, dist_sq));
        }
    }
    best.map(|(m, _)| m)
}

pub fn clamp_free_in_monitor(
    pos: (f32, f32),
    pill_size: (f32, f32),
    monitor: &MonitorWorkArea,
    margin: f32,
) -> (f32, f32) {
    let pw = pill_size.0.max(1.0);
    let ph = pill_size.1.max(1.0);
    let clamp_margin = MIN_FREE_CLAMP_MARGIN.min(sanitize_margin(margin));

    let min_x = monitor.x + clamp_margin;
    let max_x = (monitor.x + monitor.width - pw - clamp_margin).max(min_x);
    let min_y = monitor.y + clamp_margin;
    let max_y = (monitor.y + monitor.height - ph - clamp_margin).max(min_y);

    let safe_x = if pos.0.is_finite() { pos.0 } else { min_x };
    let safe_y = if pos.1.is_finite() { pos.1 } else { min_y };

    (safe_x.clamp(min_x, max_x), safe_y.clamp(min_y, max_y))
}

/// Resolves the final placement of the pill after dragging, applying optional soft magnetic snap
/// toward the 6 natural monitor anchors or softly clamping inside the monitor work area.
pub fn resolve_bubble_placement(
    current_pos: (f32, f32),
    pill_size: (f32, f32),
    monitors: &[MonitorWorkArea],
    margin: f32,
    threshold: f32,
    snap_enabled: bool,
) -> SnapResolution {
    let Some(monitor) = select_target_monitor(current_pos, pill_size, monitors) else {
        let x = if current_pos.0.is_finite() {
            current_pos.0
        } else {
            16.0
        };
        let y = if current_pos.1.is_finite() {
            current_pos.1
        } else {
            16.0
        };
        return SnapResolution {
            x,
            y,
            placement: BubblePlacement::Free { x, y },
        };
    };

    let m = sanitize_margin(margin);
    let effective_threshold = if threshold.is_finite() {
        threshold.max(0.0)
    } else {
        48.0
    };

    if snap_enabled {
        let mut closest: Option<(BubbleAnchor, (f32, f32), f32)> = None;
        for anchor in BubbleAnchor::ALL {
            let candidate = anchor_point_in_monitor(anchor, monitor, pill_size, m);
            let dist = ((current_pos.0 - candidate.0).powi(2)
                + (current_pos.1 - candidate.1).powi(2))
            .sqrt();
            let replace = match closest {
                None => true,
                Some((_, _, best_dist)) => dist < best_dist,
            };
            if replace {
                closest = Some((anchor, candidate, dist));
            }
        }

        if let Some((anchor, (ax, ay), dist)) = closest {
            if dist <= effective_threshold {
                return SnapResolution {
                    x: ax,
                    y: ay,
                    placement: BubblePlacement::Anchor(anchor),
                };
            }
        }
    }

    let (x, y) = clamp_free_in_monitor(current_pos, pill_size, monitor, m);
    SnapResolution {
        x,
        y,
        placement: BubblePlacement::Free { x, y },
    }
}

/// Resolves startup coordinates from a saved placement, safely migrating coordinates from any
/// disconnected secondary monitor back onto the primary monitor's work area.
pub fn resolve_startup_position(
    saved: &BubblePlacement,
    pill_size: (f32, f32),
    monitors: &[MonitorWorkArea],
    margin: f32,
) -> (f32, f32) {
    let Some(primary) = monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
    else {
        return match saved {
            BubblePlacement::Anchor(_) => (16.0, 16.0),
            BubblePlacement::Free { x, y } => (*x, *y),
        };
    };

    let m = sanitize_margin(margin);
    match saved {
        BubblePlacement::Anchor(anchor) => anchor_point_in_monitor(*anchor, primary, pill_size, m),
        BubblePlacement::Free { x, y } => {
            if !x.is_finite() || !y.is_finite() {
                return anchor_point_in_monitor(BubbleAnchor::TopRight, primary, pill_size, m);
            }
            let pw = pill_size.0.max(1.0);
            let ph = pill_size.1.max(1.0);
            let cx = *x + pw * 0.5;
            let cy = *y + ph * 0.5;

            if let Some(connected) = monitors
                .iter()
                .find(|mon| monitor_contains_point(mon, cx, cy))
            {
                clamp_free_in_monitor((*x, *y), pill_size, connected, m)
            } else {
                clamp_free_in_monitor((*x, *y), pill_size, primary, m)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PILL: (f32, f32) = (320.0, 52.0);
    const MARGIN: f32 = 16.0;
    const THRESHOLD: f32 = 48.0;

    fn primary_1080p() -> MonitorWorkArea {
        MonitorWorkArea {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1040.0,
            is_primary: true,
        }
    }

    fn left_secondary() -> MonitorWorkArea {
        MonitorWorkArea {
            x: -1920.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
            is_primary: false,
        }
    }

    #[test]
    fn snaps_to_each_of_the_six_anchors_within_threshold() {
        let monitors = [primary_1080p()];
        for anchor in BubbleAnchor::ALL {
            let exact = anchor_point_in_monitor(anchor, &monitors[0], PILL, MARGIN);
            let near = (exact.0 + 18.0, exact.1 - 12.0);
            let res = resolve_bubble_placement(near, PILL, &monitors, MARGIN, THRESHOLD, true);
            assert_eq!(res.placement, BubblePlacement::Anchor(anchor));
            assert!((res.x - exact.0).abs() < 0.01);
            assert!((res.y - exact.1).abs() < 0.01);
        }
    }

    #[test]
    fn preserves_free_placement_outside_threshold_with_soft_clamp() {
        let monitors = [primary_1080p()];
        let free_spot = (540.0, 410.0);
        let res = resolve_bubble_placement(free_spot, PILL, &monitors, MARGIN, THRESHOLD, true);
        assert_eq!(res.placement, BubblePlacement::Free { x: 540.0, y: 410.0 });

        // Out-of-bounds below taskbar clamps smoothly inside work area with 4px clearance
        let below_taskbar = (720.0, 1035.0);
        let clamped =
            resolve_bubble_placement(below_taskbar, PILL, &monitors, MARGIN, THRESHOLD, true);
        assert_eq!(
            clamped.placement,
            BubblePlacement::Free {
                x: 720.0,
                y: 1040.0 - 52.0 - 4.0
            }
        );
    }

    #[test]
    fn disabling_magnetic_snap_never_snaps_even_next_to_anchor() {
        let monitors = [primary_1080p()];
        let exact_tr = anchor_point_in_monitor(BubbleAnchor::TopRight, &monitors[0], PILL, MARGIN);
        let near_tr = (exact_tr.0 - 5.0, exact_tr.1 + 5.0);
        let res = resolve_bubble_placement(near_tr, PILL, &monitors, MARGIN, THRESHOLD, false);
        assert_eq!(
            res.placement,
            BubblePlacement::Free {
                x: near_tr.0,
                y: near_tr.1
            }
        );
    }

    #[test]
    fn supports_negative_x_secondary_monitor_for_snapping_and_free_positions() {
        let monitors = [left_secondary(), primary_1080p()];
        let left_tl = anchor_point_in_monitor(BubbleAnchor::TopLeft, &monitors[0], PILL, MARGIN);
        assert_eq!(left_tl, (-1904.0, 16.0));

        let near_left_tl = (-1885.0, 28.0);
        let res = resolve_bubble_placement(near_left_tl, PILL, &monitors, MARGIN, THRESHOLD, true);
        assert_eq!(
            res.placement,
            BubblePlacement::Anchor(BubbleAnchor::TopLeft)
        );
        assert_eq!((res.x, res.y), (-1904.0, 16.0));

        let free_left = (-980.0, 320.0);
        let res_free =
            resolve_bubble_placement(free_left, PILL, &monitors, MARGIN, THRESHOLD, true);
        assert_eq!(
            res_free.placement,
            BubblePlacement::Free {
                x: -980.0,
                y: 320.0
            }
        );
    }

    #[test]
    fn startup_position_recovers_onto_primary_when_secondary_monitor_disconnects() {
        let primary_only = [primary_1080p()];
        let disconnected_free = BubblePlacement::Free {
            x: -1100.0,
            y: 300.0,
        };
        let (sx, sy) = resolve_startup_position(&disconnected_free, PILL, &primary_only, MARGIN);
        assert!(sx >= 4.0 && sx <= 1920.0 - PILL.0 - 4.0);
        assert!((sy - 300.0).abs() < 0.01);

        let connected_both = [left_secondary(), primary_1080p()];
        let (lx, ly) = resolve_startup_position(&disconnected_free, PILL, &connected_both, MARGIN);
        assert_eq!((lx, ly), (-1100.0, 300.0));
    }
}
