use std::f32::consts::PI;

use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas;
use iced::{event, mouse, Color, Element, Length, Point, Radians, Rectangle, Renderer, Theme};

use crate::app::{Message, QuickPreset};
use crate::theme::{ThemePalette, FONT_MONO_SEMIBOLD};

#[derive(Debug, Clone, Copy)]
pub struct FocusDial {
    pub preset: QuickPreset,
    pub show_seconds: bool,
    pub palette: ThemePalette,
}

impl FocusDial {
    pub fn view<'a>(
        preset: QuickPreset,
        show_seconds: bool,
        palette: ThemePalette,
    ) -> Element<'a, Message> {
        canvas(Self {
            preset,
            show_seconds,
            palette,
        })
        .width(Length::Fixed(96.0))
        .height(Length::Fixed(96.0))
        .into()
    }
}

impl canvas::Program<Message> for FocusDial {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (event::Status, Option<Message>) {
        if !cursor.is_over(bounds) {
            return (event::Status::Ignored, None);
        }

        match ev {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                (event::Status::Captured, Some(Message::DialStep(1)))
            }
            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let dy = match delta {
                    mouse::ScrollDelta::Lines { y, x } => {
                        if y.abs() >= x.abs() {
                            y
                        } else {
                            x
                        }
                    }
                    mouse::ScrollDelta::Pixels { y, x } => {
                        if y.abs() >= x.abs() {
                            y
                        } else {
                            x
                        }
                    }
                };
                if dy > 0.0 {
                    (event::Status::Captured, Some(Message::DialStep(1)))
                } else if dy < 0.0 {
                    (event::Status::Captured, Some(Message::DialStep(-1)))
                } else {
                    (event::Status::Ignored, None)
                }
            }
            _ => (event::Status::Ignored, None),
        }
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let hovered = cursor.is_over(bounds);

        let (progress, active_color, label, text_size) = match self.preset {
            QuickPreset::Mins5 => (
                0.20_f32,
                self.palette.focus_accent,
                if self.show_seconds {
                    "05:00".to_string()
                } else {
                    "5m".to_string()
                },
                if self.show_seconds { 16.5 } else { 20.0 },
            ),
            QuickPreset::Mins15 => (
                0.40_f32,
                self.palette.focus_accent,
                if self.show_seconds {
                    "15:00".to_string()
                } else {
                    "15m".to_string()
                },
                if self.show_seconds { 16.5 } else { 20.0 },
            ),
            QuickPreset::Mins25 => (
                0.62_f32,
                self.palette.focus_accent,
                if self.show_seconds {
                    "25:00".to_string()
                } else {
                    "25m".to_string()
                },
                if self.show_seconds { 16.5 } else { 20.0 },
            ),
            QuickPreset::Mins45 => (
                0.84_f32,
                self.palette.focus_accent,
                if self.show_seconds {
                    "45:00".to_string()
                } else {
                    "45m".to_string()
                },
                if self.show_seconds { 16.5 } else { 20.0 },
            ),
            QuickPreset::Flow => (1.0_f32, self.palette.flow_accent, "∞".to_string(), 28.0_f32),
        };

        let start_angle = 0.75 * PI;
        let sweep = 1.5 * PI;
        let end_angle = start_angle + sweep;
        let arc_radius = 34.0_f32;
        let tick_outer = 44.0_f32;
        let tick_inner = 40.5_f32;

        // Fondo sutil del dial al pasar el cursor
        if hovered {
            let bg = canvas::Path::circle(center, arc_radius - 2.0);
            frame.fill(&bg, self.palette.muted_bg);
        }

        // Muescas graduadas de reloj (20 marcas alrededor de los 270°)
        let total_ticks = 20usize;
        for i in 0..=total_ticks {
            let ratio = i as f32 / total_ticks as f32;
            let angle = start_angle + sweep * ratio;
            let (sin_a, cos_a) = angle.sin_cos();
            let p1 = Point::new(center.x + tick_inner * cos_a, center.y + tick_inner * sin_a);
            let p2 = Point::new(center.x + tick_outer * cos_a, center.y + tick_outer * sin_a);
            let tick_path = canvas::Path::line(p1, p2);
            let tick_color = if ratio <= progress + 0.01 {
                Color {
                    a: 0.75,
                    ..active_color
                }
            } else {
                self.palette.border
            };
            let stroke_w = if i % 5 == 0 { 1.8 } else { 1.1 };
            frame.stroke(
                &tick_path,
                canvas::Stroke::default()
                    .with_width(stroke_w)
                    .with_color(tick_color)
                    .with_line_cap(canvas::LineCap::Round),
            );
        }

        // Pista base del arco
        let track_arc = canvas::Path::new(|b| {
            b.arc(canvas::path::Arc {
                center,
                radius: arc_radius,
                start_angle: Radians(start_angle),
                end_angle: Radians(end_angle),
            });
        });
        frame.stroke(
            &track_arc,
            canvas::Stroke::default()
                .with_width(3.2)
                .with_color(self.palette.border)
                .with_line_cap(canvas::LineCap::Round),
        );

        // Arco luminoso proporcional a la duración seleccionada
        let active_end = start_angle + sweep * progress;
        let active_arc = canvas::Path::new(|b| {
            b.arc(canvas::path::Arc {
                center,
                radius: arc_radius,
                start_angle: Radians(start_angle),
                end_angle: Radians(active_end),
            });
        });
        frame.stroke(
            &active_arc,
            canvas::Stroke::default()
                .with_width(4.2)
                .with_color(active_color)
                .with_line_cap(canvas::LineCap::Round),
        );

        // Indicador en la punta del arco
        let (tip_sin, tip_cos) = active_end.sin_cos();
        let tip_point = Point::new(
            center.x + arc_radius * tip_cos,
            center.y + arc_radius * tip_sin,
        );
        frame.fill(&canvas::Path::circle(tip_point, 3.0), active_color);

        // Valor tabular central en JetBrains Mono
        frame.fill_text(canvas::Text {
            content: label,
            position: Point::new(center.x, center.y + 1.0),
            color: if matches!(self.preset, QuickPreset::Flow) {
                self.palette.flow_accent
            } else {
                self.palette.text_primary
            },
            size: text_size.into(),
            font: FONT_MONO_SEMIBOLD,
            horizontal_alignment: Horizontal::Center,
            vertical_alignment: Vertical::Center,
            ..canvas::Text::default()
        });

        vec![frame.into_geometry()]
    }
}
