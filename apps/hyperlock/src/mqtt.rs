use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::thread;
use std::time::Duration;

use hyperlock_config::MqttConfig;
use hyperlock_core::{EventPayload, EventSink, LockLevel, TimerCommand};
use rumqttc::{
    AsyncClient, Event, LastWill, MqttOptions, Packet, QoS, TlsConfiguration, Transport,
};
use serde_json::{json, Value};
use tokio::sync::{broadcast, mpsc, oneshot, Notify};

use crate::diagnostics::log_diagnostic;

const MQTT_OUTBOUND_CAPACITY: usize = 64;
const MQTT_BRIDGE_CAPACITY: usize = 64;
const MQTT_TEST_TIMEOUT_SECS: u64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MqttConnectionState {
    #[default]
    Disconnected,
    Connecting,
    Connected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MqttCommand {
    Start,
    StartFlow,
    ContinueFlow,
    FinishToBreak,
    SkipBreak,
    Stop,
}

impl MqttCommand {
    pub fn to_timer_command(self, focus_mins: u64, default_lock_level: LockLevel) -> TimerCommand {
        match self {
            Self::Start => TimerCommand::Start {
                focus_mins,
                lock_level: default_lock_level,
            },
            Self::StartFlow => TimerCommand::StartFlow {
                lock_level: default_lock_level,
            },
            Self::ContinueFlow => TimerCommand::ContinueFlow,
            Self::FinishToBreak => TimerCommand::FinishToBreak,
            Self::SkipBreak => TimerCommand::SkipBreak,
            Self::Stop => TimerCommand::Stop,
        }
    }
}

#[derive(Debug, Clone)]
pub enum MqttBridgeEvent {
    StateChanged(MqttConnectionState),
    CommandReceived(MqttCommand),
}

static MQTT_BRIDGE_BUS: OnceLock<broadcast::Sender<MqttBridgeEvent>> = OnceLock::new();

fn bridge_sender() -> &'static broadcast::Sender<MqttBridgeEvent> {
    MQTT_BRIDGE_BUS.get_or_init(|| {
        let (tx, _rx) = broadcast::channel(MQTT_BRIDGE_CAPACITY);
        tx
    })
}

pub fn subscribe_bridge_events() -> broadcast::Receiver<MqttBridgeEvent> {
    bridge_sender().subscribe()
}

fn publish_bridge_event(ev: MqttBridgeEvent) {
    let _ = bridge_sender().send(ev);
}

