use std::sync::Arc;

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

pub const EVENT_SOURCE: &str = "hyperlock";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HyperlockEvent {
    FocusStarted,
    FlowEntered,
    BreakStarted,
    StrictBreakReset,
    SessionCompleted,
    SessionStopped,
    BrainDumpSaved,
}

impl HyperlockEvent {
    pub const ALL: [Self; 7] = [
        Self::FocusStarted,
        Self::FlowEntered,
        Self::BreakStarted,
        Self::StrictBreakReset,
        Self::SessionCompleted,
        Self::SessionStopped,
        Self::BrainDumpSaved,
    ];

    pub const DEFAULT_ENABLED: [Self; 5] = [
        Self::FocusStarted,
        Self::FlowEntered,
        Self::BreakStarted,
        Self::SessionCompleted,
        Self::SessionStopped,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FocusStarted => "focus_started",
            Self::FlowEntered => "flow_entered",
            Self::BreakStarted => "break_started",
            Self::StrictBreakReset => "strict_break_reset",
            Self::SessionCompleted => "session_completed",
            Self::SessionStopped => "session_stopped",
            Self::BrainDumpSaved => "brain_dump_saved",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerPhase {
    Idle,
    Focus,
    Flow,
    ShortBreak,
    LongBreak,
}

impl TimerPhase {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Focus => "focus",
            Self::Flow => "flow",
            Self::ShortBreak => "short_break",
            Self::LongBreak => "long_break",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventPayload {
    pub event: HyperlockEvent,
    pub phase: TimerPhase,
    pub block_index: Option<u8>,
    pub duration_sec: u64,
    pub timestamp: String,
    pub source: String,
}

impl EventPayload {
    pub fn new(
        event: HyperlockEvent,
        phase: TimerPhase,
        block_index: Option<u8>,
        duration_sec: u64,
    ) -> Self {
        Self {
            event,
            phase,
            block_index,
            duration_sec,
            timestamp: Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
            source: EVENT_SOURCE.to_string(),
        }
    }
}

/// Transport-agnostic non-blocking sink for outgoing domain events (Webhooks, MQTT, local API, logs).
pub trait EventSink: Send + Sync {
    fn emit(&self, payload: EventPayload);
}

#[derive(Debug, Default)]
pub struct NoopEventSink;

impl EventSink for NoopEventSink {
    fn emit(&self, _payload: EventPayload) {}
}

/// Fan-out dispatcher that forwards each event payload to all registered sinks.
#[derive(Clone, Default)]
pub struct MultiEventSink {
    sinks: Vec<Arc<dyn EventSink>>,
}

impl MultiEventSink {
    pub fn new(sinks: Vec<Arc<dyn EventSink>>) -> Self {
        Self { sinks }
    }

    pub fn push(&mut self, sink: Arc<dyn EventSink>) {
        self.sinks.push(sink);
    }

    pub fn len(&self) -> usize {
        self.sinks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sinks.is_empty()
    }
}

impl EventSink for MultiEventSink {
    fn emit(&self, payload: EventPayload) {
        if self.sinks.is_empty() {
            return;
        }
        for sink in &self.sinks {
            sink.emit(payload.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct MockEventSink {
        captured: Mutex<Vec<EventPayload>>,
    }

    impl EventSink for MockEventSink {
        fn emit(&self, payload: EventPayload) {
            if let Ok(mut g) = self.captured.lock() {
                g.push(payload);
            }
        }
    }

    #[test]
    fn multi_event_sink_propagates_to_all_registered_sinks() {
        let sink_a = Arc::new(MockEventSink::default());
        let sink_b = Arc::new(MockEventSink::default());

        let mut multi = MultiEventSink::new(vec![sink_a.clone()]);
        multi.push(sink_b.clone());
        assert_eq!(multi.len(), 2);
        assert!(!multi.is_empty());

        let payload =
            EventPayload::new(HyperlockEvent::FlowEntered, TimerPhase::Flow, Some(3), 3600);
        multi.emit(payload.clone());

        let a_items = sink_a.captured.lock().expect("lock sink_a");
        let b_items = sink_b.captured.lock().expect("lock sink_b");
        assert_eq!(a_items.as_slice(), &[payload.clone()]);
        assert_eq!(b_items.as_slice(), &[payload]);
    }

    #[test]
    fn event_payload_serializes_with_expected_contract() {
        let payload = EventPayload::new(
            HyperlockEvent::FocusStarted,
            TimerPhase::Focus,
            Some(2),
            2700,
        );

        let json_val = serde_json::to_value(&payload).expect("serialize EventPayload");
        assert_eq!(json_val["event"], "focus_started");
        assert_eq!(json_val["phase"], "focus");
        assert_eq!(json_val["block_index"], 2);
        assert_eq!(json_val["duration_sec"], 2700);
        assert_eq!(json_val["source"], "hyperlock");
        let ts = json_val["timestamp"].as_str().expect("timestamp string");
        assert!(ts.ends_with('Z'));
        chrono::DateTime::parse_from_rfc3339(ts).expect("valid ISO-8601 timestamp");

        let serialized_all: Vec<&str> = HyperlockEvent::ALL
            .into_iter()
            .map(HyperlockEvent::as_str)
            .collect();
        assert_eq!(
            serialized_all,
            vec![
                "focus_started",
                "flow_entered",
                "break_started",
                "strict_break_reset",
                "session_completed",
                "session_stopped",
                "brain_dump_saved",
            ]
        );
    }

    #[test]
    fn timer_phase_serializes_in_snake_case() {
        let phases = [
            (TimerPhase::Idle, "idle"),
            (TimerPhase::Focus, "focus"),
            (TimerPhase::Flow, "flow"),
            (TimerPhase::ShortBreak, "short_break"),
            (TimerPhase::LongBreak, "long_break"),
        ];
        for (phase, expected) in phases {
            let val = serde_json::to_value(phase).expect("serialize phase");
            assert_eq!(val, expected);
            assert_eq!(phase.as_str(), expected);
        }
    }
}
