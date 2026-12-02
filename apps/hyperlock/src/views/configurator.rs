use iced::alignment::{Horizontal, Vertical};
use iced::widget::{
    button, canvas, column, container, mouse_area, row, scrollable, slider, text, text_input, Space,
};
use iced::{
    event, mouse, window, Alignment, Background, Border, Color, Element, Length, Point, Rectangle,
    Renderer, Shadow, Size, Theme,
};

use hyperlock_config::{BubbleAnchor, ThemePreference};
use hyperlock_core::{RuleKind, RuleMode};

use crate::app::{HyperlockApp, Message, TimelineSegment};
use crate::theme::{
    badge_button_style, capsule_style, ghost_button_style, glass_shell_style,
    hairline_divider_style, header_icon_button_style, minimal_switch_button_style,
    minimal_switch_knob_style, outline_button_style, primary_button_style, segmented_pill_style,
    shadcn_card_style, shadcn_input_style, shadcn_slider_style, thin_scrollable_style,
    ThemePalette, FONT_MONO_SEMIBOLD, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::ui::icons::{self, IconKind};

pub fn view<'a>(app: &'a HyperlockApp, window_id: window::Id) -> Element<'a, Message> {
    let palette = app.palette;

    // Header fijo (52px)
    let header = container(
        row![
            mouse_area(
                row![
                    icons::lucide(IconKind::Settings, palette.text_muted, 15.0),
                    text("Configuración")
                        .size(14)
                        .font(FONT_UI_SEMIBOLD)
                        .color(palette.text_primary),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .on_press(Message::DragWindow(window_id)),
            button(icons::lucide(IconKind::X, palette.text_muted, 14.0))
                .width(Length::Fixed(28.0))
                .height(Length::Fixed(28.0))
                .padding(7)
                .style(header_icon_button_style(palette, false))
                .on_press(Message::CloseConfigurator),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(52.0))
    .padding([0, 16])
    .align_y(Alignment::Center);

    let top_divider = hairline(palette);

    let body = scrollable(
        column![
            timeline_section(app, palette),
            anchor_and_appearance_section(app, palette),
            behavior_audio_section(app, palette),
            rules_section(app, palette),
        ]
        .spacing(16)
        .padding([14, 16]),
    )
    .height(Length::Fill)
    .direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::new().width(4).scroller_width(4),
    ))
    .style(thin_scrollable_style(palette));

    let bottom_divider = hairline(palette);

    // Footer fijo (44px): Reset a la izquierda + Guardado a la derecha (sin botón "Listo")
    let footer = container(
        row![
            button(
                row![
                    icons::lucide(IconKind::RotateCcw, palette.text_muted, 13.0),
                    text("Restablecer").size(11).font(FONT_UI_MEDIUM),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([5, 8])
            .style(ghost_button_style(palette))
            .on_press(Message::ResetDefaults),
            Space::with_width(Length::Fill),
            text(app.status_banner.as_deref().unwrap_or("Guardado"),)
                .size(11)
                .font(FONT_UI)
                .color(if app.status_banner.is_some() {
                    palette.focus_accent
                } else {
                    palette.text_muted
                }),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(44.0))
    .padding([0, 16])
    .align_y(Alignment::Center);

    container(column![header, top_divider, body, bottom_divider, footer])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(glass_shell_style(palette, 14.0))
        .into()
}

// -----------------------------------------------------------------------------
// Sección 1: Línea de Tiempo Proporcional (Canvas interactivo + mini-barra)
// -----------------------------------------------------------------------------

fn timeline_section<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    let selected = app.selected_timeline_segment;
    let (seg_label, seg_mins, seg_color) = match selected {
        TimelineSegment::Focus => (
            "Enfoque",
            app.config.focus_duration_mins,
            palette.focus_accent,
        ),
        TimelineSegment::ShortBreak => (
            "Descanso corto",
            app.config.short_break_mins,
            palette.break_accent,
        ),
        TimelineSegment::LongBreak => (
            "Descanso largo",
            app.config.long_break_mins,
            Color {
                a: 0.55,
                ..palette.break_accent
            },
        ),
        TimelineSegment::MaxFlow => (
            "Flow máx.",
            app.config.max_flow_extension_mins,
            palette.flow_accent,
        ),
    };

    let timeline_canvas = canvas(TimelineBar {
        focus_mins: app.config.focus_duration_mins,
        short_break_mins: app.config.short_break_mins,
        long_break_mins: app.config.long_break_mins,
        max_flow_mins: app.config.max_flow_extension_mins,
        selected,
        palette,
    })
    .width(Length::Fill)
    .height(Length::Fixed(34.0));

    let seg_dot =
        container(Space::new(Length::Fixed(8.0), Length::Fixed(8.0))).style(move |_theme| {
            container::Style {
                background: Some(Background::Color(seg_color)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 4.0.into(),
                },
                text_color: None,
                shadow: Shadow::default(),
            }
        });

    let mini_bar = row![
        seg_dot,
        text(seg_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(palette.text_primary),
        Space::with_width(Length::Fill),
        button(
            container(text("−").size(13).font(FONT_MONO_SEMIBOLD))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
        .padding(0)
        .style(outline_button_style(palette, false))
        .on_press(Message::StepSelectedTimelineSegment(-1)),
        container(
            text(format!("{seg_mins}m"))
                .size(13)
                .font(FONT_MONO_SEMIBOLD)
                .color(palette.text_primary),
        )
        .width(Length::Fixed(44.0))
        .align_x(Alignment::Center),
        button(
            container(text("+").size(13).font(FONT_MONO_SEMIBOLD))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
        .padding(0)
        .style(outline_button_style(palette, false))
        .on_press(Message::StepSelectedTimelineSegment(1)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let card = container(column![
        container(timeline_canvas).padding([12, 12]),
        hairline(palette),
        container(mini_bar).padding([9, 12]),
    ])
    .style(shadcn_card_style(palette, 10.0));

    column![section_heading("Línea de tiempo", palette), card]
        .spacing(8)
        .into()
}

struct TimelineBar {
    focus_mins: u64,
    short_break_mins: u64,
    long_break_mins: u64,
    max_flow_mins: u64,
    selected: TimelineSegment,
    palette: ThemePalette,
}

impl TimelineBar {
    fn segments(&self, width: f32) -> [(TimelineSegment, f32, f32, Color, u64); 4] {
        let gap = 4.0_f32;
        let total_gap = gap * 3.0;
        let avail = (width - total_gap).max(40.0);
        let min_seg = (avail * 0.10).min(26.0);
        let flex_pool = (avail - min_seg * 4.0).max(0.0);

        let vals = [
            self.focus_mins as f32,
            self.short_break_mins as f32,
            self.long_break_mins as f32,
            self.max_flow_mins as f32,
        ];
        let sum = vals.iter().sum::<f32>().max(1.0);

        let w0 = min_seg + flex_pool * (vals[0] / sum);
        let w1 = min_seg + flex_pool * (vals[1] / sum);
        let w2 = min_seg + flex_pool * (vals[2] / sum);
        let w3 = (avail - w0 - w1 - w2).max(min_seg);

        let x0 = 0.0;
        let x1 = x0 + w0 + gap;
        let x2 = x1 + w1 + gap;
        let x3 = x2 + w2 + gap;

        [
            (
                TimelineSegment::Focus,
                x0,
                w0,
                self.palette.focus_accent,
                self.focus_mins,
            ),
            (
                TimelineSegment::ShortBreak,
                x1,
                w1,
                self.palette.break_accent,
                self.short_break_mins,
            ),
            (
                TimelineSegment::LongBreak,
                x2,
                w2,
                Color {
                    a: 0.55,
                    ..self.palette.break_accent
                },
                self.long_break_mins,
            ),
            (
                TimelineSegment::MaxFlow,
                x3,
                w3,
                self.palette.flow_accent,
                self.max_flow_mins,
            ),
        ]
    }
}

impl canvas::Program<Message> for TimelineBar {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (event::Status, Option<Message>) {
        let Some(pos) = cursor.position_in(bounds) else {
            return (event::Status::Ignored, None);
        };

        match ev {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                for (seg, x, w, _, _) in self.segments(bounds.width) {
                    if pos.x >= x && pos.x <= x + w {
                        return (
                            event::Status::Captured,
                            Some(Message::SelectTimelineSegment(seg)),
                        );
                    }
                }
                (event::Status::Ignored, None)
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
                    (
                        event::Status::Captured,
                        Some(Message::StepSelectedTimelineSegment(1)),
                    )
                } else if dy < 0.0 {
                    (
                        event::Status::Captured,
                        Some(Message::StepSelectedTimelineSegment(-1)),
                    )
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
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let bar_h = 24.0_f32;
        let y = (bounds.height - bar_h) / 2.0;

        for (seg, x, w, color, mins) in self.segments(bounds.width) {
            let rect =
                canvas::Path::rounded_rectangle(Point::new(x, y), Size::new(w, bar_h), 6.0.into());
            frame.fill(&rect, color);

            if seg == self.selected {
                let outline = canvas::Path::rounded_rectangle(
                    Point::new(x + 0.5, y + 0.5),
                    Size::new((w - 1.0).max(4.0), bar_h - 1.0),
                    5.5.into(),
                );
                frame.stroke(
                    &outline,
                    canvas::Stroke::default()
                        .with_width(1.6)
                        .with_color(self.palette.text_primary),
                );
            }

            if w >= 28.0 {
                frame.fill_text(canvas::Text {
                    content: format!("{mins}"),
                    position: Point::new(x + w / 2.0, y + bar_h / 2.0 + 0.5),
                    color: Color::WHITE,
                    size: 11.0.into(),
                    font: FONT_MONO_SEMIBOLD,
                    horizontal_alignment: Horizontal::Center,
                    vertical_alignment: Vertical::Center,
                    ..canvas::Text::default()
                });
            }
        }

        vec![frame.into_geometry()]
    }
}

// -----------------------------------------------------------------------------
// Sección 2: Anclaje (Silueta de Monitor) y Apariencia (Swatches)
// -----------------------------------------------------------------------------

fn anchor_and_appearance_section<'a>(
    app: &'a HyperlockApp,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let monitor_card = container(
        column![
            row![
                text("Anclaje")
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                Space::with_width(Length::Fill),
                button(text("Auto").size(10).font(FONT_UI_SEMIBOLD))
                    .padding([3, 8])
                    .style(segmented_pill_style(
                        palette,
                        app.config.bubble_anchor == BubbleAnchor::Auto,
                    ))
                    .on_press(Message::ConfigBubbleAnchorChanged(BubbleAnchor::Auto)),
            ]
            .align_y(Alignment::Center),
            canvas(MonitorAnchorCanvas {
                anchor: app.config.bubble_anchor,
                palette,
            })
            .width(Length::Fill)
            .height(Length::Fixed(80.0)),
        ]
        .spacing(8),
    )
    .width(Length::FillPortion(1))
    .padding([10, 12])
    .style(shadcn_card_style(palette, 10.0));

    let swatches_row = row![
        theme_swatch(
            "Sistema",
            ThemePreference::System,
            app.config.theme,
            palette
        ),
        theme_swatch("Claro", ThemePreference::Light, app.config.theme, palette),
        theme_swatch("Oscuro", ThemePreference::Dark, app.config.theme, palette),
    ]
    .spacing(6);

    let appearance_card = container(
        column![
            text("Apariencia")
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary),
            Space::with_height(Length::Fixed(4.0)),
            swatches_row,
        ]
        .spacing(6),
    )
    .width(Length::FillPortion(1))
    .height(Length::Fill)
    .padding([10, 12])
    .style(shadcn_card_style(palette, 10.0));

    column![
        section_heading("Anclaje y apariencia", palette),
        row![monitor_card, appearance_card]
            .spacing(12)
            .height(Length::Fixed(130.0)),
    ]
    .spacing(8)
    .into()
}

struct MonitorAnchorCanvas {
    anchor: BubbleAnchor,
    palette: ThemePalette,
}

impl MonitorAnchorCanvas {
    fn corner_nodes(screen: Rectangle) -> [(BubbleAnchor, Point); 4] {
        let inset_x = 14.0_f32;
        let inset_y = 12.0_f32;
        [
            (
                BubbleAnchor::TopLeft,
                Point::new(screen.x + inset_x, screen.y + inset_y),
            ),
            (
                BubbleAnchor::TopRight,
                Point::new(screen.x + screen.width - inset_x, screen.y + inset_y),
            ),
            (
                BubbleAnchor::BottomLeft,
                Point::new(screen.x + inset_x, screen.y + screen.height - inset_y),
            ),
            (
                BubbleAnchor::BottomRight,
                Point::new(
                    screen.x + screen.width - inset_x,
                    screen.y + screen.height - inset_y,
                ),
            ),
        ]
    }

    fn screen_rect(bounds: Rectangle) -> Rectangle {
        let w = (bounds.width - 20.0).min(132.0).max(80.0);
        let h = (bounds.height - 16.0).max(48.0);
        Rectangle {
            x: (bounds.width - w) / 2.0,
            y: 4.0,
            width: w,
            height: h,
        }
    }
}

impl canvas::Program<Message> for MonitorAnchorCanvas {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (event::Status, Option<Message>) {
        if let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = ev {
            if let Some(pos) = cursor.position_in(bounds) {
                let screen = Self::screen_rect(bounds);
                for (anchor, center) in Self::corner_nodes(screen) {
                    let dist = ((pos.x - center.x).powi(2) + (pos.y - center.y).powi(2)).sqrt();
                    if dist <= 14.0 {
                        return (
                            event::Status::Captured,
                            Some(Message::ConfigBubbleAnchorChanged(anchor)),
                        );
                    }
                }
            }
        }
        (event::Status::Ignored, None)
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if let Some(pos) = cursor.position_in(bounds) {
            let screen = Self::screen_rect(bounds);
            for (_, center) in Self::corner_nodes(screen) {
                let dist = ((pos.x - center.x).powi(2) + (pos.y - center.y).powi(2)).sqrt();
                if dist <= 14.0 {
                    return mouse::Interaction::Pointer;
                }
            }
        }
        mouse::Interaction::default()
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let screen = Self::screen_rect(bounds);

        // Pantalla del monitor
        let bezel = canvas::Path::rounded_rectangle(
            Point::new(screen.x, screen.y),
            Size::new(screen.width, screen.height),
            6.0.into(),
        );
        frame.fill(&bezel, self.palette.muted_bg);
        frame.stroke(
            &bezel,
            canvas::Stroke::default()
                .with_width(1.2)
                .with_color(self.palette.border),
        );

        // Pequeña base del monitor
        let stand_w = 28.0_f32;
        let stand = canvas::Path::rounded_rectangle(
            Point::new(
                screen.x + (screen.width - stand_w) / 2.0,
                screen.y + screen.height + 3.0,
            ),
            Size::new(stand_w, 3.0),
            1.5.into(),
        );
        frame.fill(&stand, self.palette.border);

        let effective_auto = if cfg!(target_os = "macos") {
            BubbleAnchor::TopRight
        } else {
            BubbleAnchor::BottomRight
        };

        for (node_anchor, center) in Self::corner_nodes(screen) {
            let selected = self.anchor == node_anchor
                || (self.anchor == BubbleAnchor::Auto && node_anchor == effective_auto);
            if selected {
                frame.fill(
                    &canvas::Path::circle(center, 6.0),
                    self.palette.focus_accent,
                );
                frame.stroke(
                    &canvas::Path::circle(center, 8.5),
                    canvas::Stroke::default()
                        .with_width(1.2)
                        .with_color(self.palette.focus_accent),
                );
            } else {
                frame.fill(&canvas::Path::circle(center, 4.5), self.palette.card_bg);
                frame.stroke(
                    &canvas::Path::circle(center, 4.5),
                    canvas::Stroke::default()
                        .with_width(1.0)
                        .with_color(self.palette.text_muted),
                );
            }
        }

        vec![frame.into_geometry()]
    }
}

fn theme_swatch<'a>(
    label: &'static str,
    pref: ThemePreference,
    active: ThemePreference,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let selected = pref == active;

    let preview: Element<'a, Message> = match pref {
        ThemePreference::Light => container(
            container(Space::new(Length::Fill, Length::Fixed(10.0))).style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(24, 24, 27))),
                border: Border {
                    radius: 3.0.into(),
                    color: Color::TRANSPARENT,
                    width: 0.0,
                },
                ..Default::default()
            }),
        )
        .width(Length::Fill)
        .height(Length::Fixed(42.0))
        .padding(6)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(250, 250, 250))),
            border: Border {
                color: Color::from_rgb8(228, 228, 231),
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        })
        .into(),
        ThemePreference::Dark => container(
            container(Space::new(Length::Fill, Length::Fixed(10.0))).style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(250, 250, 250))),
                border: Border {
                    radius: 3.0.into(),
                    color: Color::TRANSPARENT,
                    width: 0.0,
                },
                ..Default::default()
            }),
        )
        .width(Length::Fill)
        .height(Length::Fixed(42.0))
        .padding(6)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(9, 9, 11))),
            border: Border {
                color: Color::from_rgb8(39, 39, 42),
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        })
        .into(),
        ThemePreference::System => row![
            container(Space::with_width(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fixed(42.0))
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(250, 250, 250))),
                    border: Border {
                        color: Color::from_rgb8(228, 228, 231),
                        width: 1.0,
                        radius: iced::border::Radius {
                            top_left: 6.0,
                            bottom_left: 6.0,
                            top_right: 0.0,
                            bottom_right: 0.0,
                        },
                    },
                    ..Default::default()
                }),
            container(Space::with_width(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fixed(42.0))
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(9, 9, 11))),
                    border: Border {
                        color: Color::from_rgb8(39, 39, 42),
                        width: 1.0,
                        radius: iced::border::Radius {
                            top_left: 0.0,
                            bottom_left: 0.0,
                            top_right: 6.0,
                            bottom_right: 6.0,
                        },
                    },
                    ..Default::default()
                }),
        ]
        .width(Length::Fill)
        .into(),
    };

    button(
        column![
            container(preview)
                .padding(2)
                .style(move |_| container::Style {
                    border: Border {
                        color: if selected {
                            palette.focus_accent
                        } else {
                            Color::TRANSPARENT
                        },
                        width: if selected { 1.5 } else { 0.0 },
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                }),
            container(
                text(label)
                    .size(10)
                    .font(if selected {
                        FONT_UI_SEMIBOLD
                    } else {
                        FONT_UI_MEDIUM
                    })
                    .color(if selected {
                        palette.text_primary
                    } else {
                        palette.text_muted
                    }),
            )
            .width(Length::Fill)
            .align_x(Alignment::Center),
        ]
        .spacing(4),
    )
    .width(Length::Fill)
    .padding(0)
    .style(ghost_button_style(palette))
    .on_press(Message::ConfigThemeChanged(pref))
    .into()
}

