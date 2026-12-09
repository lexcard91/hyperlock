use std::time::Duration;

use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use iced::futures::SinkExt;
use iced::{event, keyboard, stream, window, Subscription};
use tray_icon::menu::MenuEvent;
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};

use crate::mqtt::{subscribe_bridge_events, MqttBridgeEvent};
use crate::views::transitions::ANIMATION_FRAME_MS;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    ToggleBubble,
    OpenConfigurator,
    WhatsNew,
    BrainDump,
    Quit,
    StartQuotaPass(String),
    EndQuotaPass(String),
}

#[derive(Debug, Clone)]
pub enum SubscriptionEvent {
    TimerTick,
    AnimationFrame,
    WindowWatchTick,
    BlockingMaintenanceTick,
    ConfiguratorCountdownTick,
    Tray(TrayAction),
    HotkeyPressed,
    KeyEscape(window::Id),
    KeyCaptured {
        window_id: window::Id,
        key: keyboard::Key,
        modifiers: keyboard::Modifiers,
    },
    WindowUnfocused(window::Id),
    WindowClosed(window::Id),
    WindowMoved(window::Id, iced::Point),
    UpdateCheckTick,
    Mqtt(MqttBridgeEvent),
}

pub const TRAY_ID_TOGGLE_BUBBLE: &str = "toggle_bubble";
pub const TRAY_ID_OPEN_CONFIGURATOR: &str = "open_configurator";
pub const TRAY_ID_WHATS_NEW: &str = "whats_new";
pub const TRAY_ID_BRAIN_DUMP: &str = "brain_dump";
pub const TRAY_ID_QUIT: &str = "quit";
pub const TRAY_PREFIX_START_PASS: &str = "quota_start:";
pub const TRAY_PREFIX_END_PASS: &str = "quota_end:";

pub fn parse_tray_menu_id(id: &str) -> Option<TrayAction> {
    match id {
        TRAY_ID_TOGGLE_BUBBLE => Some(TrayAction::ToggleBubble),
        TRAY_ID_OPEN_CONFIGURATOR => Some(TrayAction::OpenConfigurator),
        TRAY_ID_WHATS_NEW => Some(TrayAction::WhatsNew),
        TRAY_ID_BRAIN_DUMP => Some(TrayAction::BrainDump),
        TRAY_ID_QUIT => Some(TrayAction::Quit),
        _ => {
            if let Some(rule_id) = id.strip_prefix(TRAY_PREFIX_START_PASS) {
                if !rule_id.is_empty() {
                    return Some(TrayAction::StartQuotaPass(rule_id.to_string()));
                }
            } else if let Some(rule_id) = id.strip_prefix(TRAY_PREFIX_END_PASS) {
                if !rule_id.is_empty() {
                    return Some(TrayAction::EndQuotaPass(rule_id.to_string()));
                }
            }
            None
        }
    }
}

pub fn build_subscriptions(
    watch_windows: bool,
    maintenance_active: bool,
    configurator_live_tick: bool,
    capturing_hotkey: bool,
    animating_transition: bool,
) -> Subscription<SubscriptionEvent> {
    let mut subs = vec![
        timer_subscription(),
        update_poll_subscription(),
        tray_subscription(),
        hotkey_subscription(),
        escape_key_subscription(),
        window_events_subscription(),
        mqtt_subscription(),
    ];

    if animating_transition {
        subs.push(animation_frame_subscription());
    }

    if capturing_hotkey {
        subs.push(hotkey_capture_subscription());
    }

    if watch_windows {
        subs.push(window_watcher_subscription());
    }

    if maintenance_active {
        subs.push(blocking_maintenance_subscription());
    }

    if configurator_live_tick {
        subs.push(configurator_countdown_subscription());
    }

    Subscription::batch(subs)
}

fn animation_frame_subscription() -> Subscription<SubscriptionEvent> {
    Subscription::run(|| {
        stream::channel(8, |mut sender| async move {
            let mut interval = tokio::time::interval(Duration::from_millis(ANIMATION_FRAME_MS));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;
                if sender
                    .send(SubscriptionEvent::AnimationFrame)
                    .await
                    .is_err()
                {
                    break;
                }
            }
        })
    })
}

fn update_poll_subscription() -> Subscription<SubscriptionEvent> {
    Subscription::run(|| {
        stream::channel(4, |mut sender| async move {
            let mut interval = tokio::time::interval(Duration::from_secs(4 * 3600));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            // Skip immediate first tick because initialization triggers an immediate check.
            interval.tick().await;
            loop {
                interval.tick().await;
                if sender
                    .send(SubscriptionEvent::UpdateCheckTick)
                    .await
                    .is_err()
                {
                    break;
                }
            }
        })
    })
}

fn window_events_subscription() -> Subscription<SubscriptionEvent> {
    event::listen_with(|ev, _status, id| match ev {
        iced::Event::Window(window::Event::Unfocused) => {
            Some(SubscriptionEvent::WindowUnfocused(id))
        }
        iced::Event::Window(window::Event::Closed) => Some(SubscriptionEvent::WindowClosed(id)),
        iced::Event::Window(window::Event::Moved(point)) => {
            Some(SubscriptionEvent::WindowMoved(id, point))
        }
        _ => None,
    })
}

