use iced::mouse;
use iced::widget::canvas;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::app::Message;
use crate::theme::ThemePalette;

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
    pub palette: ThemePalette,
}

impl HorizonBar {
    pub fn view<'a>(
        progress: f32,
        phase: HorizonPhase,
        palette: ThemePalette,
    ) -> Element<'a, Message> {
        canvas(Self {
            progress: progress.clamp(0.0, 1.0),
            phase,
            palette,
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
        let bar_height = 8.0_f32;
        let y = (bounds.height - bar_height).max(0.0) / 2.0;
        let track_size = Size::new(bounds.width.max(8.0), bar_height);
        let radius = 4.0.into();

        // Pista tonal translúcida sin borde wireframe.
        let track = canvas::Path::rounded_rectangle(Point::new(0.0, y), track_size, radius);
        frame.fill(&track, self.palette.track_bg);

        let fill_width = match self.phase {
            HorizonPhase::Idle => 0.0,
            _ => (bounds.width * self.progress).clamp(0.0, bounds.width),
        };

        if fill_width > 0.5 {
            let clamped_w = fill_width.max(6.0).min(bounds.width);
            let fill_path = canvas::Path::rounded_rectangle(
                Point::new(0.0, y),
                Size::new(clamped_w, bar_height),
                radius,
            );

            let (start_color, end_color) = match self.phase {
                HorizonPhase::Idle => (self.palette.accent, self.palette.accent),
                HorizonPhase::Focus => {
                    let blend = self.progress.powf(2.0) * 0.35;
                    (
                        self.palette.accent,
                        lerp_color(self.palette.accent, self.palette.flow_accent, blend),
                    )
                }
                HorizonPhase::FlowExtension => (
                    lerp_color(self.palette.accent, self.palette.flow_accent, 0.35),
                    self.palette.flow_accent,
                ),
                HorizonPhase::CircuitBreaker => {
                    (self.palette.flow_accent, self.palette.friction_accent)
                }
                HorizonPhase::Break => (self.palette.break_accent, self.palette.break_accent),
            };

            let gradient =
                canvas::gradient::Linear::new(Point::new(0.0, y), Point::new(clamped_w, y))
                    .add_stop(0.0, start_color)
                    .add_stop(1.0, end_color);

            frame.fill(&fill_path, gradient);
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