pub fn parse_mqtt_command(raw: &str) -> Option<MqttCommand> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let extracted = if trimmed.starts_with('{') {
        serde_json::from_str::<Value>(trimmed)
            .ok()
            .and_then(|v| {
                v.get("command")
                    .or_else(|| v.get("action"))
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_default()
    } else {
        trimmed.to_string()
    };

    match extracted.trim().to_ascii_lowercase().as_str() {
        "start" | "start_focus" => Some(MqttCommand::Start),
        "start_flow" | "flow" => Some(MqttCommand::StartFlow),
        "continue_flow" | "extend_flow" => Some(MqttCommand::ContinueFlow),
        "finish_to_break" | "break" => Some(MqttCommand::FinishToBreak),
        "skip_break" => Some(MqttCommand::SkipBreak),
        "stop" => Some(MqttCommand::Stop),
        _ => None,
    }
}

pub fn build_discovery_entries(cfg: &MqttConfig) -> Vec<(String, String)> {
    let discovery_prefix = cfg.effective_discovery_prefix();
    let device_id = cfg.effective_device_id();
    let availability_topic = cfg.topic("availability");
    let state_topic = cfg.topic("state");
    let event_topic = cfg.topic("event");
    let command_topic = cfg.topic("command");

    let device = json!({
        "identifiers": [device_id],
        "name": "Hyperlock",
        "manufacturer": "Hyperlock",
        "model": "Desktop Focus Timer",
        "sw_version": env!("CARGO_PKG_VERSION"),
    });

    let mut entries = Vec::with_capacity(9);

    let sensors = [
        (
            "phase",
            "Phase",
            &state_topic,
            "{{ value_json.phase }}",
            "mdi:timer-outline",
        ),
        (
            "block_index",
            "Block Index",
            &state_topic,
            "{{ value_json.block_index }}",
            "mdi:counter",
        ),
        (
            "last_event",
            "Last Event",
            &event_topic,
            "{{ value_json.event }}",
            "mdi:bell-ring-outline",
        ),
    ];

    for (object_id, name, topic, value_tpl, icon) in sensors {
        let config_topic = format!("{discovery_prefix}/sensor/{device_id}/{object_id}/config");
        let payload = json!({
            "name": name,
            "unique_id": format!("{device_id}_{object_id}"),
            "state_topic": topic,
            "value_template": value_tpl,
            "availability_topic": availability_topic,
            "payload_available": "online",
            "payload_not_available": "offline",
            "icon": icon,
            "device": device,
        });
        if let Ok(serialized) = serde_json::to_string(&payload) {
            entries.push((config_topic, serialized));
        }
    }

    let buttons = [
        ("start_focus", "Start Focus", "start", "mdi:play"),
        ("start_flow", "Start Flow", "start_flow", "mdi:infinity"),
        (
            "extend_flow",
            "Extend Flow",
            "continue_flow",
            "mdi:fast-forward",
        ),
        (
            "finish_to_break",
            "Finish to Break",
            "finish_to_break",
            "mdi:coffee",
        ),
        ("skip_break", "Skip Break", "skip_break", "mdi:skip-next"),
        ("stop", "Stop", "stop", "mdi:stop"),
    ];

    for (object_id, name, payload_press, icon) in buttons {
        let config_topic = format!("{discovery_prefix}/button/{device_id}/{object_id}/config");
        let payload = json!({
            "name": name,
            "unique_id": format!("{device_id}_{object_id}"),
            "command_topic": command_topic,
            "payload_press": payload_press,
            "availability_topic": availability_topic,
            "payload_available": "online",
            "payload_not_available": "offline",
            "icon": icon,
            "device": device,
        });
        if let Ok(serialized) = serde_json::to_string(&payload) {
            entries.push((config_topic, serialized));
        }
    }

    entries
}

fn state_json_from_payload(payload: &EventPayload) -> String {
    json!({
        "phase": payload.phase.as_str(),
        "block_index": payload.block_index,
        "duration_sec": payload.duration_sec,
    })
    .to_string()
}

struct ActiveMqttWorker {
    config: MqttConfig,
    outbound_tx: mpsc::Sender<EventPayload>,
    shutdown_tx: Option<oneshot::Sender<()>>,
    reconnect_notify: Arc<Notify>,
    join_handle: Option<thread::JoinHandle<()>>,
}

#[derive(Clone)]
pub struct MqttSink {
    config: Arc<RwLock<MqttConfig>>,
    connection_state: Arc<RwLock<MqttConnectionState>>,
    last_state_json: Arc<RwLock<String>>,
    worker: Arc<Mutex<Option<ActiveMqttWorker>>>,
}

impl MqttSink {
    pub fn new(initial: MqttConfig) -> Self {
        let sink = Self {
            config: Arc::new(RwLock::new(initial.clone())),
            connection_state: Arc::new(RwLock::new(MqttConnectionState::Disconnected)),
            last_state_json: Arc::new(RwLock::new(
                r#"{"phase":"idle","block_index":null,"duration_sec":0}"#.to_string(),
            )),
            worker: Arc::new(Mutex::new(None)),
        };

        if initial.enabled {
            sink.apply_config(initial);
        }
        sink
    }

    pub fn connection_state(&self) -> MqttConnectionState {
        *self
            .connection_state
            .read()
            .unwrap_or_else(|e| e.into_inner())
    }

    fn set_connection_state(&self, next: MqttConnectionState) {
        let changed = {
            let mut guard = self
                .connection_state
                .write()
                .unwrap_or_else(|e| e.into_inner());
            if *guard != next {
                *guard = next;
                true
            } else {
                false
            }
        };
        if changed {
            publish_bridge_event(MqttBridgeEvent::StateChanged(next));
        }
    }

    fn wake_reconnect(&self) {
        let guard = self.worker.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(worker) = guard.as_ref() {
            if worker.config.enabled {
                worker.reconnect_notify.notify_one();
            }
        }
    }

    pub fn apply_config(&self, next: MqttConfig) {
        {
            let mut cfg_guard = self.config.write().unwrap_or_else(|e| e.into_inner());
            *cfg_guard = next.clone();
        }

        let mut worker_guard = self.worker.lock().unwrap_or_else(|e| e.into_inner());

        if !next.enabled {
            if let Some(mut prev) = worker_guard.take() {
                if let Some(tx) = prev.shutdown_tx.take() {
                    let _ = tx.send(());
                }
                if let Some(handle) = prev.join_handle.take() {
                    let _ = thread::Builder::new()
                        .name("hyperlock-mqtt-stop".to_string())
                        .spawn(move || {
                            let _ = handle.join();
                        });
                }
            }
            self.set_connection_state(MqttConnectionState::Disconnected);
            return;
        }

        if let Some(existing) = worker_guard.as_ref() {
            if existing.config == next {
                if self.connection_state() != MqttConnectionState::Connected {
                    existing.reconnect_notify.notify_one();
                }
                return;
            }
        }

        let prev_handle = if let Some(mut prev) = worker_guard.take() {
            if let Some(tx) = prev.shutdown_tx.take() {
                let _ = tx.send(());
            }
            prev.join_handle.take()
        } else {
            None
        };

        let host_clean = sanitize_mqtt_host(&next.host);
        let host_ok =
            !host_clean.is_empty() && !host_clean.chars().any(char::is_whitespace) && next.port > 0;
        if !host_ok {
            if let Some(handle) = prev_handle {
                let _ = thread::Builder::new()
                    .name("hyperlock-mqtt-stop".to_string())
                    .spawn(move || {
                        let _ = handle.join();
                    });
            }
            self.set_connection_state(MqttConnectionState::Disconnected);
            return;
        }

        let (outbound_tx, outbound_rx) = mpsc::channel::<EventPayload>(MQTT_OUTBOUND_CAPACITY);
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        let reconnect_notify = Arc::new(Notify::new());

        let cfg_for_worker = next.clone();
        let notify_for_worker = Arc::clone(&reconnect_notify);
        let conn_state = Arc::clone(&self.connection_state);
        let last_state = Arc::clone(&self.last_state_json);

        let handle = thread::Builder::new()
            .name("hyperlock-mqtt-worker".to_string())
            .spawn(move || {
                if let Some(prev) = prev_handle {
                    let _ = prev.join();
                }
                run_mqtt_worker(
                    cfg_for_worker,
                    outbound_rx,
                    shutdown_rx,
                    notify_for_worker,
                    conn_state,
                    last_state,
                );
            })
            .ok();

        *worker_guard = Some(ActiveMqttWorker {
            config: next,
            outbound_tx,
            shutdown_tx: Some(shutdown_tx),
            reconnect_notify,
            join_handle: handle,
        });
    }

    /// Synchronously stops any active MQTT worker, publishing `"offline"` before app exit.
    pub fn shutdown_blocking(&self) {
        let mut prev = {
            let mut guard = self.worker.lock().unwrap_or_else(|e| e.into_inner());
            guard.take()
        };
        if let Some(ref mut worker) = prev {
            if let Some(tx) = worker.shutdown_tx.take() {
                let _ = tx.send(());
            }
            if let Some(handle) = worker.join_handle.take() {
                let _ = handle.join();
            }
        }
        self.set_connection_state(MqttConnectionState::Disconnected);
    }

    pub fn test_connection(&self) -> Result<(), String> {
        let cfg = self
            .config
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        validate_mqtt_target(&cfg)?;
        let sanitized_host = sanitize_mqtt_host(&cfg.host);

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| format!("Failed to create MQTT test runtime: {e}"))?;

        let outcome = rt.block_on(async move {
            let client_id = format!("{}_test", cfg.effective_device_id());
            let opts = build_mqtt_options(&cfg, &client_id, false);
            let (client, mut eventloop) = AsyncClient::new(opts, 8);

            let res = tokio::time::timeout(Duration::from_secs(MQTT_TEST_TIMEOUT_SECS), async {
                loop {
                    match eventloop.poll().await {
                        Ok(Event::Incoming(Packet::ConnAck(_))) => return Ok(()),
                        Ok(_) => {}
                        Err(err) => {
                            return Err(redact_secret(&format!("{err}"), cfg.password.as_deref()));
                        }
                    }
                }
            })
            .await;

            let _ = client.disconnect().await;
            let _ = tokio::time::timeout(Duration::from_millis(150), eventloop.poll()).await;

            match res {
                Ok(inner) => inner,
                Err(_) => Err(format!(
                    "Timeout ({MQTT_TEST_TIMEOUT_SECS}s) connecting to {sanitized_host}:{}",
                    cfg.port.max(1)
                )),
            }
        });

        if outcome.is_ok() {
            self.wake_reconnect();
        }
        outcome
    }
}

