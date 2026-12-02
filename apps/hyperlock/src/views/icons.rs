use std::f32::consts::TAU;

use iced::mouse;
use iced::widget::canvas;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Theme};

use crate::app::Message;

#[derive(Debug, Clone, Copy)]
pub enum IconKind {
    AudioWaves,
    Gear,
    MinimizeLine,
    Plus,
    StopSquare,
}

#[derive(Debug, Clone, Copy)]
struct VectorIcon {
    kind: IconKind,
    color: Color,
}

pub fn view<'a>(kind: IconKind, color: Color) -> Element<'a, Message> {
    canvas(VectorIcon { kind, color })
        .width(Length::Fixed(14.0))
        .height(Length::Fixed(14.0))
        .into()
}

impl canvas::Program<Message> for VectorIcon {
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
        let stroke = canvas::Stroke::default()
            .with_width(1.5)
            .with_color(self.color)
            .with_line_cap(canvas::LineCap::Round)
            .with_line_join(canvas::LineJoin::Round);

        let w = bounds.width;
        let h = bounds.height;
        let cx = w / 2.0;
        let cy = h / 2.0;

        match self.kind {
            IconKind::AudioWaves => {
                // Tres barras armónicas minimalistas para ruido marrón.
                let bars = [
                    (cx - 3.6, cy - 2.4, cy + 2.4),
                    (cx, cy - 4.6, cy + 4.6),
                    (cx + 3.6, cy - 3.0, cy + 3.0),
                ];
                for (x, y0, y1) in bars {
                    let line = canvas::Path::line(Point::new(x, y0), Point::new(x, y1));
                    frame.stroke(&line, stroke);
                }
            }
            IconKind::Gear => {
                // Anillo central + 6 dientes radiales limpios.
                let inner = canvas::Path::circle(Point::new(cx, cy), 2.5);
                frame.stroke(&inner, stroke);

                let outer = canvas::Path::circle(Point::new(cx, cy), 4.6);
                frame.stroke(&outer, stroke);

                for i in 0..6 {
                    let angle = (i as f32) * (TAU / 6.0);
                    let r0 = 4.6;
                    let r1 = 6.0;
                    let tooth = canvas::Path::line(
                        Point::new(cx + angle.cos() * r0, cy + angle.sin() * r0),
                        Point::new(cx + angle.cos() * r1, cy + angle.sin() * r1),
                    );
                    frame.stroke(&tooth, stroke);
                }
            }
            IconKind::MinimizeLine => {
                let line = canvas::Path::line(Point::new(2.5, cy), Point::new(w - 2.5, cy));
                frame.stroke(&line, stroke);
            }
            IconKind::Plus => {
                let horiz = canvas::Path::line(Point::new(2.5, cy), Point::new(w - 2.5, cy));
                let vert = canvas::Path::line(Point::new(cx, 2.5), Point::new(cx, h - 2.5));
                frame.stroke(&horiz, stroke);
                frame.stroke(&vert, stroke);
            }
            IconKind::StopSquare => {
                let sq = canvas::Path::rounded_rectangle(
                    Point::new(3.2, 3.2),
                    iced::Size::new(w - 6.4, h - 6.4),
                    2.0.into(),
                );
                frame.fill(&sq, self.color);
            }
        }

        vec![frame.into_geometry()]
    }
}
