use iced::widget::{button, container, row, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    glass_shell_style, primary_button_style, shadcn_input_style, FONT_UI, FONT_UI_MEDIUM,
    FONT_UI_SEMIBOLD,
};
use crate::ui::icons::{self, IconKind};

pub fn input_id() -> text_input::Id {
    text_input::Id::new("hyperlock-braindump-input")
}

pub fn view<'a>(app: &'a HyperlockApp) -> Element<'a, Message> {
    let palette = app.palette;
    let s = crate::i18n::strings(app.lang());

    let input = text_input(s.bd_placeholder, &app.braindump_input)
        .id(input_id())
        .on_input(Message::BrainDumpInputChanged)
        .on_submit(Message::SubmitBrainDump)
        .font(FONT_UI)
        .padding([8, 12])
        .size(13)
        .style(shadcn_input_style(palette));

    let save_btn = button(
        row![
            icons::lucide(IconKind::Plus, palette.accent_fg, 13.0),
            text(s.bd_save).size(12).font(FONT_UI_SEMIBOLD),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([8, 12])
    .style(primary_button_style(palette, 8.0, None))
    .on_press(Message::SubmitBrainDump);

    let esc_hint = text("ESC")
        .size(10)
        .font(FONT_UI_MEDIUM)
        .color(palette.text_muted);

    container(
        row![input, save_btn, esc_hint]
            .spacing(8)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([10, 14])
    .style(glass_shell_style(palette, 16.0))
    .into()
}
