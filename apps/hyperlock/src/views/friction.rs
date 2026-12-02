use iced::widget::{button, column, container, row, text, text_input, Space};
use iced::{Alignment, Element, Length};

use hyperlock_core::blocker::{
    can_unlock_level1, can_unlock_level2, can_unlock_level3, L1_WAIT_SECS, L3_WAIT_SECS,
};
use hyperlock_core::LockLevel;

use crate::app::{HyperlockApp, Message};
use crate::theme::{
    accent_button_style, elevated_card_style, friction_card_style, ghost_button_style,
    glass_input_style, ACCENT_FOCUS, ACCENT_FRICTION, JETBRAINS_MONO, TEXT_MUTED, TEXT_PRIMARY,
};

pub fn view<'a>(app: &'a HyperlockApp) -> Element<'a, Message> {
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
                .font(JETBRAINS_MONO)
                .color(ACCENT_FRICTION),
            Space::with_width(Length::Fill),
            text(app.timer.lock_level().label())
                .size(11)
                .font(JETBRAINS_MONO)
                .color(TEXT_MUTED),
        ],
        text(format!("Intercepción: {target}"))
            .size(20)
            .color(TEXT_PRIMARY),
        text(format!("Intención activa: «{intent_reminder}»"))
            .size(13)
            .color(TEXT_MUTED),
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
                    .font(JETBRAINS_MONO)
                    .color(if remaining > 0 {
                        ACCENT_FOCUS
                    } else {
                        TEXT_PRIMARY
                    }),
                text_input(
                    "¿Para qué necesitas abrir esto?",
                    &app.friction.reason_input,
                )
                .on_input(Message::FrictionReasonChanged)
                .padding([10, 12])
                .size(14)
                .style(glass_input_style),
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
                text(paste_warning)
                    .size(12)
                    .color(if app.friction.paste_blocked_notice {
                        ACCENT_FRICTION
                    } else {
                        TEXT_MUTED
                    }),
                container(
                    text(app.friction.challenge.as_str())
                        .size(14)
                        .font(JETBRAINS_MONO)
                        .color(ACCENT_FOCUS),
                )
                .width(Length::Fill)
                .padding([10, 12])
                .style(elevated_card_style(8.0)),
                text_input("Escribe el reto aquí...", &app.friction.challenge_input)
                    .on_input(Message::FrictionChallengeChanged)
                    .on_paste(|_| Message::FrictionChallengePasteBlocked)
                    .font(JETBRAINS_MONO)
                    .padding([10, 12])
                    .size(13)
                    .style(glass_input_style),
                text(format!(
                    "{}/40 caracteres",
                    app.friction.challenge_input.chars().count()
                ))
                .size(11)
                .font(JETBRAINS_MONO)
                .color(TEXT_MUTED),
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
                    .color(TEXT_PRIMARY),
                text(if remaining > 0 {
                    format!("Salida de emergencia disponible en {remaining}s")
                } else {
                    "Espera de 180s completada. Puedes usar la salida de emergencia.".to_string()
                })
                .size(18)
                .font(JETBRAINS_MONO)
                .color(if remaining > 0 {
                    ACCENT_FRICTION
                } else {
                    ACCENT_FOCUS
                }),
            ]
            .spacing(12)
            .into();
            (body, unlocked)
        }
    };

    let mut unlock_btn = button(
        container(text("Continuar de todas formas").size(13))
            .width(Length::Fill)
            .center_x(Length::Fill),
    )
    .width(Length::FillPortion(1))
    .padding([11, 14])
    .style(ghost_button_style(false));
    if can_unlock {
        unlock_btn = unlock_btn.on_press(Message::FrictionConfirmBypass);
    }

    let actions = row![
        button(
            container(text("Volver al Enfoque").size(14).font(JETBRAINS_MONO),)
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .width(Length::FillPortion(2))
        .padding([11, 14])
        .style(accent_button_style(ACCENT_FOCUS))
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
                .style(elevated_card_style(12.0)),
            Space::with_height(Length::Fill),
            actions,
        ]
        .spacing(14),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(22)
    .style(friction_card_style())
    .into()
}
