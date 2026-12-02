use std::f32::consts::TAU;

use iced::mouse;
use iced::widget::canvas;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Theme};

use crate::app::Message;

#[derive(Debug, Clone, Copy)]
pub enum IconKind {
    AudioWaves,
    Pin { filled: bool },
    Gear,
    MinimizeLine,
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
                let bars = [
                    (cx - 3.6, cy - 2.3, cy + 2.3),
                    (cx, cy - 4.5, cy + 4.5),
                    (cx + 3.6, cy - 2.9, cy + 2.9),
                ];
                for (x, y0, y1) in bars {
                    let line = canvas::Path::line(Point::new(x, y0), Point::new(x, y1));
                    frame.stroke(&line, stroke);
                }
            }
            IconKind::Pin { filled } => {
                // Chincheta minimalista inclinada a 45° hacia abajo-izquierda.
                let head = canvas::Path::new(|b| {
                    b.move_to(Point::new(8.2, 2.4));
                    b.line_to(Point::new(11.6, 5.8));
                    b.line_to(Point::new(9.2, 7.6));
                    b.line_to(Point::new(6.4, 4.8));
                    b.close();
                });
                if filled {
                    frame.fill(&head, self.color);
                }
                frame.stroke(&head, stroke);

                let collar = canvas::Path::line(Point::new(5.2, 5.8), Point::new(8.2, 8.8));
                frame.stroke(&collar, stroke);

                let needle = canvas::Path::line(Point::new(6.6, 7.4), Point::new(2.7, 11.3));
                frame.stroke(&needle, stroke);
            }
            IconKind::Gear => {
                let inner = canvas::Path::circle(Point::new(cx, cy), 2.4);
                frame.stroke(&inner, stroke);

                let outer = canvas::Path::circle(Point::new(cx, cy), 4.5);
                frame.stroke(&outer, stroke);

                for i in 0..6 {
                    let angle = (i as f32) * (TAU / 6.0);
                    let r0 = 4.5;
                    let r1 = 5.9;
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
