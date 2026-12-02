use iced::mouse;
use iced::widget::canvas;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::app::Message;
use crate::theme::ThemePalette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorizonPhase {
    Focus,
    FlowExtension,
    Paused,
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
        .height(Length::Fixed(3.0))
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
        let bar_height = 3.0_f32;
        let track_size = Size::new(bounds.width.max(1.0), bar_height);

        let track = canvas::Path::rectangle(Point::new(0.0, 0.0), track_size);
        frame.fill(&track, self.palette.muted_bg);

        let fill_width = (bounds.width * self.progress).clamp(0.0, bounds.width);
        if fill_width > 0.5 {
            let fill_path =
                canvas::Path::rectangle(Point::new(0.0, 0.0), Size::new(fill_width, bar_height));

            let color: Color = match self.phase {
                HorizonPhase::Focus => self.palette.focus_accent,
                HorizonPhase::FlowExtension => self.palette.flow_accent,
                HorizonPhase::Paused | HorizonPhase::CircuitBreaker => self.palette.paused_accent,
                HorizonPhase::Break => self.palette.break_accent,
            };

            frame.fill(&fill_path, color);
        }

        vec![frame.into_geometry()]
    }
}
