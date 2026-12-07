pub mod blocker;
pub mod blocking;
pub mod braindump;
pub mod events;
pub mod presets;
pub mod timer;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use blocker::{
    generate_challenge, verify_challenge, BlockDecision, BlockRule, BlockerEngine, RuleKind,
    RuleMode, CHALLENGE_LEN, L1_WAIT_SECS, L3_WAIT_SECS,
};
pub use blocking::{
    add_manual_target_to_rule, add_rule_exception_app, add_rule_exception_domain,
    attach_preset_to_rule, cancel_l3_unlock, compute_effective_block_set,
    compute_persistent_block_set, compute_quota_cycle_start, detach_preset_from_rule,
    earned_budget_secs, evaluate_rule_mutation, evaluate_window_with_effective_blocks,
    expire_finished_detox_rules, find_allowlist_conflicts, find_overlapping_rules,
    normalize_app_target, normalize_domain_target, prune_expired_passes,
    prune_manual_targets_covered_by_presets, quota_reset_hour, record_completed_focus_cycle,
    remaining_budget_secs, remove_rule_exception_app, remove_rule_exception_domain,
    request_l3_unlock, resolve_rule_targets, revoke_disallowed_passes_for_break, revoke_pass,
    revoke_passes_for_focus, rollover_all_quota_states, rollover_quota_if_needed, start_pass,
    validate_exception_addition, ActivePass, EffectiveBlockSet, EvaluationContext,
    ExceptionAddCheck, GuardDecision, GuardDenyReason, PassError, PendingUnlock, QuotaSource,
    RuleMutation, RuleOverlap, RuleQuotaState, TargetAddOutcome, TargetKind, DEFAULT_FOCUS_RULE_ID,
    L2_FRICTION_WAIT_SECS, L3_COOLDOWN_SECS,
};
pub use braindump::{append_note, append_note_to_path, default_brain_dump_path};
pub use events::{
    EventPayload, EventSink, HyperlockEvent, MultiEventSink, NoopEventSink, TimerPhase,
};
pub use presets::{
    all_presets, build_rule_from_preset, find_preset, BlockingPreset, PresetCategory,
    SuggestedRuleMode,
};
pub use timer::{
    BreakKind, EndOfFocusMode, StrictBreakBehavior, TimerCommand, TimerConfig, TimerEngine,
    TimerEvent, UserPresence,
};

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("unable to resolve home directory")]
    MissingHomeDirectory,

    #[error("invalid lock level: {0} (expected 1, 2, or 3)")]
    InvalidLockLevel(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LockLevel {
    Level1 = 1, // Fricción suave (10s + motivo)
    Level2 = 2, // Cerrojo activo (reto 40 chars sin pegar)
    Level3 = 3, // Bóveda (allowlist estricta + espera 3m)
}

impl LockLevel {
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Level1 => "L1 Fricción",
            Self::Level2 => "L2 Cerrojo",
            Self::Level3 => "L3 Bóveda",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Level1 => "Pausa de 10s + motivo consciente para abrir apps bloqueadas.",
            Self::Level2 => "Reto alfanumérico de 40 caracteres sin copiar/pegar.",
            Self::Level3 => "Allowlist estricta + espera obligatoria de 3 minutos.",
        }
    }
}

impl TryFrom<u8> for LockLevel {
    type Error = CoreError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Level1),
            2 => Ok(Self::Level2),
            3 => Ok(Self::Level3),
            other => Err(CoreError::InvalidLockLevel(other)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimerState {
    Idle,
    Focus {
        remaining_secs: u64,
        total_secs: u64,
    },
    AwaitingDecision {
        next_break: BreakKind,
    },
    FlowExtension {
        elapsed_extra_secs: u64,
        max_extension_secs: u64,
    },
    CircuitBreaker {
        elapsed_overtime_secs: u64,
    },
    ShortBreak {
        remaining_secs: u64,
        total_secs: u64,
    },
    LongBreak {
        remaining_secs: u64,
        total_secs: u64,
    },
}