impl EventSink for MqttSink {
    fn emit(&self, payload: EventPayload) {
        {
            let mut guard = self
                .last_state_json
                .write()
                .unwrap_or_else(|e| e.into_inner());
            *guard = state_json_from_payload(&payload);
        }

        let guard = self.worker.lock().unwrap_or_else(|e| e.into_inner());
        let Some(worker) = guard.as_ref() else {
            return;
        };
        if !worker.config.enabled {
            return;
        }
        match worker.outbound_tx.try_send(payload) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full(dropped)) => {
                log_diagnostic(
                    "mqtt",
                    &format!("queue full, dropped event {}", dropped.event.as_str()),
                );
            }
            Err(mpsc::error::TrySendError::Closed(dropped)) => {
                log_diagnostic(
                    "mqtt",
                    &format!("worker closed, dropped event {}", dropped.event.as_str()),
                );
            }
        }
    }
}

pub fn sanitize_mqtt_host(raw: &str) -> String {
    let mut cleaned = raw.trim();
    for prefix in [
        "mqtts://", "mqtt://", "tcp://", "https://", "http://", "wss://", "ws://",
    ] {
        if cleaned.len() >= prefix.len() && cleaned[..prefix.len()].eq_ignore_ascii_case(prefix) {
            cleaned = &cleaned[prefix.len()..];
            break;
        }
    }
    cleaned.trim().trim_end_matches('/').trim().to_string()
}

