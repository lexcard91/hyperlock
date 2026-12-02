use crate::{LockLevel, TimerState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimerConfig {
    pub focus_duration_mins: u64,
    pub short_break_mins: u64,
    pub long_break_mins: u64,
    pub max_flow_extension_mins: u64,
    pub auto_flow_extension: bool,
    pub long_break_interval: u32,
}

impl Default for TimerConfig {
    fn default() -> Self {
        Self {
            focus_duration_mins: 45,
            short_break_mins: 10,
            long_break_mins: 20,
            max_flow_extension_mins: 60,
            auto_flow_extension: true,
            long_break_interval: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerEvent {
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
        had_recent_valid_activity: bool,
    },
    Pause,
    Resume,
    AcknowledgeBreak,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerTransition {
    StartedFocus,
    EnteredFlowExtension,
    TriggeredCircuitBreaker,
    EnteredShortBreak,
    EnteredLongBreak,
    ReturnedToIdle,
}

#[derive(Debug, Clone)]
pub struct TimerEngine {
    config: TimerConfig,
    state: TimerState,
    lock_level: LockLevel,
    paused: bool,
    completed_focus_blocks: u32,
    session_focus_secs: u64,
    session_flow_secs: u64,
}

impl TimerEngine {
    pub fn new(config: TimerConfig, default_lock_level: LockLevel) -> Self {
        Self {
            config,
            state: TimerState::Idle,
            lock_level: default_lock_level,
            paused: false,
            completed_focus_blocks: 0,
            session_focus_secs: 0,
            session_flow_secs: 0,
        }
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

    /// Returns true while distraction locks (hosts / window guard / DND) must stay active.
    pub fn is_lock_active(&self) -> bool {
        matches!(
            self.state,
            TimerState::Focus { .. }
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
            TimerState::CircuitBreaker { .. } => 1.0,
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

    pub fn handle(&mut self, event: TimerEvent) -> Option<TimerTransition> {
        match event {
            TimerEvent::Start {
                focus_mins,
                lock_level,
            } => {
                if !matches!(self.state, TimerState::Idle) {
                    return None;
                }
                let total_secs = focus_mins.saturating_mul(60);
                self.lock_level = lock_level;
                self.paused = false;
                self.session_focus_secs = 0;
                self.session_flow_secs = 0;
                self.state = TimerState::Focus {
                    remaining_secs: total_secs,
                    total_secs,
                };
                Some(TimerTransition::StartedFocus)
            }
            TimerEvent::StartFlow { lock_level } => {
                if !matches!(self.state, TimerState::Idle) {
                    return None;
                }
                let max_extension_secs = self.config.max_flow_extension_mins.saturating_mul(60);
                self.lock_level = lock_level;
                self.paused = false;
                self.session_focus_secs = 0;
                self.session_flow_secs = 0;
                self.state = TimerState::FlowExtension {
                    elapsed_extra_secs: 0,
                    max_extension_secs,
                };
                Some(TimerTransition::EnteredFlowExtension)
            }
            TimerEvent::ExtendMinutes { extra_mins } => {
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
                    TimerState::Idle | TimerState::CircuitBreaker { .. } => {}
                }
                None
            }
            TimerEvent::Pause => {
                if !matches!(self.state, TimerState::Idle) {
                    self.paused = true;
                }
                None
            }
            TimerEvent::Resume => {
                self.paused = false;
                None
            }
            TimerEvent::Stop => {
                if matches!(self.state, TimerState::Idle) {
                    return None;
                }
                self.paused = false;
                self.state = TimerState::Idle;
                Some(TimerTransition::ReturnedToIdle)
            }
            TimerEvent::AcknowledgeBreak => match self.state {
                TimerState::CircuitBreaker { .. } => {
                    self.paused = false;
                    let total_secs = self.config.short_break_mins.saturating_mul(60);
                    self.state = TimerState::ShortBreak {
                        remaining_secs: total_secs,
                        total_secs,
                    };
                    Some(TimerTransition::EnteredShortBreak)
                }
                _ => None,
            },
            TimerEvent::Tick {
                had_recent_valid_activity,
            } => {
                if self.paused {
                    return None;
                }
                self.on_tick(had_recent_valid_activity)
            }
        }
    }

    fn on_tick(&mut self, had_recent_valid_activity: bool) -> Option<TimerTransition> {
        match self.state {
            TimerState::Idle => None,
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
                    if had_recent_valid_activity && self.config.auto_flow_extension {
                        let max_extension_secs =
                            self.config.max_flow_extension_mins.saturating_mul(60);
                        self.state = TimerState::FlowExtension {
                            elapsed_extra_secs: 0,
                            max_extension_secs,
                        };
                        Some(TimerTransition::EnteredFlowExtension)
                    } else {
                        Some(self.enter_break_after_focus())
                    }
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
                    Some(TimerTransition::TriggeredCircuitBreaker)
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
            } => {
                let next_remaining = remaining_secs.saturating_sub(1);
                if next_remaining == 0 {
                    self.state = TimerState::Idle;
                    Some(TimerTransition::ReturnedToIdle)
                } else {
                    self.state = TimerState::ShortBreak {
                        remaining_secs: next_remaining,
                        total_secs,
                    };
                    None
                }
            }
            TimerState::LongBreak {
                remaining_secs,
                total_secs,
            } => {
                let next_remaining = remaining_secs.saturating_sub(1);
                if next_remaining == 0 {
                    self.state = TimerState::Idle;
                    Some(TimerTransition::ReturnedToIdle)
                } else {
                    self.state = TimerState::LongBreak {
                        remaining_secs: next_remaining,
                        total_secs,
                    };
                    None
                }
            }
        }
    }

    fn enter_break_after_focus(&mut self) -> TimerTransition {
        let interval = self.config.long_break_interval.max(1);
        if self.completed_focus_blocks.is_multiple_of(interval) {
            let total_secs = self.config.long_break_mins.saturating_mul(60);
            self.state = TimerState::LongBreak {
                remaining_secs: total_secs,
                total_secs,
            };
            TimerTransition::EnteredLongBreak
        } else {
            let total_secs = self.config.short_break_mins.saturating_mul(60);
            self.state = TimerState::ShortBreak {
                remaining_secs: total_secs,
                total_secs,
            };
            TimerTransition::EnteredShortBreak
        }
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

    #[test]
    fn focus_to_flow_extension_to_circuit_breaker_to_short_break_to_idle() {
        let cfg = TimerConfig {
            focus_duration_mins: 1,
            short_break_mins: 1,
            long_break_mins: 2,
            max_flow_extension_mins: 1,
            auto_flow_extension: true,
            long_break_interval: 4,
        };
        let mut engine = TimerEngine::new(cfg, LockLevel::Level1);
        assert_eq!(engine.state(), &TimerState::Idle);
        assert!(!engine.is_lock_active());

        // 1. Idle + Start -> Focus (60s)
        let t = engine.handle(TimerEvent::Start {
            focus_mins: 1,
            lock_level: LockLevel::Level2,
        });
        assert_eq!(t, Some(TimerTransition::StartedFocus));
        assert_eq!(engine.lock_level(), LockLevel::Level2);
        assert!(engine.is_lock_active());
        assert_eq!(
            engine.state(),
            &TimerState::Focus {
                remaining_secs: 60,
                total_secs: 60,
            }
        );

        // 59 ticks stay in Focus
        for _ in 0..59 {
            assert_eq!(
                engine.handle(TimerEvent::Tick {
                    had_recent_valid_activity: true
                }),
                None
            );
        }
        assert_eq!(
            engine.state(),
            &TimerState::Focus {
                remaining_secs: 1,
                total_secs: 60,
            }
        );

        // 60th tick hits remaining_secs == 0 with recent activity -> FlowExtension
        let t = engine.handle(TimerEvent::Tick {
            had_recent_valid_activity: true,
        });
        assert_eq!(t, Some(TimerTransition::EnteredFlowExtension));
        assert_eq!(engine.session_focus_secs(), 60);
        assert!(engine.is_lock_active());
        assert_eq!(
            engine.state(),
            &TimerState::FlowExtension {
                elapsed_extra_secs: 0,
                max_extension_secs: 60,
            }
        );

        // 59 ticks stay in FlowExtension
        for _ in 0..59 {
            assert_eq!(
                engine.handle(TimerEvent::Tick {
                    had_recent_valid_activity: true
                }),
                None
            );
        }
        assert_eq!(
            engine.state(),
            &TimerState::FlowExtension {
                elapsed_extra_secs: 59,
                max_extension_secs: 60,
            }
        );

        // 60th tick hits max_extension_secs -> CircuitBreaker
        let t = engine.handle(TimerEvent::Tick {
            had_recent_valid_activity: true,
        });
        assert_eq!(t, Some(TimerTransition::TriggeredCircuitBreaker));
        assert_eq!(engine.session_flow_secs(), 60);
        assert!(engine.is_lock_active());
        assert_eq!(
            engine.state(),
            &TimerState::CircuitBreaker {
                elapsed_overtime_secs: 0,
            }
        );

        // Overtime increments while waiting for acknowledgement
        assert_eq!(
            engine.handle(TimerEvent::Tick {
                had_recent_valid_activity: true
            }),
            None
        );
        assert_eq!(
            engine.state(),
            &TimerState::CircuitBreaker {
                elapsed_overtime_secs: 1,
            }
        );

        // AcknowledgeBreak -> ShortBreak
        let t = engine.handle(TimerEvent::AcknowledgeBreak);
        assert_eq!(t, Some(TimerTransition::EnteredShortBreak));
        assert!(!engine.is_lock_active());
        assert_eq!(
            engine.state(),
            &TimerState::ShortBreak {
                remaining_secs: 60,
                total_secs: 60,
            }
        );

        // 60 ticks finish ShortBreak -> Idle
        for _ in 0..59 {
            assert_eq!(
                engine.handle(TimerEvent::Tick {
                    had_recent_valid_activity: false
                }),
                None
            );
        }
        assert_eq!(
            engine.handle(TimerEvent::Tick {
                had_recent_valid_activity: false
            }),
            Some(TimerTransition::ReturnedToIdle)
        );
        assert_eq!(engine.state(), &TimerState::Idle);
    }

    #[test]
    fn focus_without_activity_transitions_to_short_and_long_breaks() {
        let cfg = TimerConfig {
            focus_duration_mins: 1,
            short_break_mins: 1,
            long_break_mins: 2,
            max_flow_extension_mins: 1,
            auto_flow_extension: true,
            long_break_interval: 4,
        };
        let mut engine = TimerEngine::new(cfg, LockLevel::Level1);

        for block in 1..=4 {
            assert_eq!(
                engine.handle(TimerEvent::Start {
                    focus_mins: 1,
                    lock_level: LockLevel::Level1,
                }),
                Some(TimerTransition::StartedFocus)
            );
            for _ in 0..59 {
                assert_eq!(
                    engine.handle(TimerEvent::Tick {
                        had_recent_valid_activity: false
                    }),
                    None
                );
            }
            let transition = engine.handle(TimerEvent::Tick {
                had_recent_valid_activity: false,
            });

            if block < 4 {
                assert_eq!(transition, Some(TimerTransition::EnteredShortBreak));
                for _ in 0..60 {
                    engine.handle(TimerEvent::Tick {
                        had_recent_valid_activity: false,
                    });
                }
            } else {
                assert_eq!(transition, Some(TimerTransition::EnteredLongBreak));
                assert_eq!(
                    engine.state(),
                    &TimerState::LongBreak {
                        remaining_secs: 120,
                        total_secs: 120,
                    }
                );
                for _ in 0..120 {
                    engine.handle(TimerEvent::Tick {
                        had_recent_valid_activity: false,
                    });
                }
            }
            assert_eq!(engine.state(), &TimerState::Idle);
        }
        assert_eq!(engine.completed_focus_blocks(), 4);
    }

    #[test]
    fn pause_prevents_ticks_until_resumed_and_clock_formatting() {
        let mut engine = TimerEngine::new(TimerConfig::default(), LockLevel::Level1);
        engine.handle(TimerEvent::Start {
            focus_mins: 25,
            lock_level: LockLevel::Level1,
        });
        assert_eq!(engine.format_clock(false), "25m");
        assert_eq!(engine.format_clock(true), "25:00");

        engine.handle(TimerEvent::Pause);
        assert!(engine.is_paused());
        engine.handle(TimerEvent::Tick {
            had_recent_valid_activity: true,
        });
        assert_eq!(
            engine.state(),
            &TimerState::Focus {
                remaining_secs: 25 * 60,
                total_secs: 25 * 60,
            }
        );

        engine.handle(TimerEvent::Resume);
        assert!(!engine.is_paused());
        engine.handle(TimerEvent::Tick {
            had_recent_valid_activity: true,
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
    fn disabled_auto_flow_extension_skips_flow_and_stop_resets_to_idle() {
        let cfg = TimerConfig {
            focus_duration_mins: 1,
            short_break_mins: 5,
            long_break_mins: 15,
            max_flow_extension_mins: 60,
            auto_flow_extension: false,
            long_break_interval: 4,
        };
        let mut engine = TimerEngine::new(cfg, LockLevel::Level3);
        assert_eq!(engine.progress_ratio(), 0.0);

        engine.handle(TimerEvent::Start {
            focus_mins: 1,
            lock_level: LockLevel::Level3,
        });
        for _ in 0..30 {
            engine.handle(TimerEvent::Tick {
                had_recent_valid_activity: true,
            });
        }
        assert!((engine.progress_ratio() - 0.5).abs() < 1e-4);

        for _ in 0..29 {
            engine.handle(TimerEvent::Tick {
                had_recent_valid_activity: true,
            });
        }
        // Even with recent valid activity, auto_flow_extension=false goes directly to ShortBreak.
        let t = engine.handle(TimerEvent::Tick {
            had_recent_valid_activity: true,
        });
        assert_eq!(t, Some(TimerTransition::EnteredShortBreak));
        assert!(!engine.is_lock_active());

        // Stop cancels active break and returns to Idle.
        assert_eq!(
            engine.handle(TimerEvent::Stop),
            Some(TimerTransition::ReturnedToIdle)
        );
        assert_eq!(engine.state(), &TimerState::Idle);
        assert_eq!(LockLevel::try_from(1).ok(), Some(LockLevel::Level1));
        assert_eq!(LockLevel::try_from(2).ok(), Some(LockLevel::Level2));
        assert_eq!(LockLevel::try_from(3).ok(), Some(LockLevel::Level3));
        assert!(LockLevel::try_from(0).is_err());
    }

    #[test]
    fn start_flow_and_extend_minutes_work_on_the_fly() {
        let mut engine = TimerEngine::new(TimerConfig::default(), LockLevel::Level1);
        assert_eq!(
            engine.handle(TimerEvent::StartFlow {
                lock_level: LockLevel::Level2,
            }),
            Some(TimerTransition::EnteredFlowExtension)
        );
        assert!(engine.is_lock_active());
        assert_eq!(
            engine.state(),
            &TimerState::FlowExtension {
                elapsed_extra_secs: 0,
                max_extension_secs: 60 * 60,
            }
        );

        engine.handle(TimerEvent::ExtendMinutes { extra_mins: 5 });
        assert_eq!(
            engine.state(),
            &TimerState::FlowExtension {
                elapsed_extra_secs: 0,
                max_extension_secs: 65 * 60,
            }
        );

        engine.handle(TimerEvent::Stop);
        engine.handle(TimerEvent::Start {
            focus_mins: 5,
            lock_level: LockLevel::Level1,
        });
        engine.handle(TimerEvent::ExtendMinutes { extra_mins: 5 });
        assert_eq!(
            engine.state(),
            &TimerState::Focus {
                remaining_secs: 10 * 60,
                total_secs: 10 * 60,
            }
        );
    }
}
