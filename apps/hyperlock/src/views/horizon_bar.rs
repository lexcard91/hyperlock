use iced::mouse;
use iced::widget::canvas;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::app::Message;
use crate::theme::{
    ACCENT_BREAK, ACCENT_FLOW, ACCENT_FOCUS, ACCENT_FRICTION, BORDER_HAIRLINE, SURFACE_ELEVATED,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorizonPhase {
    Idle,
    Focus,
    FlowExtension,
    CircuitBreaker,
    Break,
}

#[derive(Debug, Clone, Copy)]
pub struct HorizonBar {
    pub progress: f32,
    pub phase: HorizonPhase,
}

impl HorizonBar {
    pub fn view<'a>(progress: f32, phase: HorizonPhase) -> Element<'a, Message> {
        canvas(Self {
            progress: progress.clamp(0.0, 1.0),
            phase,
        })
        .width(Length::Fill)
        .height(Length::Fixed(8.0))
        .into()
    }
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
        let bar_height = 6.0_f32;
        let y = (bounds.height - bar_height).max(0.0) / 2.0;
        let track_size = Size::new(bounds.width.max(6.0), bar_height);
        let radius = 3.0.into();

        // Background track
        let track = canvas::Path::rounded_rectangle(Point::new(0.0, y), track_size, radius);
        frame.fill(&track, SURFACE_ELEVATED);
        frame.stroke(
            &track,
            canvas::Stroke::default()
                .with_width(1.0)
                .with_color(BORDER_HAIRLINE),
        );

        let fill_width = match self.phase {
            HorizonPhase::Idle => 0.0,
            _ => (bounds.width * self.progress).clamp(0.0, bounds.width),
        };

        if fill_width > 0.5 {
            let clamped_w = fill_width.max(8.0).min(bounds.width);
            let fill_path = canvas::Path::rounded_rectangle(
                Point::new(0.0, y),
                Size::new(clamped_w, bar_height),
                radius,
            );

            let (start_color, end_color) = match self.phase {
                HorizonPhase::Idle => (ACCENT_FOCUS, ACCENT_FOCUS),
                HorizonPhase::Focus => {
                    // Smoothly blends amber toward deep violet as Focus nears completion.
                    let blend = self.progress.powf(2.0) * 0.45;
                    (ACCENT_FOCUS, lerp_color(ACCENT_FOCUS, ACCENT_FLOW, blend))
                }
                HorizonPhase::FlowExtension => {
                    (lerp_color(ACCENT_FOCUS, ACCENT_FLOW, 0.45), ACCENT_FLOW)
                }
                HorizonPhase::CircuitBreaker => (ACCENT_FLOW, ACCENT_FRICTION),
                HorizonPhase::Break => (ACCENT_BREAK, Color::from_rgb8(52, 211, 153)),
            };

            let gradient =
                canvas::gradient::Linear::new(Point::new(0.0, y), Point::new(clamped_w, y))
                    .add_stop(0.0, start_color)
                    .add_stop(1.0, end_color);

            frame.fill(&fill_path, gradient);

            // Subtle luminous tip marker to aid peripheral time awareness without numbers.
            let tip_x = (clamped_w - 3.0).max(2.0);
            let tip = canvas::Path::circle(Point::new(tip_x, y + bar_height / 2.0), 2.5);
            frame.fill(&tip, Color::from_rgba8(255, 255, 255, 0.80));
        }

        vec![frame.into_geometry()]
    }
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}
