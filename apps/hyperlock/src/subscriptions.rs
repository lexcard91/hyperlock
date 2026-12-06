use std::time::Duration;

use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use iced::futures::SinkExt;
use iced::{event, keyboard, stream, window, Subscription};
use tray_icon::menu::MenuEvent;
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};

use crate::mqtt::{subscribe_bridge_events, MqttBridgeEvent};
use crate::views::transitions::ANIMATION_FRAME_MS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleBubble,
    OpenConfigurator,
    BrainDump,
    Quit,
}

#[derive(Debug, Clone)]
pub enum SubscriptionEvent {
    TimerTick,
    AnimationFrame,
    WindowWatchTick,
    BlockingMaintenanceTick,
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
pub const TRAY_ID_BRAIN_DUMP: &str = "brain_dump";
pub const TRAY_ID_QUIT: &str = "quit";

pub fn build_subscriptions(
    watch_windows: bool,
    maintenance_active: bool,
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

fn tray_subscription() -> Subscription<SubscriptionEvent> {
    Subscription::run(|| {
        stream::channel(16, |mut sender| async move {
            let mut interval = tokio::time::interval(Duration::from_millis(50));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;

                while let Ok(menu_event) = MenuEvent::receiver().try_recv() {
                    let action = match menu_event.id.0.as_str() {
                        TRAY_ID_TOGGLE_BUBBLE => Some(TrayAction::ToggleBubble),
                        TRAY_ID_OPEN_CONFIGURATOR => Some(TrayAction::OpenConfigurator),
                        TRAY_ID_BRAIN_DUMP => Some(TrayAction::BrainDump),
                        TRAY_ID_QUIT => Some(TrayAction::Quit),
                        _ => None,
                    };
                    if let Some(act) = action {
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
