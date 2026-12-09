use iced::mouse;
use iced::widget::canvas;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Theme};

use crate::app::Message;
use crate::theme::{blend_opaque, ThemePalette, BUBBLE_CORNER_RADIUS, STRICT_WARNING_AMBER};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorizonPhase {
    Focus,
    FlowExtension,
    CircuitBreaker,
    ShortBreak,
    LongBreak,
}

#[derive(Debug, Clone, Copy)]
pub struct HorizonBar {
    pub progress: f32,
    pub phase: HorizonPhase,
    pub palette: ThemePalette,
    pub border_inset: f32,
}

impl HorizonBar {
    pub fn view_with_inset<'a>(
        progress: f32,
        phase: HorizonPhase,
        palette: ThemePalette,
        border_inset: f32,
    ) -> Element<'a, Message> {
        let inset = border_inset.max(1.0);
        canvas(Self {
            progress: progress.clamp(0.0, 1.0),
            phase,
            palette,
            border_inset: inset,
        })
        .width(Length::Fill)
        .height(Length::Fixed(2.0 + inset))
        .into()
    }
}

fn inner_corner_inset(y_in_bar: f32, bar_height: f32, inner_radius: f32) -> f32 {
    let dist_from_bottom = (bar_height - y_in_bar).max(0.0);
    let dy = (inner_radius - dist_from_bottom).max(0.0);
    let dx = (inner_radius * inner_radius - dy * dy).max(0.0).sqrt();
    (inner_radius - dx).max(0.0)
}

fn build_clipped_bar_path(
    left_offset: f32,
    inner_width: f32,
    height: f32,
    inner_radius: f32,
    max_fill: f32,
) -> Option<canvas::Path> {
    const STEPS: usize = 8;
    let mut rows: Vec<(f32, f32, f32)> = Vec::with_capacity(STEPS + 1);
    for i in 0..=STEPS {
        let t = height * (i as f32 / STEPS as f32);
        let curve = inner_corner_inset(t, height, inner_radius);
        let lx = left_offset + curve;
        let rx = left_offset + (inner_width - curve).min(max_fill);
        if rx > lx + 0.25 {
            rows.push((t, lx, rx));
        }
    }
    let first = *rows.first()?;
    let last = *rows.last()?;
    Some(canvas::Path::new(|b| {
        b.move_to(Point::new(first.1, first.0));
        for &(t, lx, _) in &rows[1..] {
            b.line_to(Point::new(lx, t));
        }
        b.line_to(Point::new(last.2, last.0));
        for &(t, _, rx) in rows.iter().rev().skip(1) {
            b.line_to(Point::new(rx, t));
        }
        b.close();
    }))
}

impl canvas::Program<Message> for HorizonBar {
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
        let inset = self.border_inset;
        let bar_height = (bounds.height - inset).max(1.5);
        let inner_width = (bounds.width - inset * 2.0).max(1.0);
        let inner_radius = (BUBBLE_CORNER_RADIUS - inset).max(2.0);
        let track_color = blend_opaque(self.palette.border, self.palette.canvas_bg, 0.40);

        if let Some(track) =
            build_clipped_bar_path(inset, inner_width, bar_height, inner_radius, inner_width)
        {
            frame.fill(&track, track_color);
        }

        let fill_width = (inner_width * self.progress).clamp(0.0, inner_width);
        if fill_width > 0.5 {
            if let Some(fill_path) =
                build_clipped_bar_path(inset, inner_width, bar_height, inner_radius, fill_width)
            {
                let color: Color = match self.phase {
                    HorizonPhase::Focus => self.palette.focus_accent,
                    HorizonPhase::FlowExtension => self.palette.flow_accent,
                    HorizonPhase::CircuitBreaker => STRICT_WARNING_AMBER,
                    HorizonPhase::ShortBreak => self.palette.break_accent,
                    HorizonPhase::LongBreak => self.palette.long_break_accent,
                };
                frame.fill(&fill_path, color);
            }
        }

        vec![frame.into_geometry()]
    }
}
