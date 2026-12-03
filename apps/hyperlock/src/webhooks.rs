use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::{Arc, OnceLock, RwLock};
use std::thread;
use std::time::Duration;

use hyperlock_config::{validate_webhook_url, WebhookConfig};
use hyperlock_core::{EventPayload, EventSink, HyperlockEvent, TimerPhase};

use crate::diagnostics::log_diagnostic;

const WEBHOOK_QUEUE_CAPACITY: usize = 64;
const WEBHOOK_TIMEOUT_SECS: u64 = 3;

#[derive(Clone)]
pub struct WebhookSink {
    config: Arc<RwLock<WebhookConfig>>,
    sender: Arc<OnceLock<SyncSender<EventPayload>>>,
}

impl WebhookSink {
    pub fn new(initial: WebhookConfig) -> Self {
        Self {
            config: Arc::new(RwLock::new(initial)),
            sender: Arc::new(OnceLock::new()),
        }
    }

    pub fn update_config(&self, next: WebhookConfig) {
        let mut guard = self.config.write().unwrap_or_else(|e| e.into_inner());
        *guard = next;
    }

    fn snapshot_config(&self) -> WebhookConfig {
        self.config
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn get_or_spawn_sender(&self) -> &SyncSender<EventPayload> {
        self.sender.get_or_init(|| {
            let (tx, rx) = mpsc::sync_channel::<EventPayload>(WEBHOOK_QUEUE_CAPACITY);
            let config = Arc::clone(&self.config);
            let _ = thread::Builder::new()
                .name("hyperlock-webhook-worker".to_string())
                .spawn(move || {
                    let mut agent: Option<ureq::Agent> = None;
                    while let Ok(payload) = rx.recv() {
                        let cfg = config.read().unwrap_or_else(|e| e.into_inner()).clone();
                        if !cfg.enabled || !cfg.allows_event(payload.event.as_str()) {
                            continue;
                        }
                        let active_agent = match agent.as_ref() {
                            Some(existing) => existing,
                            None => match build_webhook_agent() {
                                Ok(built) => {
                                    agent = Some(built);
                                    match agent.as_ref() {
                                        Some(a) => a,
                                        None => continue,
                                    }
                                }
                                Err(err) => {
                                    log_diagnostic("webhook", &err);
                                    continue;
                                }
                            },
                        };
                        if let Err(err) = dispatch_payload(active_agent, &cfg, &payload) {
                            let safe_err =
                                redact_secret(&err, cfg.sanitized_bearer_header().as_deref());
                            log_diagnostic(
                                "webhook",
                                &format!(
                                    "delivery failed ({}): {safe_err}",
                                    payload.event.as_str()
                                ),
                            );
                        }
                    }
                });
            tx
        })
    }

    /// Blocking test helper invoked asynchronously from Settings to validate connectivity & headers.
    pub fn send_test_event(&self) -> Result<(), String> {
        let cfg = self.snapshot_config();
        validate_webhook_url(&cfg.url)?;
        let agent = build_webhook_agent()?;
        let test_payload =
            EventPayload::new(HyperlockEvent::FocusStarted, TimerPhase::Focus, Some(1), 0);
        dispatch_payload(&agent, &cfg, &test_payload)
            .map_err(|err| redact_secret(&err, cfg.sanitized_bearer_header().as_deref()))
    }
}

impl EventSink for WebhookSink {
    fn emit(&self, payload: EventPayload) {
        let cfg = self.snapshot_config();
        if !cfg.enabled || !cfg.allows_event(payload.event.as_str()) {
            return;
        }
        if let Err(err) = validate_webhook_url(&cfg.url) {
            log_diagnostic(
                "webhook",
                &format!("skipped event {}: {err}", payload.event.as_str()),
            );
            return;
        }

        let tx = self.get_or_spawn_sender();
        match tx.try_send(payload) {
            Ok(()) => {}
            Err(TrySendError::Full(dropped)) => {
                log_diagnostic(
                    "webhook",
                    &format!("queue full, dropped event {}", dropped.event.as_str()),
                );
            }
            Err(TrySendError::Disconnected(dropped)) => {
                log_diagnostic(
                    "webhook",
                    &format!("worker stopped, dropped event {}", dropped.event.as_str()),
                );
            }
        }
    }
}

fn build_webhook_agent() -> Result<ureq::Agent, String> {
    let connector = ureq::native_tls::TlsConnector::new()
        .map_err(|e| format!("TLS initialization failed: {e}"))?;
    let timeout = Duration::from_secs(WEBHOOK_TIMEOUT_SECS);
    Ok(ureq::AgentBuilder::new()
        .timeout_connect(timeout)
        .timeout_read(timeout)
        .timeout_write(timeout)
        .tls_connector(Arc::new(connector))
        .build())
}

fn dispatch_payload(
    agent: &ureq::Agent,
    cfg: &WebhookConfig,
    payload: &EventPayload,
) -> Result<(), String> {
    validate_webhook_url(&cfg.url)?;
    let url = cfg.url.trim();
    let json_body =
        serde_json::to_string(payload).map_err(|e| format!("JSON encode error: {e}"))?;

    let mut req = agent.post(url).set("Content-Type", "application/json").set(
        "User-Agent",
        &format!("hyperlock/{}", env!("CARGO_PKG_VERSION")),
    );

    if let Some(bearer) = cfg.sanitized_bearer_header() {
        req = req.set("Authorization", &bearer);
    }

    match req.send_string(&json_body) {
        Ok(resp) => {
            let status = resp.status();
            if (200..300).contains(&status) {
                Ok(())
            } else {
                Err(format!("HTTP {status}"))
            }
        }
        Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {code}")),
        Err(ureq::Error::Transport(err)) => Err(format!("transport error: {err}")),
    }
}

fn redact_secret(text: &str, bearer: Option<&str>) -> String {
    let Some(header) = bearer else {
        return text.to_string();
    };
    let raw_token = header.strip_prefix("Bearer ").unwrap_or(header).trim();
    let mut out = text.replace(header, "[REDACTED]");
    if !raw_token.is_empty() {
        out = out.replace(raw_token, "[REDACTED]");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_secret_never_leaks_bearer_token() {
        let leaked =
            "request failed with Authorization: Bearer super-secret-xyz and token super-secret-xyz";
        let sanitized = redact_secret(leaked, Some("Bearer super-secret-xyz"));
        assert!(!sanitized.contains("super-secret-xyz"));
        assert!(sanitized.contains("[REDACTED]"));
    }

    #[test]
    fn emit_uses_non_blocking_try_send_when_queue_is_full() {
        let (tx, _rx) = mpsc::sync_channel(1);
        let once = Arc::new(OnceLock::new());
        assert!(once.set(tx).is_ok());

        let sink = WebhookSink {
            config: Arc::new(RwLock::new(WebhookConfig {
                enabled: true,
                url: "https://example.com/hook".to_string(),
                auth_header: Some("secret-token".to_string()),
                events: vec!["focus_started".to_string()],
            })),
            sender: once,
        };

        // First fills capacity=1, second hits TrySendError::Full without blocking.
        sink.emit(EventPayload::new(
            HyperlockEvent::FocusStarted,
            TimerPhase::Focus,
            Some(1),
            60,
        ));
        sink.emit(EventPayload::new(
            HyperlockEvent::FocusStarted,
            TimerPhase::Focus,
            Some(1),
            60,
        ));
    }

    #[test]
    fn url_validation_accepts_http_https_and_rejects_other_schemes() {
        assert!(validate_webhook_url("https://hooks.example.com/hyperlock").is_ok());
        assert!(validate_webhook_url("http://localhost:8123/api/webhook").is_ok());
        assert!(validate_webhook_url("ftp://example.com/hook").is_err());
        assert!(validate_webhook_url("not-a-url").is_err());
        assert!(validate_webhook_url("").is_err());
    }
}