fn validate_mqtt_target(cfg: &MqttConfig) -> Result<(), String> {
    let host = sanitize_mqtt_host(&cfg.host);
    if host.is_empty() {
        return Err("MQTT host is empty".to_string());
    }
    if host.chars().any(char::is_whitespace) {
        return Err("MQTT host cannot contain spaces".to_string());
    }
    if cfg.port == 0 {
        return Err("MQTT port must be greater than 0".to_string());
    }
    Ok(())
}

fn build_mqtt_options(cfg: &MqttConfig, client_id: &str, with_lwt: bool) -> MqttOptions {
    let host = sanitize_mqtt_host(&cfg.host);
    let mut opts = MqttOptions::new(client_id, host, cfg.port.max(1));
    opts.set_keep_alive(Duration::from_secs(30));

    if cfg.use_tls {
        opts.set_transport(Transport::tls_with_config(TlsConfiguration::Native));
    }

    if let Some(user) = cfg
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let pass = cfg.password.as_deref().unwrap_or("");
        opts.set_credentials(user, pass);
    }

    if with_lwt {
        opts.set_last_will(LastWill::new(
            cfg.topic("availability"),
            "offline",
            QoS::AtLeastOnce,
            true,
        ));
    }

    opts
}

fn update_shared_state(state_lock: &Arc<RwLock<MqttConnectionState>>, next: MqttConnectionState) {
    let changed = {
        let mut guard = state_lock.write().unwrap_or_else(|e| e.into_inner());
        if *guard != next {
            *guard = next;
            true
        } else {
            false
        }
    };
    if changed {
        publish_bridge_event(MqttBridgeEvent::StateChanged(next));
    }
}