fn timer_subscription() -> Subscription<SubscriptionEvent> {
    Subscription::run(|| {
        stream::channel(8, |mut sender| async move {
            let mut interval = tokio::time::interval(Duration::from_secs(1));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;
                if sender.send(SubscriptionEvent::TimerTick).await.is_err() {
                    break;
                }
            }
        })
    })
}

fn window_watcher_subscription() -> Subscription<SubscriptionEvent> {
    Subscription::run(|| {
        stream::channel(8, |mut sender| async move {
            let mut interval = tokio::time::interval(Duration::from_millis(500));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;
                if sender
                    .send(SubscriptionEvent::WindowWatchTick)
                    .await
                    .is_err()
                {
                    break;
                }
            }
        })
    })
}

fn blocking_maintenance_subscription() -> Subscription<SubscriptionEvent> {
    Subscription::run(|| {
        stream::channel(4, |mut sender| async move {
            let mut interval = tokio::time::interval(Duration::from_secs(5));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;
                if sender
                    .send(SubscriptionEvent::BlockingMaintenanceTick)
                    .await
                    .is_err()
                {
                    break;
                }
            }
        })
    })
}

fn configurator_countdown_subscription() -> Subscription<SubscriptionEvent> {
    Subscription::run(|| {
        stream::channel(4, |mut sender| async move {
            let mut interval = tokio::time::interval(Duration::from_secs(1));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;
                if sender
                    .send(SubscriptionEvent::ConfiguratorCountdownTick)
                    .await
                    .is_err()
                {
                    break;
                }
            }
        })
    })
}

fn tray_subscription() -> Subscription<SubscriptionEvent> {
    Subscription::run(|| {
        stream::channel(16, |mut sender| async move {
            let mut interval = tokio::time::interval(Duration::from_millis(50));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;

                while let Ok(menu_event) = MenuEvent::receiver().try_recv() {
                    if let Some(act) = parse_tray_menu_id(menu_event.id.0.as_str()) {
                        if sender.send(SubscriptionEvent::Tray(act)).await.is_err() {
                            return;
                        }
                    }
                }

                while let Ok(tray_event) = TrayIconEvent::receiver().try_recv() {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = tray_event
                    {
                        if sender
                            .send(SubscriptionEvent::Tray(TrayAction::ToggleBubble))
                            .await
                            .is_err()
                        {
                            return;
                        }
                    }
                }
            }
        })
    })
}

fn hotkey_subscription() -> Subscription<SubscriptionEvent> {
    Subscription::run(|| {
        stream::channel(8, |mut sender| async move {
            let mut interval = tokio::time::interval(Duration::from_millis(50));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;

                while let Ok(hk_event) = GlobalHotKeyEvent::receiver().try_recv() {
                    if hk_event.state == HotKeyState::Pressed
                        && sender.send(SubscriptionEvent::HotkeyPressed).await.is_err()
                    {
                        return;
                    }
                }
            }
        })
    })
}

fn escape_key_subscription() -> Subscription<SubscriptionEvent> {
    event::listen_with(|ev, _status, window_id| {
        if let iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            ..
        }) = ev
        {
            Some(SubscriptionEvent::KeyEscape(window_id))
        } else {
            None
        }
    })
}

fn hotkey_capture_subscription() -> Subscription<SubscriptionEvent> {
    event::listen_with(|ev, _status, window_id| {
        if let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = ev {
            if matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
                return None;
            }
            Some(SubscriptionEvent::KeyCaptured {
                window_id,
                key,
                modifiers,
            })
        } else {
            None
        }
    })
}

fn mqtt_subscription() -> Subscription<SubscriptionEvent> {
    Subscription::run(|| {
        stream::channel(16, |mut sender| async move {
            let mut rx = subscribe_bridge_events();
            loop {
                match rx.recv().await {
                    Ok(ev) => {
                        if sender.send(SubscriptionEvent::Mqtt(ev)).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_tray_menu_id_handles_static_and_quota_ids() {
        assert_eq!(
            parse_tray_menu_id(TRAY_ID_TOGGLE_BUBBLE),
            Some(TrayAction::ToggleBubble)
        );
        assert_eq!(
            parse_tray_menu_id(TRAY_ID_WHATS_NEW),
            Some(TrayAction::WhatsNew)
        );
        assert_eq!(parse_tray_menu_id(TRAY_ID_QUIT), Some(TrayAction::Quit));
        assert_eq!(
            parse_tray_menu_id("quota_start:social-rule"),
            Some(TrayAction::StartQuotaPass("social-rule".to_string()))
        );
        assert_eq!(
            parse_tray_menu_id("quota_end:games-rule"),
            Some(TrayAction::EndQuotaPass("games-rule".to_string()))
        );
        assert_eq!(parse_tray_menu_id("quota_start:"), None);
        assert_eq!(parse_tray_menu_id("unknown"), None);
    }
}