// -----------------------------------------------------------------------------
// Sección 3: Comportamiento y Audio (1 sola shadcn Card con divisores 1px)
// -----------------------------------------------------------------------------

fn behavior_audio_section<'a>(
    app: &'a HyperlockApp,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let capture_btn_label = if app.capturing_hotkey {
        "Presiona teclas..."
    } else {
        "Capturar atajo"
    };

    let capture_btn: Element<'a, Message> = if app.capturing_hotkey {
        button(text(capture_btn_label).size(11).font(FONT_UI_SEMIBOLD))
            .padding([5, 10])
            .style(primary_button_style(
                palette,
                6.0,
                Some(palette.focus_accent),
            ))
            .on_press(Message::ToggleHotkeyCapture)
            .into()
    } else {
        button(text(capture_btn_label).size(11).font(FONT_UI_SEMIBOLD))
            .padding([5, 10])
            .style(outline_button_style(palette, false))
            .on_press(Message::ToggleHotkeyCapture)
            .into()
    };

    let mut hotkey_block = column![row![
        column![
            text("Atajo Brain Dump")
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary),
            text(app.config.brain_dump_hotkey.as_str())
                .size(11)
                .font(FONT_MONO_SEMIBOLD)
                .color(palette.text_muted),
        ]
        .spacing(2)
        .width(Length::Fill),
        capture_btn,
        button(
            text(if app.manual_hotkey_edit {
                "Ocultar"
            } else {
                "Editar"
            })
            .size(11)
            .font(FONT_UI_MEDIUM),
        )
        .padding([5, 8])
        .style(ghost_button_style(palette))
        .on_press(Message::ToggleManualHotkeyEdit),
    ]
    .spacing(6)
    .align_y(Alignment::Center),]
    .spacing(8);

    if app.manual_hotkey_edit {
        hotkey_block = hotkey_block.push(
            row![
                text_input("Control+Shift+Space", &app.config.brain_dump_hotkey)
                    .on_input(Message::ConfigHotkeyChanged)
                    .on_submit(Message::SaveHotkeyConfig)
                    .font(FONT_MONO_SEMIBOLD)
                    .padding([6, 10])
                    .size(11)
                    .style(shadcn_input_style(palette)),
                button(text("Aplicar").size(11).font(FONT_UI_SEMIBOLD))
                    .padding([6, 12])
                    .style(primary_button_style(palette, 6.0, None))
                    .on_press(Message::SaveHotkeyConfig),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    let volume_icon = if app.config.brown_noise_volume > 0.01 {
        IconKind::Volume2
    } else {
        IconKind::VolumeX
    };

    let card = container(column![
        switch_row(
            "Flow automático",
            app.config.auto_flow_extension,
            Message::ConfigToggleAutoFlow,
            palette,
        ),
        hairline(palette),
        switch_row(
            "Mostrar segundos",
            app.config.show_seconds,
            Message::ToggleShowSeconds,
            palette,
        ),
        hairline(palette),
        container(
            column![
                row![
                    icons::lucide(volume_icon, palette.text_muted, 14.0),
                    text("Volumen de ruido marrón")
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_primary),
                    Space::with_width(Length::Fill),
                    text(format!("{:.0}%", app.config.brown_noise_volume * 100.0))
                        .size(12)
                        .font(FONT_MONO_SEMIBOLD)
                        .color(palette.text_muted),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
                slider(
                    0.0..=1.0,
                    app.config.brown_noise_volume,
                    Message::ConfigBrownNoiseVolumeChanged,
                )
                .step(0.05_f32)
                .style(shadcn_slider_style(palette)),
            ]
            .spacing(8),
        )
        .padding([10, 12]),
        hairline(palette),
        container(hotkey_block).padding([10, 12]),
    ])
    .style(shadcn_card_style(palette, 10.0));

    column![section_heading("Comportamiento y audio", palette), card]
        .spacing(8)
        .into()
}

// -----------------------------------------------------------------------------
// Sección 4: Reglas de Bloqueo (1 sola shadcn Card con Badges removibles)
// -----------------------------------------------------------------------------

fn rules_section<'a>(app: &'a HyperlockApp, palette: ThemePalette) -> Element<'a, Message> {
    let mode_toggle = container(
        row![
            button(
                container(text("Bloqueados (L1/L2)").size(11).font(FONT_UI_MEDIUM))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([5, 8])
            .style(segmented_pill_style(
                palette,
                app.new_rule_mode == RuleMode::Blacklist,
            ))
            .on_press(Message::NewRuleModeChanged(RuleMode::Blacklist)),
            button(
                container(text("Permitidos (L3)").size(11).font(FONT_UI_MEDIUM))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([5, 8])
            .style(segmented_pill_style(
                palette,
                app.new_rule_mode == RuleMode::Allowlist,
            ))
            .on_press(Message::NewRuleModeChanged(RuleMode::Allowlist)),
        ]
        .spacing(2),
    )
    .width(Length::Fill)
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let kind_toggle = container(
        row![
            button(text("Web").size(11).font(FONT_UI_MEDIUM))
                .padding([5, 9])
                .style(segmented_pill_style(
                    palette,
                    app.new_rule_kind == RuleKind::Domain,
                ))
                .on_press(Message::NewRuleKindChanged(RuleKind::Domain)),
            button(text("App").size(11).font(FONT_UI_MEDIUM))
                .padding([5, 9])
                .style(segmented_pill_style(
                    palette,
                    app.new_rule_kind == RuleKind::App,
                ))
                .on_press(Message::NewRuleKindChanged(RuleKind::App)),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(capsule_style(palette, 8.0));

    let add_bar = row![
        kind_toggle,
        text_input(
            if app.new_rule_kind == RuleKind::Domain {
                "youtube.com, x.com..."
            } else {
                "discord, steam..."
            },
            &app.new_rule_pattern,
        )
        .on_input(Message::NewRulePatternChanged)
        .on_submit(Message::AddRule)
        .font(FONT_UI)
        .padding([6, 10])
        .size(12)
        .style(shadcn_input_style(palette)),
        button(
            container(icons::lucide(IconKind::Plus, palette.accent_fg, 14.0))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(30.0))
        .height(Length::Fixed(30.0))
        .padding(0)
        .style(primary_button_style(palette, 8.0, None))
        .on_press(Message::AddRule),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let filtered: Vec<_> = app
        .rules
        .iter()
        .filter(|r| r.mode == app.new_rule_mode)
        .collect();

    let badge_accent = match app.new_rule_mode {
        RuleMode::Blacklist => palette.friction_accent,
        RuleMode::Allowlist => palette.break_accent,
    };

    let badges_area: Element<'a, Message> = if filtered.is_empty() {
        container(
            text("Sin entradas en esta lista.")
                .size(11)
                .font(FONT_UI)
                .color(palette.text_muted),
        )
        .padding([6, 2])
        .into()
    } else {
        let mut badges = row![].spacing(6).align_y(Alignment::Center);
        for rule in filtered {
            let kind_prefix = match rule.kind {
                RuleKind::Domain => "web",
                RuleKind::App => "app",
            };
            let pat = rule.pattern.clone();
            badges = badges.push(
                button(
                    row![
                        text(kind_prefix)
                            .size(10)
                            .font(FONT_UI_SEMIBOLD)
                            .color(palette.text_muted),
                        text(rule.pattern.as_str())
                            .size(11)
                            .font(FONT_UI_MEDIUM)
                            .color(palette.text_primary),
                        icons::lucide(IconKind::X, palette.text_muted, 11.0),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding([4, 9])
                .style(badge_button_style(palette, badge_accent))
                .on_press(Message::DeleteRule(pat)),
            );
        }
        badges.wrap().into()
    };

    let card = container(column![
        container(column![mode_toggle, add_bar].spacing(10)).padding([10, 12]),
        hairline(palette),
        container(badges_area).padding([10, 12]),
    ])
    .style(shadcn_card_style(palette, 10.0));

    column![section_heading("Reglas de bloqueo", palette), card]
        .spacing(8)
        .into()
}

fn section_heading<'a>(title: &'static str, palette: ThemePalette) -> Element<'a, Message> {
    text(title)
        .size(11)
        .font(FONT_UI_SEMIBOLD)
        .color(palette.text_muted)
        .into()
}

fn hairline<'a>(palette: ThemePalette) -> Element<'a, Message> {
    container(Space::new(Length::Fill, Length::Fixed(1.0)))
        .style(hairline_divider_style(palette))
        .into()
}

fn switch_row<'a>(
    title: &'static str,
    enabled: bool,
    on_press: Message,
    palette: ThemePalette,
) -> Element<'a, Message> {
    container(
        row![
            text(title)
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_primary)
                .width(Length::Fill),
            minimal_switch(enabled, on_press, palette),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([10, 12])
    .into()
}

fn minimal_switch<'a>(
    enabled: bool,
    on_press: Message,
    palette: ThemePalette,
) -> Element<'a, Message> {
    let knob = container(Space::new(Length::Fixed(16.0), Length::Fixed(16.0)))
        .style(minimal_switch_knob_style());

    let track_inner = if enabled {
        row![Space::with_width(Length::Fill), knob].align_y(Alignment::Center)
    } else {
        row![knob, Space::with_width(Length::Fill)].align_y(Alignment::Center)
    };

    button(track_inner)
        .width(Length::Fixed(36.0))
        .height(Length::Fixed(20.0))
        .padding(2)
        .style(minimal_switch_button_style(palette, enabled))
        .on_press(on_press)
        .into()
}
