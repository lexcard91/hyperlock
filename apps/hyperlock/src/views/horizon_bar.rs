use iced::mouse;
use iced::widget::canvas;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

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

            let use_rainbow = self.palette.state_palette == StatePalette::Rainbow
                && !matches!(
                    self.phase,
                    HorizonPhase::Paused | HorizonPhase::CircuitBreaker
                );

            if use_rainbow {
                let gradient = canvas::gradient::Linear::new(
                    Point::new(0.0, 0.0),
                    Point::new(bounds.width.max(1.0), 0.0),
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

        vec![frame.into_geometry()]
    }
}
