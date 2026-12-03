use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::events::{EventPayload, EventSink, HyperlockEvent, NoopEventSink, TimerPhase};
use crate::{LockLevel, TimerState};

const STRICT_BREAK_IDLE_THRESHOLD_MS: u64 = 1000;
const STRICT_BREAK_RESET_COOLDOWN_SECS: u64 = 5;
const AWAITING_DECISION_AUTO_FLOW_SECS: u64 = 180;
const AWAITING_DECISION_ACTIVE_INPUT_MS: u64 = 15_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BreakKind {
    Short,
    Long,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndOfFocusMode {
    #[default]
    AskInPill,
    AutoBreak,
    AutoFlow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimerConfig {
    pub focus_duration_mins: u64,
    pub short_break_mins: u64,
    pub long_break_mins: u64,
    pub max_flow_extension_mins: u64,
    pub end_of_focus: EndOfFocusMode,
    pub strict_break_mode: bool,
    pub strict_break_grace_secs: u64,
    pub long_break_interval: u32,
}

impl Default for TimerConfig {
    fn default() -> Self {
        Self {
            focus_duration_mins: 45,
            short_break_mins: 10,
            long_break_mins: 20,
            max_flow_extension_mins: 60,
            end_of_focus: EndOfFocusMode::AskInPill,
            strict_break_mode: false,
            strict_break_grace_secs: 15,
            long_break_interval: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerCommand {
    Start {
        focus_mins: u64,
        lock_level: LockLevel,
    },
    StartFlow {
        lock_level: LockLevel,
    },
    ExtendMinutes {
        extra_mins: u64,
    },
    Tick {
        idle_duration_ms: Option<u64>,
    },
    Pause,
    Resume,
    FinishToBreak,
    ContinueFlow,
    SkipBreak,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerEvent {
    StartedFocus,
    FocusCompleted { next_break: BreakKind },
    EnteredFlowExtension,
    CircuitBreakerReached,
    EnteredBreak(BreakKind),
    StrictBreakReset,
    BreakCompleted,
    ReturnedToIdle,
}

#[derive(Clone)]
pub struct TimerEngine {
    config: TimerConfig,
    state: TimerState,
    lock_level: LockLevel,
    paused: bool,
    completed_focus_blocks: u32,
    focus_block_counted_this_session: bool,
    session_focus_secs: u64,
    session_flow_secs: u64,
    break_elapsed_secs: u64,
    break_reset_cooldown_secs: u64,
    awaiting_decision_elapsed_secs: u64,
    event_sink: Arc<dyn EventSink>,
}

impl fmt::Debug for TimerEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TimerEngine")
            .field("config", &self.config)
            .field("state", &self.state)
            .field("lock_level", &self.lock_level)
            .field("paused", &self.paused)
            .field("completed_focus_blocks", &self.completed_focus_blocks)
            .field(
                "focus_block_counted_this_session",
                &self.focus_block_counted_this_session,
            )
            .field("session_focus_secs", &self.session_focus_secs)
            .field("session_flow_secs", &self.session_flow_secs)
            .field("break_elapsed_secs", &self.break_elapsed_secs)
            .field(
                "awaiting_decision_elapsed_secs",
                &self.awaiting_decision_elapsed_secs,
            )
            .finish()
    }
}

impl TimerEngine {
    pub fn new(config: TimerConfig, default_lock_level: LockLevel) -> Self {
        Self {
            config,
            state: TimerState::Idle,
            lock_level: default_lock_level,
            paused: false,
            completed_focus_blocks: 0,
            focus_block_counted_this_session: false,
            session_focus_secs: 0,
            session_flow_secs: 0,
            break_elapsed_secs: 0,
            break_reset_cooldown_secs: 0,
            awaiting_decision_elapsed_secs: 0,
            event_sink: Arc::new(NoopEventSink),
        }
    }

    pub fn with_event_sink(mut self, sink: Arc<dyn EventSink>) -> Self {
        self.event_sink = sink;
        self
    }

    pub fn set_event_sink(&mut self, sink: Arc<dyn EventSink>) {
        self.event_sink = sink;
    }

    pub fn current_phase(&self) -> TimerPhase {
        match self.state {
            TimerState::Idle => TimerPhase::Idle,
            TimerState::Focus { .. } | TimerState::AwaitingDecision { .. } => TimerPhase::Focus,
            TimerState::FlowExtension { .. } | TimerState::CircuitBreaker { .. } => {
                TimerPhase::Flow
            }
            TimerState::ShortBreak { .. } => TimerPhase::ShortBreak,
            TimerState::LongBreak { .. } => TimerPhase::LongBreak,
        }
    }

    pub fn current_block_index(&self) -> Option<u8> {
        if matches!(self.state, TimerState::Idle) {
            return None;
        }
        Some(self.active_cycle_block_index())
    }

    fn active_cycle_block_index(&self) -> u8 {
        let interval = self.config.long_break_interval.max(1);
        let zero_based = if self.focus_block_counted_this_session && self.completed_focus_blocks > 0
        {
            (self.completed_focus_blocks - 1) % interval
        } else {
            self.completed_focus_blocks % interval
        };
        u8::try_from(zero_based + 1).unwrap_or(1)
    }

    fn emit_event(
        &self,
        event: HyperlockEvent,
        phase: TimerPhase,
        block_index: Option<u8>,
        duration_sec: u64,
    ) {
        self.event_sink
            .emit(EventPayload::new(event, phase, block_index, duration_sec));
    }

    pub fn state(&self) -> &TimerState {
        &self.state
    }

    pub fn config(&self) -> &TimerConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: TimerConfig) {
        self.config = config;
    }

    pub fn lock_level(&self) -> LockLevel {
        self.lock_level
    }

    pub fn set_lock_level(&mut self, lock_level: LockLevel) {
        self.lock_level = lock_level;
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn completed_focus_blocks(&self) -> u32 {
        self.completed_focus_blocks
    }

    pub fn session_focus_secs(&self) -> u64 {
        self.session_focus_secs
    }

    pub fn session_flow_secs(&self) -> u64 {
        self.session_flow_secs
    }

    pub fn break_duration_mins(&self, kind: BreakKind) -> u64 {
        match kind {
            BreakKind::Short => self.config.short_break_mins.max(1),
            BreakKind::Long => self.config.long_break_mins.max(1),
        }
    }

    pub fn next_break_kind(&self) -> BreakKind {
        let interval = self.config.long_break_interval.max(1);
        if self.completed_focus_blocks > 0 && self.completed_focus_blocks.is_multiple_of(interval) {
            BreakKind::Long
        } else {
            BreakKind::Short
        }
    }

    /// Returns true while distraction locks (hosts / window guard / DND) must stay active.
    pub fn is_lock_active(&self) -> bool {
        matches!(
            self.state,
            TimerState::Focus { .. }
                | TimerState::AwaitingDecision { .. }
                | TimerState::FlowExtension { .. }
                | TimerState::CircuitBreaker { .. }
        )
    }

    /// Returns progress in [0.0, 1.0] for the Horizon Bar GPU widget.
    pub fn progress_ratio(&self) -> f32 {
        match self.state {
            TimerState::Idle => 0.0,
            TimerState::Focus {
                remaining_secs,
                total_secs,
            } => {
                if total_secs == 0 {
                    1.0
                } else {
                    let elapsed = total_secs.saturating_sub(remaining_secs);
                    (elapsed as f32 / total_secs as f32).clamp(0.0, 1.0)
                }
            }
            TimerState::AwaitingDecision { .. } | TimerState::CircuitBreaker { .. } => 1.0,
            TimerState::FlowExtension {
                elapsed_extra_secs,
                max_extension_secs,
            } => {
                if max_extension_secs == 0 {
                    1.0
                } else {
                    (elapsed_extra_secs as f32 / max_extension_secs as f32).clamp(0.0, 1.0)
                }
            }
            TimerState::ShortBreak {
                remaining_secs,
                total_secs,
            }
            | TimerState::LongBreak {
                remaining_secs,
                total_secs,
            } => {
                if total_secs == 0 {
                    1.0
                } else {
                    let elapsed = total_secs.saturating_sub(remaining_secs);
                    (elapsed as f32 / total_secs as f32).clamp(0.0, 1.0)
                }
            }
        }
    }

    pub fn format_clock(&self, show_seconds: bool) -> String {
        match self.state {
            TimerState::Idle => {
                let total_secs = self.config.focus_duration_mins * 60;
                format_duration(total_secs, show_seconds, false)
            }
            TimerState::AwaitingDecision { .. } => format_duration(0, show_seconds, false),
            TimerState::Focus { remaining_secs, .. }
            | TimerState::ShortBreak { remaining_secs, .. }
            | TimerState::LongBreak { remaining_secs, .. } => {
                format_duration(remaining_secs, show_seconds, false)
            }
            TimerState::FlowExtension {
                elapsed_extra_secs, ..
            } => format_duration(elapsed_extra_secs, show_seconds, true),
            TimerState::CircuitBreaker {
                elapsed_overtime_secs,
            } => format_duration(elapsed_overtime_secs, show_seconds, true),
        }
    }

    pub fn handle(&mut self, command: TimerCommand) -> Option<TimerEvent> {
        match command {
            TimerCommand::Start {
                focus_mins,
                lock_level,
            } => {
                if !matches!(self.state, TimerState::Idle) {
                    return None;
                }
                let total_secs = focus_mins.saturating_mul(60);
                self.lock_level = lock_level;
                self.paused = false;
                self.focus_block_counted_this_session = false;
                self.session_focus_secs = 0;
                self.session_flow_secs = 0;
                self.break_elapsed_secs = 0;
                self.break_reset_cooldown_secs = 0;
                self.awaiting_decision_elapsed_secs = 0;
                self.state = TimerState::Focus {
                    remaining_secs: total_secs,
                    total_secs,
                };
                let block_idx = self.active_cycle_block_index();
                self.emit_event(
                    HyperlockEvent::FocusStarted,
                    TimerPhase::Focus,
                    Some(block_idx),
                    total_secs,
                );
                Some(TimerEvent::StartedFocus)
            }
            TimerCommand::StartFlow { lock_level } => {
                if !matches!(self.state, TimerState::Idle) {
                    return None;
                }
                self.lock_level = lock_level;
                self.paused = false;
                self.focus_block_counted_this_session = false;
                self.session_focus_secs = 0;
                self.session_flow_secs = 0;
                self.break_elapsed_secs = 0;
                self.break_reset_cooldown_secs = 0;
                self.awaiting_decision_elapsed_secs = 0;
                self.enter_flow_extension();
                let block_idx = self.active_cycle_block_index();
                let max_secs = self.config.max_flow_extension_mins.saturating_mul(60);
                self.emit_event(
                    HyperlockEvent::FlowEntered,
                    TimerPhase::Flow,
                    Some(block_idx),
                    max_secs,
                );
                Some(TimerEvent::EnteredFlowExtension)
            }
            TimerCommand::ExtendMinutes { extra_mins } => {
                let extra_secs = extra_mins.saturating_mul(60);
                if extra_secs == 0 {
                    return None;
                }
                match &mut self.state {
                    TimerState::Focus {
                        remaining_secs,
                        total_secs,
                    }
                    | TimerState::ShortBreak {
                        remaining_secs,
                        total_secs,
                    }
                    | TimerState::LongBreak {
                        remaining_secs,
                        total_secs,
                    } => {
                        *remaining_secs = remaining_secs.saturating_add(extra_secs);
                        *total_secs = total_secs.saturating_add(extra_secs);
                    }
                    TimerState::FlowExtension {
                        max_extension_secs, ..
                    } => {
                        *max_extension_secs = max_extension_secs.saturating_add(extra_secs);
                    }
                    TimerState::Idle
                    | TimerState::AwaitingDecision { .. }
                    | TimerState::CircuitBreaker { .. } => {}
                }
                None
            }
            TimerCommand::Pause => {
                if matches!(
                    self.state,
                    TimerState::Focus { .. }
                        | TimerState::FlowExtension { .. }
                        | TimerState::ShortBreak { .. }
                        | TimerState::LongBreak { .. }
                ) {
                    self.paused = true;
                }
                None
            }
            TimerCommand::Resume => {
                self.paused = false;
                None
            }
            TimerCommand::ContinueFlow => match self.state {
                TimerState::AwaitingDecision { .. } => {
                    self.paused = false;
                    self.awaiting_decision_elapsed_secs = 0;
                    self.enter_flow_extension();
                    let block_idx = self.active_cycle_block_index();
                    let max_secs = self.config.max_flow_extension_mins.saturating_mul(60);
                    self.emit_event(
                        HyperlockEvent::FlowEntered,
                        TimerPhase::Flow,
                        Some(block_idx),
                        max_secs,
                    );
                    Some(TimerEvent::EnteredFlowExtension)
                }
                _ => None,
            },
            TimerCommand::FinishToBreak => match self.state {
                TimerState::AwaitingDecision { next_break } => {
                    self.paused = false;
                    self.awaiting_decision_elapsed_secs = 0;
                    self.enter_break(next_break);
                    let block_idx = self.active_cycle_block_index();
                    let duration_sec = self.break_duration_mins(next_break).saturating_mul(60);
                    self.emit_event(
                        HyperlockEvent::BreakStarted,
                        phase_for_break(next_break),
                        Some(block_idx),
                        duration_sec,
                    );
                    Some(TimerEvent::EnteredBreak(next_break))
                }
                TimerState::FlowExtension { .. } | TimerState::CircuitBreaker { .. } => {
                    self.paused = false;
                    self.awaiting_decision_elapsed_secs = 0;
                    if !self.focus_block_counted_this_session {
                        self.completed_focus_blocks = self.completed_focus_blocks.saturating_add(1);
                        self.focus_block_counted_this_session = true;
                    }
                    let next_break = self.next_break_kind();
                    self.enter_break(next_break);
                    let block_idx = self.active_cycle_block_index();
                    let duration_sec = self.break_duration_mins(next_break).saturating_mul(60);
                    self.emit_event(
                        HyperlockEvent::BreakStarted,
                        phase_for_break(next_break),
                        Some(block_idx),
                        duration_sec,
                    );
                    Some(TimerEvent::EnteredBreak(next_break))
                }
                _ => None,
            },
            TimerCommand::SkipBreak => match self.state {
                TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => {
                    let block_idx = self.active_cycle_block_index();
                    let elapsed = self
                        .session_focus_secs
                        .saturating_add(self.session_flow_secs);
                    self.paused = false;
                    self.focus_block_counted_this_session = false;
                    self.break_elapsed_secs = 0;
                    self.break_reset_cooldown_secs = 0;
                    self.awaiting_decision_elapsed_secs = 0;
                    self.state = TimerState::Idle;
                    self.emit_event(
                        HyperlockEvent::SessionStopped,
                        TimerPhase::Idle,
                        Some(block_idx),
                        elapsed,
                    );
                    Some(TimerEvent::ReturnedToIdle)
                }
                _ => None,
            },
            TimerCommand::Stop => {
                if matches!(self.state, TimerState::Idle) {
                    return None;
                }
                let block_idx = self.active_cycle_block_index();
                let elapsed = self
                    .session_focus_secs
                    .saturating_add(self.session_flow_secs);
                self.paused = false;
                self.focus_block_counted_this_session = false;
                self.break_elapsed_secs = 0;
                self.break_reset_cooldown_secs = 0;
                self.awaiting_decision_elapsed_secs = 0;
                self.state = TimerState::Idle;
                self.emit_event(
                    HyperlockEvent::SessionStopped,
                    TimerPhase::Idle,
                    Some(block_idx),
                    elapsed,
                );
                Some(TimerEvent::ReturnedToIdle)
            }
            TimerCommand::Tick { idle_duration_ms } => {
                if self.paused {
                    return None;
                }
                self.on_tick(idle_duration_ms)
            }
        }
    }

    fn on_tick(&mut self, idle_duration_ms: Option<u64>) -> Option<TimerEvent> {
        match self.state {
            TimerState::Idle => None,
            TimerState::AwaitingDecision { .. } => {
                self.awaiting_decision_elapsed_secs =
                    self.awaiting_decision_elapsed_secs.saturating_add(1);
                let has_recent_activity = matches!(
                    idle_duration_ms,
                    Some(ms) if ms < AWAITING_DECISION_ACTIVE_INPUT_MS
                );
                if self.config.end_of_focus == EndOfFocusMode::AskInPill
                    && self.awaiting_decision_elapsed_secs >= AWAITING_DECISION_AUTO_FLOW_SECS
                    && has_recent_activity
                {
                    self.awaiting_decision_elapsed_secs = 0;
                    self.enter_flow_extension();
                    let block_idx = self.active_cycle_block_index();
                    let max_secs = self.config.max_flow_extension_mins.saturating_mul(60);
                    self.emit_event(
                        HyperlockEvent::FlowEntered,
                        TimerPhase::Flow,
                        Some(block_idx),
                        max_secs,
                    );
                    Some(TimerEvent::EnteredFlowExtension)
                } else {
                    None
                }
            }
            TimerState::Focus {
                remaining_secs,
                total_secs,
            } => {
                if remaining_secs > 0 {
                    self.session_focus_secs = self.session_focus_secs.saturating_add(1);
                }
                let next_remaining = remaining_secs.saturating_sub(1);
                if next_remaining == 0 {
                    self.completed_focus_blocks = self.completed_focus_blocks.saturating_add(1);
                    self.focus_block_counted_this_session = true;
                    let next_break = self.next_break_kind();
                    let block_idx = self.active_cycle_block_index();
                    self.paused = false;
                    self.awaiting_decision_elapsed_secs = 0;
                    self.emit_event(
                        HyperlockEvent::SessionCompleted,
                        TimerPhase::Focus,
                        Some(block_idx),
                        total_secs,
                    );
                    match self.config.end_of_focus {
                        EndOfFocusMode::AskInPill => {
                            self.state = TimerState::AwaitingDecision { next_break };
                        }
                        EndOfFocusMode::AutoBreak => {
                            self.enter_break(next_break);
                            let break_secs =
                                self.break_duration_mins(next_break).saturating_mul(60);
                            self.emit_event(
                                HyperlockEvent::BreakStarted,
                                phase_for_break(next_break),
                                Some(block_idx),
                                break_secs,
                            );
                        }
                        EndOfFocusMode::AutoFlow => {
                            self.enter_flow_extension();
                            let max_secs = self.config.max_flow_extension_mins.saturating_mul(60);
                            self.emit_event(
                                HyperlockEvent::FlowEntered,
                                TimerPhase::Flow,
                                Some(block_idx),
                                max_secs,
                            );
                        }
                    }
                    Some(TimerEvent::FocusCompleted { next_break })
                } else {
                    self.state = TimerState::Focus {
                        remaining_secs: next_remaining,
                        total_secs,
                    };
                    None
                }
            }
            TimerState::FlowExtension {
                elapsed_extra_secs,
                max_extension_secs,
            } => {
                self.session_flow_secs = self.session_flow_secs.saturating_add(1);
                let next_elapsed = elapsed_extra_secs.saturating_add(1);
                if next_elapsed >= max_extension_secs {
                    self.state = TimerState::CircuitBreaker {
                        elapsed_overtime_secs: 0,
                    };
                    Some(TimerEvent::CircuitBreakerReached)
                } else {
                    self.state = TimerState::FlowExtension {
                        elapsed_extra_secs: next_elapsed,
                        max_extension_secs,
                    };
                    None
                }
            }
            TimerState::CircuitBreaker {
                elapsed_overtime_secs,
            } => {
                self.state = TimerState::CircuitBreaker {
                    elapsed_overtime_secs: elapsed_overtime_secs.saturating_add(1),
                };
                None
            }
            TimerState::ShortBreak {
                remaining_secs,
                total_secs,
            } => self.tick_break(false, remaining_secs, total_secs, idle_duration_ms),
            TimerState::LongBreak {
                remaining_secs,
                total_secs,
            } => self.tick_break(true, remaining_secs, total_secs, idle_duration_ms),
        }
    }

    fn tick_break(
        &mut self,
        is_long: bool,
        remaining_secs: u64,
        total_secs: u64,
        idle_duration_ms: Option<u64>,
    ) -> Option<TimerEvent> {
        self.break_elapsed_secs = self.break_elapsed_secs.saturating_add(1);
        let break_phase = if is_long {
            TimerPhase::LongBreak
        } else {
            TimerPhase::ShortBreak
        };

        if self.config.strict_break_mode
            && self.break_elapsed_secs > self.config.strict_break_grace_secs
        {
            if self.break_reset_cooldown_secs > 0 {
                self.break_reset_cooldown_secs = self.break_reset_cooldown_secs.saturating_sub(1);
            } else if matches!(idle_duration_ms, Some(ms) if ms < STRICT_BREAK_IDLE_THRESHOLD_MS) {
                self.break_reset_cooldown_secs = STRICT_BREAK_RESET_COOLDOWN_SECS;
                self.state = if is_long {
                    TimerState::LongBreak {
                        remaining_secs: total_secs,
                        total_secs,
                    }
                } else {
                    TimerState::ShortBreak {
                        remaining_secs: total_secs,
                        total_secs,
                    }
                };
                let block_idx = self.active_cycle_block_index();
                self.emit_event(
                    HyperlockEvent::StrictBreakReset,
                    break_phase,
                    Some(block_idx),
                    total_secs,
                );
                return Some(TimerEvent::StrictBreakReset);
            }
        }

        let next_remaining = remaining_secs.saturating_sub(1);
        if next_remaining == 0 {
            let block_idx = self.active_cycle_block_index();
            self.focus_block_counted_this_session = false;
            self.break_elapsed_secs = 0;
            self.break_reset_cooldown_secs = 0;
            self.state = TimerState::Idle;
            self.emit_event(
                HyperlockEvent::SessionCompleted,
                break_phase,
                Some(block_idx),
                total_secs,
            );
            Some(TimerEvent::BreakCompleted)
        } else {
            self.state = if is_long {
                TimerState::LongBreak {
                    remaining_secs: next_remaining,
                    total_secs,
                }
            } else {
                TimerState::ShortBreak {
                    remaining_secs: next_remaining,
                    total_secs,
                }
            };
            None
        }
    }

    fn enter_flow_extension(&mut self) {
        let max_extension_secs = self.config.max_flow_extension_mins.saturating_mul(60);
        self.state = TimerState::FlowExtension {
            elapsed_extra_secs: 0,
            max_extension_secs,
        };
    }

    fn enter_break(&mut self, kind: BreakKind) {
        self.break_elapsed_secs = 0;
        self.break_reset_cooldown_secs = 0;
        let mins = self.break_duration_mins(kind);
        let total_secs = mins.saturating_mul(60);
        self.state = match kind {
            BreakKind::Short => TimerState::ShortBreak {
                remaining_secs: total_secs,
                total_secs,
            },
            BreakKind::Long => TimerState::LongBreak {
                remaining_secs: total_secs,
                total_secs,
            },
        };
    }
}

const fn phase_for_break(kind: BreakKind) -> TimerPhase {
    match kind {
        BreakKind::Short => TimerPhase::ShortBreak,
        BreakKind::Long => TimerPhase::LongBreak,
    }
}

fn format_duration(secs: u64, show_seconds: bool, plus_prefix: bool) -> String {
    let prefix = if plus_prefix { "+" } else { "" };
    if show_seconds {
        let mins = secs / 60;
        let rem_secs = secs % 60;
        format!("{prefix}{mins:02}:{rem_secs:02}")
    } else {
        let mins = if plus_prefix {
            secs / 60
        } else {
            secs.div_ceil(60)
        };
        format!("{prefix}{mins}m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_ticks(engine: &mut TimerEngine, count: usize) -> Option<TimerEvent> {
        let mut last = None;
        for _ in 0..count {
            if let Some(ev) = engine.handle(TimerCommand::Tick {
                idle_duration_ms: None,
            }) {
                last = Some(ev);
            }
        }
        last
    }

    #[test]
    fn end_of_focus_three_behaviors_at_zero() {
        // 1. AskInPill (default): keeps locks active, emits FocusCompleted, enters AwaitingDecision
        let ask_cfg = TimerConfig {
            focus_duration_mins: 1,
            short_break_mins: 5,
            long_break_mins: 20,
            max_flow_extension_mins: 10,
            end_of_focus: EndOfFocusMode::AskInPill,
            ..TimerConfig::default()
        };
        let mut ask_engine = TimerEngine::new(ask_cfg, LockLevel::Level2);
        ask_engine.handle(TimerCommand::Start {
            focus_mins: 1,
            lock_level: LockLevel::Level2,
        });
        for _ in 0..59 {
            assert_eq!(
                ask_engine.handle(TimerCommand::Tick {
                    idle_duration_ms: None
                }),
                None
            );
        }
        let ev = ask_engine.handle(TimerCommand::Tick {
            idle_duration_ms: None,
        });
        assert_eq!(
            ev,
            Some(TimerEvent::FocusCompleted {
                next_break: BreakKind::Short
            })
        );
        assert!(ask_engine.is_lock_active());
        assert_eq!(
            ask_engine.state(),
            &TimerState::AwaitingDecision {
                next_break: BreakKind::Short
            }
        );

        // 2. AutoBreak: releases locks immediately and starts ShortBreak
        let break_cfg = TimerConfig {
            end_of_focus: EndOfFocusMode::AutoBreak,
            focus_duration_mins: 1,
            short_break_mins: 5,
            ..TimerConfig::default()
        };
        let mut break_engine = TimerEngine::new(break_cfg, LockLevel::Level1);
        break_engine.handle(TimerCommand::Start {
            focus_mins: 1,
            lock_level: LockLevel::Level1,
        });
        assert_eq!(
            run_ticks(&mut break_engine, 60),
            Some(TimerEvent::FocusCompleted {
                next_break: BreakKind::Short
            })
        );
        assert!(!break_engine.is_lock_active());
        assert_eq!(
            break_engine.state(),
            &TimerState::ShortBreak {
                remaining_secs: 300,
                total_secs: 300,
            }
        );

        // 3. AutoFlow: keeps locks active and enters FlowExtension
        let flow_cfg = TimerConfig {
            end_of_focus: EndOfFocusMode::AutoFlow,
            focus_duration_mins: 1,
            max_flow_extension_mins: 2,
            ..TimerConfig::default()
        };
        let mut flow_engine = TimerEngine::new(flow_cfg, LockLevel::Level3);
        flow_engine.handle(TimerCommand::Start {
            focus_mins: 1,
            lock_level: LockLevel::Level3,
        });
        assert_eq!(
            run_ticks(&mut flow_engine, 60),
            Some(TimerEvent::FocusCompleted {
                next_break: BreakKind::Short
            })
        );
        assert!(flow_engine.is_lock_active());
        assert_eq!(
            flow_engine.state(),
            &TimerState::FlowExtension {
                elapsed_extra_secs: 0,
                max_extension_secs: 120,
            }
        );
    }

    #[test]
    fn four_block_cycle_chains_short_breaks_and_long_break_correctly() {
        let cfg = TimerConfig {
            focus_duration_mins: 1,
            short_break_mins: 1,
            long_break_mins: 2,
            max_flow_extension_mins: 1,
            end_of_focus: EndOfFocusMode::AskInPill,
            ..TimerConfig::default()
        };
        let mut engine = TimerEngine::new(cfg, LockLevel::Level1);

        for block in 1..=4 {
            assert_eq!(
                engine.handle(TimerCommand::Start {
                    focus_mins: 1,
                    lock_level: LockLevel::Level1,
                }),
                Some(TimerEvent::StartedFocus)
            );
            let expected_kind = if block < 4 {
                BreakKind::Short
            } else {
                BreakKind::Long
            };
            assert_eq!(
                run_ticks(&mut engine, 60),
                Some(TimerEvent::FocusCompleted {
                    next_break: expected_kind
                })
            );
            assert_eq!(
                engine.state(),
                &TimerState::AwaitingDecision {
                    next_break: expected_kind
                }
            );
            assert!(engine.is_lock_active());

            assert_eq!(
                engine.handle(TimerCommand::FinishToBreak),
                Some(TimerEvent::EnteredBreak(expected_kind))
            );
            assert!(!engine.is_lock_active());

            let break_secs = if block < 4 { 60 } else { 120 };
            assert_eq!(
                run_ticks(&mut engine, break_secs),
                Some(TimerEvent::BreakCompleted)
            );
            assert_eq!(engine.state(), &TimerState::Idle);
        }
        assert_eq!(engine.completed_focus_blocks(), 4);
    }

    #[test]
    fn focus_to_flow_extension_to_finish_to_break_to_idle() {
        let cfg = TimerConfig {
            focus_duration_mins: 1,
            short_break_mins: 1,
            long_break_mins: 2,
            max_flow_extension_mins: 1,
            end_of_focus: EndOfFocusMode::AskInPill,
            ..TimerConfig::default()
        };
        let mut engine = TimerEngine::new(cfg, LockLevel::Level1);

        // Focus -> AwaitingDecision -> ContinueFlow -> FlowExtension -> FinishToBreak -> ShortBreak -> Idle
        engine.handle(TimerCommand::Start {
            focus_mins: 1,
            lock_level: LockLevel::Level2,
        });
        assert_eq!(
            run_ticks(&mut engine, 60),
            Some(TimerEvent::FocusCompleted {
                next_break: BreakKind::Short
            })
        );
        assert_eq!(
            engine.handle(TimerCommand::ContinueFlow),
            Some(TimerEvent::EnteredFlowExtension)
        );
        assert!(engine.is_lock_active());
        assert_eq!(run_ticks(&mut engine, 10), None);
        assert_eq!(engine.session_flow_secs(), 10);

        // Exiting FlowExtension early with FinishToBreak must enter ShortBreak (NOT Idle)
        assert_eq!(
            engine.handle(TimerCommand::FinishToBreak),
            Some(TimerEvent::EnteredBreak(BreakKind::Short))
        );
        assert!(!engine.is_lock_active());
        assert_eq!(
            engine.state(),
            &TimerState::ShortBreak {
                remaining_secs: 60,
                total_secs: 60,
            }
        );

        assert_eq!(run_ticks(&mut engine, 60), Some(TimerEvent::BreakCompleted));
        assert_eq!(engine.state(), &TimerState::Idle);

        // Also verify CircuitBreakerReached -> FinishToBreak -> ShortBreak -> SkipBreak -> Idle
        engine.handle(TimerCommand::Start {
            focus_mins: 1,
            lock_level: LockLevel::Level1,
        });
        run_ticks(&mut engine, 60);
        engine.handle(TimerCommand::ContinueFlow);
        for _ in 0..59 {
            assert_eq!(
                engine.handle(TimerCommand::Tick {
                    idle_duration_ms: None
                }),
                None
            );
        }
        assert_eq!(
            engine.handle(TimerCommand::Tick {
                idle_duration_ms: None
            }),
            Some(TimerEvent::CircuitBreakerReached)
        );
        assert!(engine.is_lock_active());
        assert_eq!(
            engine.handle(TimerCommand::FinishToBreak),
            Some(TimerEvent::EnteredBreak(BreakKind::Short))
        );
        assert!(!engine.is_lock_active());
        assert_eq!(
            engine.handle(TimerCommand::SkipBreak),
            Some(TimerEvent::ReturnedToIdle)
        );
        assert_eq!(engine.state(), &TimerState::Idle);
    }

    #[test]
    fn strict_break_respects_grace_resets_after_grace_and_allows_skip_break() {
        let cfg = TimerConfig {
            focus_duration_mins: 1,
            short_break_mins: 1,
            long_break_mins: 2,
            max_flow_extension_mins: 5,
            end_of_focus: EndOfFocusMode::AutoBreak,
            strict_break_mode: true,
            strict_break_grace_secs: 15,
            long_break_interval: 4,
        };
        let mut engine = TimerEngine::new(cfg, LockLevel::Level1);
        engine.handle(TimerCommand::Start {
            focus_mins: 1,
            lock_level: LockLevel::Level1,
        });
        assert_eq!(
            run_ticks(&mut engine, 60),
            Some(TimerEvent::FocusCompleted {
                next_break: BreakKind::Short
            })
        );

        // (a) Activity within the first 15s of grace must NOT reset the break.
        for sec in 1..=15 {
            assert_eq!(
                engine.handle(TimerCommand::Tick {
                    idle_duration_ms: Some(50),
                }),
                None
            );
            assert_eq!(
                engine.state(),
                &TimerState::ShortBreak {
                    remaining_secs: 60 - sec,
                    total_secs: 60,
                }
            );
        }

        // (b) Activity after grace period DOES reset to total_secs and emits StrictBreakReset.
        assert_eq!(
            engine.handle(TimerCommand::Tick {
                idle_duration_ms: Some(120),
            }),
            Some(TimerEvent::StrictBreakReset)
        );
        assert_eq!(
            engine.state(),
            &TimerState::ShortBreak {
                remaining_secs: 60,
                total_secs: 60,
            }
        );

        // Cooldown (5s) prevents immediate re-reset on consecutive ticks while user steps away.
        for cooldown_step in 1..=5 {
            assert_eq!(
                engine.handle(TimerCommand::Tick {
                    idle_duration_ms: Some(200),
                }),
                None
            );
            assert_eq!(
                engine.state(),
                &TimerState::ShortBreak {
                    remaining_secs: 60 - cooldown_step,
                    total_secs: 60,
                }
            );
        }

        // Once cooldown expires, fresh input resets again.
        assert_eq!(
            engine.handle(TimerCommand::Tick {
                idle_duration_ms: Some(300),
            }),
            Some(TimerEvent::StrictBreakReset)
        );

        // (c) SkipBreak always escapes immediately to Idle even right after StrictBreakReset.
        assert_eq!(
            engine.handle(TimerCommand::SkipBreak),
            Some(TimerEvent::ReturnedToIdle)
        );
        assert_eq!(engine.state(), &TimerState::Idle);
    }

    #[test]
    fn pause_prevents_ticks_until_resumed_and_clock_formatting() {
        let mut engine = TimerEngine::new(TimerConfig::default(), LockLevel::Level1);
        engine.handle(TimerCommand::Start {
            focus_mins: 25,
            lock_level: LockLevel::Level1,
        });
        assert_eq!(engine.format_clock(false), "25m");
        assert_eq!(engine.format_clock(true), "25:00");

        engine.handle(TimerCommand::Pause);
        assert!(engine.is_paused());
        engine.handle(TimerCommand::Tick {
            idle_duration_ms: None,
        });
        assert_eq!(
            engine.state(),
            &TimerState::Focus {
                remaining_secs: 25 * 60,
                total_secs: 25 * 60,
            }
        );

        engine.handle(TimerCommand::Resume);
        assert!(!engine.is_paused());
        engine.handle(TimerCommand::Tick {
            idle_duration_ms: None,
        });
        assert_eq!(
            engine.state(),
            &TimerState::Focus {
                remaining_secs: 25 * 60 - 1,
                total_secs: 25 * 60,
            }
        );
        assert_eq!(engine.format_clock(true), "24:59");
        assert_eq!(engine.format_clock(false), "25m");
    }

    #[test]
    fn start_flow_and_extend_minutes_work_on_the_fly() {
        let mut engine = TimerEngine::new(TimerConfig::default(), LockLevel::Level1);
        assert_eq!(
            engine.handle(TimerCommand::StartFlow {
                lock_level: LockLevel::Level2,
            }),
            Some(TimerEvent::EnteredFlowExtension)
        );
        assert!(engine.is_lock_active());
        assert_eq!(
            engine.state(),
            &TimerState::FlowExtension {
                elapsed_extra_secs: 0,
                max_extension_secs: 60 * 60,
            }
        );

        engine.handle(TimerCommand::ExtendMinutes { extra_mins: 5 });
        assert_eq!(
            engine.state(),
            &TimerState::FlowExtension {
                elapsed_extra_secs: 0,
                max_extension_secs: 65 * 60,
            }
        );

        // Standalone StartFlow exiting via FinishToBreak gets ShortBreak (not LongBreak on block 0!)
        assert_eq!(
            engine.handle(TimerCommand::FinishToBreak),
            Some(TimerEvent::EnteredBreak(BreakKind::Short))
        );
        assert_eq!(
            engine.state(),
            &TimerState::ShortBreak {
                remaining_secs: 10 * 60,
                total_secs: 10 * 60,
            }
        );

        engine.handle(TimerCommand::Stop);
        engine.handle(TimerCommand::Start {
            focus_mins: 5,
            lock_level: LockLevel::Level1,
        });
        engine.handle(TimerCommand::ExtendMinutes { extra_mins: 5 });
        assert_eq!(
            engine.state(),
            &TimerState::Focus {
                remaining_secs: 10 * 60,
                total_secs: 10 * 60,
            }
        );
        assert_eq!(LockLevel::try_from(1).ok(), Some(LockLevel::Level1));
        assert_eq!(LockLevel::try_from(2).ok(), Some(LockLevel::Level2));
        assert_eq!(LockLevel::try_from(3).ok(), Some(LockLevel::Level3));
        assert!(LockLevel::try_from(0).is_err());
    }

    #[test]
    fn awaiting_decision_auto_enters_flow_after_three_minutes_with_activity() {
        let cfg = TimerConfig {
            focus_duration_mins: 1,
            end_of_focus: EndOfFocusMode::AskInPill,
            max_flow_extension_mins: 30,
            ..TimerConfig::default()
        };
        let mut engine = TimerEngine::new(cfg, LockLevel::Level1);
        engine.handle(TimerCommand::Start {
            focus_mins: 1,
            lock_level: LockLevel::Level1,
        });

        for _ in 0..59 {
            assert_eq!(
                engine.handle(TimerCommand::Tick {
                    idle_duration_ms: Some(100),
                }),
                None
            );
        }
        assert_eq!(
            engine.handle(TimerCommand::Tick {
                idle_duration_ms: Some(100),
            }),
            Some(TimerEvent::FocusCompleted {
                next_break: BreakKind::Short,
            })
        );
        assert!(matches!(
            engine.state(),
            TimerState::AwaitingDecision { .. }
        ));

        // Before 180s even with mouse activity -> stay in AwaitingDecision.
        for _ in 0..179 {
            assert_eq!(
                engine.handle(TimerCommand::Tick {
                    idle_duration_ms: Some(250),
                }),
                None
            );
        }
        assert!(matches!(
            engine.state(),
            TimerState::AwaitingDecision { .. }
        ));

        // At >=180s while user is AFK (idle >= 15s) -> stay waiting.
        assert_eq!(
            engine.handle(TimerCommand::Tick {
                idle_duration_ms: Some(20_000),
            }),
            None
        );
        assert!(matches!(
            engine.state(),
            TimerState::AwaitingDecision { .. }
        ));

        // Once mouse/keyboard activity resumes (< 15s) -> auto-enter FlowExtension!
        assert_eq!(
            engine.handle(TimerCommand::Tick {
                idle_duration_ms: Some(500),
            }),
            Some(TimerEvent::EnteredFlowExtension)
        );
        assert!(matches!(engine.state(), TimerState::FlowExtension { .. }));
    }

    #[derive(Default)]
    struct MockEventSink {
        events: std::sync::Mutex<Vec<EventPayload>>,
    }

    impl MockEventSink {
        fn snapshot(&self) -> Vec<EventPayload> {
            self.events.lock().map(|g| g.clone()).unwrap_or_default()
        }

        fn clear(&self) {
            if let Ok(mut g) = self.events.lock() {
                g.clear();
            }
        }
    }

    impl EventSink for MockEventSink {
        fn emit(&self, payload: EventPayload) {
            if let Ok(mut g) = self.events.lock() {
                g.push(payload);
            }
        }
    }

    #[test]
    fn timer_engine_emits_events_across_lifecycle_transitions() {
        let sink = Arc::new(MockEventSink::default());
        let cfg = TimerConfig {
            focus_duration_mins: 1,
            short_break_mins: 1,
            long_break_mins: 2,
            max_flow_extension_mins: 5,
            end_of_focus: EndOfFocusMode::AskInPill,
            strict_break_mode: true,
            strict_break_grace_secs: 2,
            long_break_interval: 4,
        };
        let mut engine = TimerEngine::new(cfg, LockLevel::Level1).with_event_sink(sink.clone());

        engine.handle(TimerCommand::Start {
            focus_mins: 1,
            lock_level: LockLevel::Level1,
        });
        for _ in 0..60 {
            engine.handle(TimerCommand::Tick {
                idle_duration_ms: None,
            });
        }
        engine.handle(TimerCommand::ContinueFlow);
        engine.handle(TimerCommand::FinishToBreak);

        // Advance past strict break grace (2s) with idle -> active input triggers strict_break_reset
        for _ in 0..2 {
            engine.handle(TimerCommand::Tick {
                idle_duration_ms: Some(5_000),
            });
        }
        engine.handle(TimerCommand::Tick {
            idle_duration_ms: Some(100),
        });
        engine.handle(TimerCommand::SkipBreak);

        let recorded = sink.snapshot();
        let names: Vec<HyperlockEvent> = recorded.iter().map(|e| e.event).collect();
        assert_eq!(
            names,
            vec![
                HyperlockEvent::FocusStarted,
                HyperlockEvent::SessionCompleted,
                HyperlockEvent::FlowEntered,
                HyperlockEvent::BreakStarted,
                HyperlockEvent::StrictBreakReset,
                HyperlockEvent::SessionStopped,
            ]
        );
        assert_eq!(recorded[0].phase, TimerPhase::Focus);
        assert_eq!(recorded[0].block_index, Some(1));
        assert_eq!(recorded[0].duration_sec, 60);
        assert_eq!(recorded[1].phase, TimerPhase::Focus);
        assert_eq!(recorded[1].block_index, Some(1));
        assert_eq!(recorded[2].phase, TimerPhase::Flow);
        assert_eq!(recorded[3].phase, TimerPhase::ShortBreak);
        assert_eq!(recorded[4].phase, TimerPhase::ShortBreak);
        assert_eq!(recorded[5].phase, TimerPhase::Idle);

        // Also check AutoBreak + BreakCompleted sequence on block 2
        sink.clear();
        let mut auto_cfg = engine.config().clone();
        auto_cfg.end_of_focus = EndOfFocusMode::AutoBreak;
        auto_cfg.strict_break_mode = false;
        engine.update_config(auto_cfg);

        engine.handle(TimerCommand::Start {
            focus_mins: 1,
            lock_level: LockLevel::Level2,
        });
        for _ in 0..60 {
            engine.handle(TimerCommand::Tick {
                idle_duration_ms: None,
            });
        }
        for _ in 0..60 {
            engine.handle(TimerCommand::Tick {
                idle_duration_ms: None,
            });
        }

        let auto_recorded = sink.snapshot();
        let auto_names: Vec<HyperlockEvent> = auto_recorded.iter().map(|e| e.event).collect();
        assert_eq!(
            auto_names,
            vec![
                HyperlockEvent::FocusStarted,
                HyperlockEvent::SessionCompleted,
                HyperlockEvent::BreakStarted,
                HyperlockEvent::SessionCompleted,
            ]
        );
        assert_eq!(auto_recorded[0].block_index, Some(2));
        assert_eq!(auto_recorded[3].phase, TimerPhase::ShortBreak);
    }
}
