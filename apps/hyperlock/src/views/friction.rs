use iced::widget::{button, column, container, row, text, text_input, Space};
use iced::{Alignment, Element, Length};

use hyperlock_core::blocker::{
    can_unlock_level1, can_unlock_level2, can_unlock_level3, L1_WAIT_SECS, L3_WAIT_SECS,
};
use hyperlock_core::LockLevel;

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    capsule_style, hairline_divider_style, outline_button_style, primary_button_style,
    shadcn_card_style, shadcn_input_style, solid_shell_style, FONT_MONO, FONT_MONO_SEMIBOLD,
    FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::ui::icons::{self, IconKind};

pub fn view<'a>(app: &'a HyperlockApp) -> Element<'a, Message> {
    let palette = app.palette;
    let lang = app.lang();
    let s = crate::i18n::strings(lang);
    let target = app.friction.target.as_str();
    let intent_reminder = if app.task_intent.trim().is_empty() {
        s.fric_default_intent
    } else {
        app.task_intent.trim()
    };
    let level = app.timer.lock_level();
    let level_icon = match level {
        LockLevel::Level1 => IconKind::ShieldAlert,
        LockLevel::Level2 => IconKind::Lock,
        LockLevel::Level3 => IconKind::ShieldCheck,
    };

    // Encabezado con intención de la sesión actual + tiempo restante destacados
    let session_banner = container(
        row![
            icons::icon(level_icon, true, palette.friction_accent, 15.0),
            text(intent_reminder)
                .size(13)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_primary)
                .width(Length::Fill),
            text(app.timer.format_clock(app.config.show_seconds))
                .size(14)
                .font(FONT_MONO_SEMIBOLD)
                .color(palette.focus_accent),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([10, 12])
    .style(capsule_style(palette, 8.0));

    let header = column![
        session_banner,
        row![
            text(crate::i18n::fmt_fr_intercept(lang, target))
                .size(19)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.text_primary),
            Space::with_width(Length::Fill),
            container(
                text(crate::i18n::lock_level_label(lang, level))
                    .size(11)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_muted),
            )
            .padding([3, 8])
            .style(capsule_style(palette, 6.0)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    let (mechanism_body, can_unlock): (Element<'a, Message>, bool) = match level {
        LockLevel::Level1 => {
            let remaining = L1_WAIT_SECS.saturating_sub(app.friction.elapsed_secs);
            let unlocked = can_unlock_level1(app.friction.elapsed_secs, &app.friction.reason_input);
            let wait_row = if remaining > 0 {
                row![
                    text(s.fric_l1_wait)
                        .size(13)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.text_muted),
                    container(
                        text(format!("{remaining}s"))
                            .size(13)
                            .font(FONT_MONO_SEMIBOLD)
                            .color(palette.paused_accent),
                    )
                    .padding([2, 7])
                    .style(capsule_style(palette, 6.0)),
                ]
                .spacing(4)
                .align_y(Alignment::Center)
            } else {
                row![text(s.fric_l1_ready)
                    .size(13)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary)]
            };

            let body = column![
                wait_row,
                text_input(s.fric_l1_placeholder, &app.friction.reason_input)
                    .on_input(Message::FrictionReasonChanged)
                    .on_submit(Message::FrictionConfirmBypass)
                    .font(FONT_UI)
                    .padding([10, 12])
                    .size(13)
                    .style(shadcn_input_style(palette)),
            ]
            .spacing(10)
            .into();
            (body, unlocked)
        }
        LockLevel::Level2 => {
            let unlocked =
                can_unlock_level2(&app.friction.challenge, &app.friction.challenge_input);
            let paste_warning = if app.friction.paste_blocked_notice {
                s.fric_l2_paste_blocked
            } else {
                s.fric_l2_prompt
            };

            let trimmed_attempt = app.friction.challenge_input.trim();
            let mismatch_pos = trimmed_attempt
                .chars()
                .zip(app.friction.challenge.chars())
                .position(|(a, e)| a != e)
                .or_else(|| {
                    if trimmed_attempt.chars().count() > app.friction.challenge.chars().count() {
                        Some(app.friction.challenge.chars().count())
                    } else {
                        None
                    }
                });

            let status_feedback = if unlocked {
                text(s.fric_l2_ok)
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.break_accent)
            } else if let Some(pos) = mismatch_pos {
                let expected_ch = app.friction.challenge.chars().nth(pos).unwrap_or('?');
                let typed_ch = trimmed_attempt.chars().nth(pos).unwrap_or('?');
                text(crate::i18n::fmt_fr_l2_mismatch(
                    lang,
                    app.friction.challenge_input.chars().count(),
                    pos,
                    expected_ch,
                    typed_ch,
                ))
                .size(12)
                .font(FONT_MONO_SEMIBOLD)
                .color(palette.friction_accent)
            } else {
                text(format!(
                    "{}/40",
                    app.friction.challenge_input.chars().count()
                ))
                .size(12)
                .font(FONT_MONO_SEMIBOLD)
                .color(palette.text_muted)
            };

            let mut challenge_input =
                text_input(s.fric_l2_placeholder, &app.friction.challenge_input)
                    .on_input(Message::FrictionChallengeChanged)
                    .on_paste(|_| Message::FrictionChallengePasteBlocked)
                    .font(FONT_MONO)
                    .padding([10, 12])
                    .size(13)
                    .style(shadcn_input_style(palette));
            if unlocked {
                challenge_input = challenge_input.on_submit(Message::FrictionConfirmBypass);
            }

            let body = column![
                text(paste_warning).size(12).font(FONT_UI).color(
                    if app.friction.paste_blocked_notice {
                        palette.friction_accent
                    } else {
                        palette.text_muted
                    }
                ),
                container(
                    text(app.friction.challenge.as_str())
                        .size(14)
                        .font(FONT_MONO_SEMIBOLD)
                        .color(palette.text_primary),
                )
                .width(Length::Fill)
                .padding([10, 12])
                .style(capsule_style(palette, 8.0)),
                challenge_input,
                status_feedback,
            ]
            .spacing(8)
            .into();
            (body, unlocked)
        }
        LockLevel::Level3 => {
            let remaining = L3_WAIT_SECS.saturating_sub(app.friction.elapsed_secs);
            let unlocked = can_unlock_level3(app.friction.elapsed_secs);
            let body = column![
                text(s.fric_l3_vault)
                    .size(13)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                if remaining > 0 {
                    row![
                        text(s.fric_l3_wait)
                            .size(14)
                            .font(FONT_UI)
                            .color(palette.text_muted),
                        container(
                            text(format!("{remaining}s"))
                                .size(15)
                                .font(FONT_MONO_SEMIBOLD)
                                .color(palette.friction_accent),
                        )
                        .padding([3, 8])
                        .style(capsule_style(palette, 6.0)),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center)
                } else {
                    row![text(s.fric_l3_ready)
                        .size(13)
                        .font(FONT_UI_MEDIUM)
                        .color(palette.focus_accent)]
                },
            ]
            .spacing(12)
            .into();
            (body, unlocked)
        }
    };

    let base_unlock_btn = button(
        container(text(s.fric_continue).size(13).font(FONT_UI_SEMIBOLD))
            .width(Length::Fill)
            .center_x(Length::Fill),
    )
    .width(Length::FillPortion(1))
    .padding([11, 14]);
    let unlock_btn = if can_unlock {
        base_unlock_btn
            .style(primary_button_style(
                palette,
                8.0,
                Some(palette.focus_accent),
            ))
            .on_press(Message::FrictionConfirmBypass)
    } else {
        base_unlock_btn.style(outline_button_style(palette, false))
    };

    let actions = row![
        button(
            container(text(s.fric_back_to_focus).size(13).font(FONT_UI_SEMIBOLD))
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .width(Length::FillPortion(2))
        .padding([11, 14])
        .style(primary_button_style(palette, 8.0, None))
        .on_press(Message::FrictionReturnToFocus),
        unlock_btn,
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let divider = container(Space::new(Length::Fill, Length::Fixed(1.0)))
        .style(hairline_divider_style(palette));

    container(
        column![
            header,
            divider,
            container(mechanism_body)
                .width(Length::Fill)
                .padding(14)
                .style(shadcn_card_style(palette, 10.0)),
            Space::with_height(Length::Fill),
            actions,
        ]
        .spacing(14),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(22)
    .style(solid_shell_style(palette, 0.0))
    .into()
}