fn run_mqtt_worker(
    cfg: MqttConfig,
    mut outbound_rx: mpsc::Receiver<EventPayload>,
    mut shutdown_rx: oneshot::Receiver<()>,
    reconnect_notify: Arc<Notify>,
    conn_state: Arc<RwLock<MqttConnectionState>>,
    last_state_json: Arc<RwLock<String>>,
) {
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            log_diagnostic("mqtt", &format!("runtime init failed: {err}"));
            update_shared_state(&conn_state, MqttConnectionState::Disconnected);
            return;
        }
    };

    rt.block_on(async move {
        let device_id = cfg.effective_device_id();
        let opts = build_mqtt_options(&cfg, &device_id, true);
        let (client, mut eventloop) = AsyncClient::new(opts, 64);

        let availability_topic = cfg.topic("availability");
        let command_topic = cfg.topic("command");
        let event_topic = cfg.topic("event");
        let state_topic = cfg.topic("state");
        let discovery_entries = build_discovery_entries(&cfg);

        update_shared_state(&conn_state, MqttConnectionState::Connecting);
        let mut backoff_secs: u64 = 1;

        loop {
            tokio::select! {
                _ = &mut shutdown_rx => {
                    let _ = client.try_publish(&availability_topic, QoS::AtLeastOnce, true, "offline");
                    let _ = client.disconnect().await;
                    let deadline = tokio::time::Instant::now() + Duration::from_millis(350);
                    while tokio::time::Instant::now() < deadline {
                        match tokio::time::timeout(Duration::from_millis(80), eventloop.poll()).await {
                            Ok(Ok(_)) => continue,
                            _ => break,
                        }
                    }
                    update_shared_state(&conn_state, MqttConnectionState::Disconnected);
                    break;
                }
                maybe_payload = outbound_rx.recv() => {
                    match maybe_payload {
                        Some(payload) => {
                            if let Ok(event_json) = serde_json::to_string(&payload) {
                                let _ = client.try_publish(&event_topic, QoS::AtLeastOnce, false, event_json);
                            }
                            let state_json = state_json_from_payload(&payload);
                            let _ = client.try_publish(&state_topic, QoS::AtLeastOnce, true, state_json);
                        }
                        None => {
                            let _ = client.try_publish(&availability_topic, QoS::AtLeastOnce, true, "offline");
                            let _ = client.disconnect().await;
                            update_shared_state(&conn_state, MqttConnectionState::Disconnected);
                            break;
                        }
                    }
                }
                poll_res = eventloop.poll() => {
                    match poll_res {
                        Ok(Event::Incoming(Packet::ConnAck(_))) => {
                            backoff_secs = 1;
                            update_shared_state(&conn_state, MqttConnectionState::Connected);

                            if let Err(err) = client.subscribe(&command_topic, QoS::AtLeastOnce).await {
                                let safe = redact_secret(&format!("{err}"), cfg.password.as_deref());
                                log_diagnostic("mqtt", &format!("subscribe failed: {safe}"));
                            }

                            let _ = client.publish(&availability_topic, QoS::AtLeastOnce, true, "online").await;

                            for (disc_topic, disc_payload) in &discovery_entries {
                                let _ = client.publish(disc_topic, QoS::AtLeastOnce, true, disc_payload.as_str()).await;
                            }

                            let initial_state = last_state_json
                                .read()
                                .unwrap_or_else(|e| e.into_inner())
                                .clone();
                            let _ = client.publish(&state_topic, QoS::AtLeastOnce, true, initial_state).await;
                        }
                        Ok(Event::Incoming(Packet::Publish(msg))) => {
                            if msg.topic == command_topic {
                                if let Ok(raw) = std::str::from_utf8(&msg.payload) {
                                    if let Some(cmd) = parse_mqtt_command(raw) {
                                        publish_bridge_event(MqttBridgeEvent::CommandReceived(cmd));
                                    }
                                }
                            }
                        }
                        Ok(_) => {}
                        Err(err) => {
                            let safe = redact_secret(&format!("{err}"), cfg.password.as_deref());
                            log_diagnostic("mqtt", &format!("connection error: {safe}"));
                            update_shared_state(&conn_state, MqttConnectionState::Connecting);

                            let wait = Duration::from_secs(backoff_secs);
                            backoff_secs = (backoff_secs * 2).min(30);

                            tokio::select! {
                                _ = &mut shutdown_rx => {
                                    update_shared_state(&conn_state, MqttConnectionState::Disconnected);
                                    break;
                                }
                                _ = reconnect_notify.notified() => {
                                    backoff_secs = 1;
                                }
                                _ = tokio::time::sleep(wait) => {}
                            }
                        }
                    }
                }
            }
        }
    });
}

