use iced::mouse;
use iced::widget::{canvas, container};
use iced::{Color, Element, Length, Padding, Point, Rectangle, Renderer, Theme};

use hyperlock_config::StatePalette;

use crate::app::Message;
use crate::theme::{rgb8, ThemePalette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorizonPhase {
    Focus,
    FlowExtension,
    Paused,
    CircuitBreaker,
    ShortBreak,
    LongBreak,
}

#[derive(Debug, Clone, Copy)]
pub struct HorizonBar {
    pub progress: f32,
    pub phase: HorizonPhase,
    pub palette: ThemePalette,
}

impl HorizonBar {
    pub fn view<'a>(
        progress: f32,
        phase: HorizonPhase,
        palette: ThemePalette,
    ) -> Element<'a, Message> {
        container(
            canvas(Self {
                progress: progress.clamp(0.0, 1.0),
                phase,
                palette,
            })
            .width(Length::Fill)
            .height(Length::Fixed(3.0)),
        )
        .width(Length::Fill)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 1.2,
            left: 0.0,
        })
        .into()
    }
}

fn inner_corner_inset(y_in_bar: f32, bar_height: f32) -> f32 {
    const OUTER_RADIUS: f32 = 8.0;
    const BORDER_INSET: f32 = 1.2;
    let inner_r = OUTER_RADIUS - BORDER_INSET;
    let dist_from_bottom = BORDER_INSET + (bar_height - y_in_bar).max(0.0);
    let dy = (OUTER_RADIUS - dist_from_bottom).max(0.0);
    let dx = (inner_r * inner_r - dy * dy).max(0.0).sqrt();
    (OUTER_RADIUS - dx).max(BORDER_INSET)
}

fn build_clipped_bar_path(width: f32, height: f32, max_x: f32) -> Option<canvas::Path> {
    const STEPS: usize = 8;
    let mut rows: Vec<(f32, f32, f32)> = Vec::with_capacity(STEPS + 1);
    for i in 0..=STEPS {
        let t = height * (i as f32 / STEPS as f32);
        let inset = inner_corner_inset(t, height);
        let lx = inset;
        let rx = (width - inset).min(max_x);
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
        let bar_height = 3.0_f32;
        let track_width = bounds.width.max(1.0);

        if let Some(track) = build_clipped_bar_path(track_width, bar_height, track_width) {
            frame.fill(&track, self.palette.muted_bg);
        }

        let fill_width = (track_width * self.progress).clamp(0.0, track_width);
        if fill_width > 0.5 {
            if let Some(fill_path) = build_clipped_bar_path(track_width, bar_height, fill_width) {
                let use_rainbow = self.palette.state_palette == StatePalette::Rainbow
                    && !matches!(
                        self.phase,
                        HorizonPhase::Paused | HorizonPhase::CircuitBreaker
                    );

                if use_rainbow {
                    let gradient = canvas::gradient::Linear::new(
                        Point::new(0.0, 0.0),
                        Point::new(track_width, 0.0),
                    )
                    .add_stop(0.00, rgb8(236, 72, 153)) // #EC4899 Pink
                    .add_stop(0.25, rgb8(139, 92, 246)) // #8B5CF6 Violet
                    .add_stop(0.50, rgb8(59, 130, 246)) // #3B82F6 Blue
                    .add_stop(0.75, rgb8(16, 185, 129)) // #10B981 Emerald
                    .add_stop(1.00, rgb8(245, 158, 11)); // #F59E0B Amber
                    frame.fill(&fill_path, gradient);
                } else {
                    let color: Color = match self.phase {
                        HorizonPhase::Focus => self.palette.focus_accent,
                        HorizonPhase::FlowExtension => self.palette.flow_accent,
                        HorizonPhase::Paused | HorizonPhase::CircuitBreaker => {
                            self.palette.paused_accent
                        }
                        HorizonPhase::ShortBreak => self.palette.break_accent,
                        HorizonPhase::LongBreak => self.palette.long_break_accent,
                    };
                    frame.fill(&fill_path, color);
                }
            }
        }

        vec![frame.into_geometry()]
    }
}
