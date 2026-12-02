use iced::widget::{button, column, container, row, text, text_input, Space};
use iced::{Alignment, Element, Length};

use hyperlock_core::blocker::{
    can_unlock_level1, can_unlock_level2, can_unlock_level3, L1_WAIT_SECS, L3_WAIT_SECS,
};
use hyperlock_core::LockLevel;

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    accent_cta_style, capsule_style, glass_shell_style, tonal_button_style, tonal_input_style,
    tonal_panel_style, FONT_MONO, FONT_MONO_SEMIBOLD, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};

pub fn view<'a>(app: &'a HyperlockApp) -> Element<'a, Message> {
    let palette = app.palette;
    let target = app.friction.target.as_str();
    let intent_reminder = if app.task_intent.trim().is_empty() {
        "Mantener el enfoque en tu sesión actual"
    } else {
        app.task_intent.trim()
    };

    let header = column![
        row![
            text("CORTINA DE FRICCIÓN")
                .size(11)
                .font(FONT_UI_SEMIBOLD)
                .color(palette.friction_accent),
            Space::with_width(Length::Fill),
            text(app.timer.lock_level().label())
                .size(11)
                .font(FONT_UI_MEDIUM)
                .color(palette.text_muted),
        ],
        text(format!("Intercepción: {target}"))
            .size(20)
            .font(FONT_UI_SEMIBOLD)
            .color(palette.text_primary),
        text(format!("Intención activa: «{intent_reminder}»"))
            .size(13)
            .font(FONT_UI)
            .color(palette.text_muted),
    ]
    .spacing(6);

    let (mechanism_body, can_unlock): (Element<'a, Message>, bool) = match app.timer.lock_level() {
        LockLevel::Level1 => {
            let remaining = L1_WAIT_SECS.saturating_sub(app.friction.elapsed_secs);
            let unlocked = can_unlock_level1(app.friction.elapsed_secs, &app.friction.reason_input);
            let wait_label = if remaining > 0 {
                format!("Pausa consciente: espera {remaining}s antes de decidir...")
            } else {
                "Tiempo cumplido. Escribe tu motivo concreto para continuar:".to_string()
            };

            let body = column![
                text(wait_label)
                    .size(13)
                    .font(FONT_UI_MEDIUM)
                    .color(if remaining > 0 {
                        palette.accent
                    } else {
                        palette.text_primary
                    }),
                text_input(
                    "¿Para qué necesitas abrir esto?",
                    &app.friction.reason_input,
                )
                .on_input(Message::FrictionReasonChanged)
                .font(FONT_UI)
                .padding([10, 12])
                .size(14)
                .style(tonal_input_style(palette)),
            ]
            .spacing(10)
            .into();
            (body, unlocked)
        }
        LockLevel::Level2 => {
            let unlocked =
                can_unlock_level2(&app.friction.challenge, &app.friction.challenge_input);
            let paste_warning = if app.friction.paste_blocked_notice {
                "Pegado bloqueado: debes escribir los 40 caracteres manualmente."
            } else {
                "Escribe exactamente la cadena de 40 caracteres (pegar está bloqueado):"
            };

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
                        .color(palette.accent),
                )
                .width(Length::Fill)
                .padding([10, 12])
                .style(capsule_style(palette, 8.0)),
                text_input("Escribe el reto aquí...", &app.friction.challenge_input)
                    .on_input(Message::FrictionChallengeChanged)
                    .on_paste(|_| Message::FrictionChallengePasteBlocked)
                    .font(FONT_MONO)
                    .padding([10, 12])
                    .size(13)
                    .style(tonal_input_style(palette)),
                text(format!(
                    "{}/40 caracteres",
                    app.friction.challenge_input.chars().count()
                ))
                .size(11)
                .font(FONT_UI)
                .color(palette.text_muted),
            ]
            .spacing(8)
            .into();
            (body, unlocked)
        }
        LockLevel::Level3 => {
            let remaining = L3_WAIT_SECS.saturating_sub(app.friction.elapsed_secs);
            let unlocked = can_unlock_level3(app.friction.elapsed_secs);
            let body = column![
                text("Modo Bóveda activo (Allowlist estricta).")
                    .size(14)
                    .font(FONT_UI_MEDIUM)
                    .color(palette.text_primary),
                if remaining > 0 {
                    row![
                        text("Salida de emergencia disponible en ")
                            .size(15)
                            .font(FONT_UI)
                            .color(palette.text_muted),
                        text(format!("{remaining}s"))
                            .size(18)
                            .font(FONT_MONO_SEMIBOLD)
                            .color(palette.friction_accent),
                    ]
                    .align_y(Alignment::Center)
                } else {
                    row![
                        text("Espera de 180s completada. Puedes usar la salida de emergencia.",)
                            .size(14)
                            .font(FONT_UI_MEDIUM)
                            .color(palette.accent)
                    ]
                },
            ]
            .spacing(12)
            .into();
            (body, unlocked)
        }
    };

    let mut unlock_btn = button(
        container(
            text("Continuar de todas formas")
                .size(13)
                .font(FONT_UI_MEDIUM),
        )
        .width(Length::Fill)
        .center_x(Length::Fill),
    )
    .width(Length::FillPortion(1))
    .padding([11, 14])
    .style(tonal_button_style(palette, false));
    if can_unlock {
        unlock_btn = unlock_btn.on_press(Message::FrictionConfirmBypass);
    }

    let actions = row![
        button(
            container(text("Volver al Enfoque").size(14).font(FONT_UI_SEMIBOLD))
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .width(Length::FillPortion(2))
        .padding([11, 14])
        .style(accent_cta_style(palette, true, None))
        .on_press(Message::FrictionReturnToFocus),
        unlock_btn,
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    container(
        column![
            header,
            container(mechanism_body)
                .width(Length::Fill)
                .padding(14)
                .style(tonal_panel_style(palette, 12.0)),
            Space::with_height(Length::Fill),
            actions,
        ]
        .spacing(14),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(22)
    .style(glass_shell_style(palette, 16.0))
    .into()
}