fn redact_secret(text: &str, secret: Option<&str>) -> String {
    let Some(raw) = secret else {
        return text.to_string();
    };
    if raw.is_empty() {
        return text.to_string();
    }
    text.replace(raw, "[REDACTED]")
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyperlock_core::TimerPhase;

    #[test]
    fn parses_mqtt_commands_and_maps_to_timer_command() {
        assert_eq!(
            parse_mqtt_command("start").map(|c| c.to_timer_command(25, LockLevel::Level1)),
            Some(TimerCommand::Start {
                focus_mins: 25,
                lock_level: LockLevel::Level1,
            })
        );
        assert_eq!(
            parse_mqtt_command("  START_FLOW \n")
                .map(|c| c.to_timer_command(25, LockLevel::Level2)),
            Some(TimerCommand::StartFlow {
                lock_level: LockLevel::Level2,
            })
        );
        assert_eq!(
            parse_mqtt_command("continue_flow").map(|c| c.to_timer_command(25, LockLevel::Level1)),
            Some(TimerCommand::ContinueFlow)
        );
        assert_eq!(
            parse_mqtt_command(r#"{"command":"finish_to_break"}"#)
                .map(|c| c.to_timer_command(25, LockLevel::Level1)),
            Some(TimerCommand::FinishToBreak)
        );
        assert_eq!(
            parse_mqtt_command("skip_break").map(|c| c.to_timer_command(25, LockLevel::Level1)),
            Some(TimerCommand::SkipBreak)
        );
        assert_eq!(
            parse_mqtt_command("stop").map(|c| c.to_timer_command(25, LockLevel::Level1)),
            Some(TimerCommand::Stop)
        );
        assert_eq!(parse_mqtt_command("unknown_action"), None);
    }

    #[test]
    fn builds_home_assistant_discovery_payloads_under_single_device() {
        let cfg = MqttConfig {
            enabled: true,
            host: "127.0.0.1".to_string(),
            port: 1883,
            use_tls: false,
            username: None,
            password: None,
            base_topic: "hyperlock".to_string(),
            discovery_prefix: "homeassistant".to_string(),
            device_id: "hyperlock_desk".to_string(),
        };

        let entries = build_discovery_entries(&cfg);
        assert_eq!(entries.len(), 9);

        let topics: Vec<&str> = entries.iter().map(|(t, _)| t.as_str()).collect();
        assert!(topics.contains(&"homeassistant/sensor/hyperlock_desk/phase/config"));
        assert!(topics.contains(&"homeassistant/sensor/hyperlock_desk/block_index/config"));
        assert!(topics.contains(&"homeassistant/sensor/hyperlock_desk/last_event/config"));
        assert!(topics.contains(&"homeassistant/button/hyperlock_desk/start_focus/config"));
        assert!(topics.contains(&"homeassistant/button/hyperlock_desk/start_flow/config"));
        assert!(topics.contains(&"homeassistant/button/hyperlock_desk/extend_flow/config"));
        assert!(topics.contains(&"homeassistant/button/hyperlock_desk/finish_to_break/config"));
        assert!(topics.contains(&"homeassistant/button/hyperlock_desk/skip_break/config"));
        assert!(topics.contains(&"homeassistant/button/hyperlock_desk/stop/config"));

        let phase_val: Value = serde_json::from_str(&entries[0].1).expect("phase json");
        assert_eq!(phase_val["state_topic"], "hyperlock/hyperlock_desk/state");
        assert_eq!(
            phase_val["availability_topic"],
            "hyperlock/hyperlock_desk/availability"
        );
        assert_eq!(phase_val["device"]["identifiers"][0], "hyperlock_desk");
        assert_eq!(phase_val["device"]["name"], "Hyperlock");

        let stop_entry = entries
            .iter()
            .find(|(t, _)| t.ends_with("/stop/config"))
            .expect("stop discovery");
        let stop_val: Value = serde_json::from_str(&stop_entry.1).expect("stop json");
        assert_eq!(
            stop_val["command_topic"],
            "hyperlock/hyperlock_desk/command"
        );
        assert_eq!(stop_val["payload_press"], "stop");
    }

    #[test]
    fn redact_secret_never_leaks_mqtt_password() {
        let raw = "auth failed using password=super_secret_mqtt_pass on broker";
        let sanitized = redact_secret(raw, Some("super_secret_mqtt_pass"));
        assert!(!sanitized.contains("super_secret_mqtt_pass"));
        assert!(sanitized.contains("[REDACTED]"));
    }

    #[test]
    fn mqtt_emit_when_disabled_is_noop_and_non_blocking() {
        let sink = MqttSink::new(MqttConfig::default());
        assert_eq!(sink.connection_state(), MqttConnectionState::Disconnected);
        sink.emit(EventPayload::new(
            hyperlock_core::HyperlockEvent::FocusStarted,
            TimerPhase::Focus,
            Some(1),
            1500,
        ));
        assert_eq!(sink.connection_state(), MqttConnectionState::Disconnected);
    }

    #[test]
    fn sanitize_mqtt_host_strips_uri_prefixes_and_whitespace() {
        assert_eq!(
            sanitize_mqtt_host("  mqtt://192.168.1.50  "),
            "192.168.1.50"
        );
        assert_eq!(sanitize_mqtt_host("TCP://broker.local/"), "broker.local");
        assert_eq!(
            sanitize_mqtt_host("https://mqtt.example.com///"),
            "mqtt.example.com"
        );
        assert_eq!(sanitize_mqtt_host("http://localhost"), "localhost");
        assert_eq!(
            sanitize_mqtt_host("mqtts://broker.example.com"),
            "broker.example.com"
        );
        assert_eq!(sanitize_mqtt_host("localhost"), "localhost");
    }
}
