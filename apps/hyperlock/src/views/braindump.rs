use iced::widget::{button, container, row, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    accent_button_style, glass_input_style, glass_window_style, ACCENT_FOCUS, JETBRAINS_MONO,
    TEXT_MUTED,
};

pub fn input_id() -> text_input::Id {
    text_input::Id::new("hyperlock-braindump-input")
}

pub fn view<'a>(app: &'a HyperlockApp) -> Element<'a, Message> {
    let input = text_input(
        "Captura rápida → ~/Hyperlock/brain-dump.md (Enter guarda, Esc cierra)",
        &app.braindump_input,
    )
    .id(input_id())
    .on_input(Message::BrainDumpInputChanged)
    .on_submit(Message::SubmitBrainDump)
    .font(JETBRAINS_MONO)
    .padding([10, 12])
    .size(13)
    .style(glass_input_style);

    let save_btn = button(text("Guardar").size(12).font(JETBRAINS_MONO))
        .padding([9, 12])
        .style(accent_button_style(ACCENT_FOCUS))
        .on_press(Message::SubmitBrainDump);

    let esc_hint = text("ESC").size(10).font(JETBRAINS_MONO).color(TEXT_MUTED);

    container(
        row![input, save_btn, esc_hint]
            .spacing(8)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([10, 12])
    .style(glass_window_style(14.0))
    .into()
}
