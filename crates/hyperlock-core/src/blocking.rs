use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::blocker::normalize_domain;
use crate::{LockLevel, TimerState};

pub const DEFAULT_FOCUS_RULE_ID: &str = "default-focus";
pub const L2_FRICTION_WAIT_SECS: u64 = 60;
pub const L3_COOLDOWN_SECS: i64 = 86_400;

const fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QuotaSource {
    DailyFixed {
        daily_minutes: u32,
        #[serde(default)]
        reset_hour: u8,
    },
    EarnedByFocus {
        pomodoros_per_reward: u32,
        reward_minutes: u32,
        daily_cap_minutes: u32,
        #[serde(default)]
        reset_hour: u8,
    },
}

impl QuotaSource {
    pub fn normalized(self) -> Self {
        match self {
            Self::DailyFixed {
                daily_minutes,
                reset_hour,
            } => Self::DailyFixed {
                daily_minutes,
                reset_hour: reset_hour.min(23),
            },
            Self::EarnedByFocus {
                pomodoros_per_reward,
                reward_minutes,
                daily_cap_minutes,
                reset_hour,
            } => Self::EarnedByFocus {
                pomodoros_per_reward: pomodoros_per_reward.max(1),
                reward_minutes,
                daily_cap_minutes,
                reset_hour: reset_hour.min(23),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RuleMode {
    DuringFocus,
    Always,
    Detox {
        ends_at_utc: i64,
    },
    Quota {
        source: QuotaSource,
        pass_duration_minutes: u32,
        #[serde(default)]
        allow_during_breaks: bool,
    },
}

impl RuleMode {
    pub fn normalized(self) -> Self {
        match self {
            Self::Quota {
                source,
                pass_duration_minutes,
                allow_during_breaks,
            } => Self::Quota {
                source: source.normalized(),
                pass_duration_minutes: pass_duration_minutes.max(1),
                allow_during_breaks,
            },
            other => other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingUnlock {
    pub requested_at_utc: i64,
    pub unlocks_at_utc: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockRule {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub mode: RuleMode,
    pub lock_level: LockLevel,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub domains: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preset_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded_domains: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded_apps: Vec<String>,
    #[serde(default)]
    pub pending_unlock: Option<PendingUnlock>,
}

impl BlockRule {
    pub fn normalized(mut self) -> Self {
        self.id = self.id.trim().to_string();
        if self.id.is_empty() {
            self.id = DEFAULT_FOCUS_RULE_ID.to_string();
        }
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            self.name = "Focus".to_string();
        }
        self.mode = self.mode.normalized();

        let mut domain_set = BTreeSet::new();
        for raw in &self.domains {
            if let Some(norm) = normalize_domain_target(raw) {
                domain_set.insert(norm);
            }
        }
        self.domains = domain_set.into_iter().collect();

        let mut app_set = BTreeSet::new();
        for raw in &self.apps {
            if let Some(norm) = normalize_app_target(raw) {
                app_set.insert(norm);
            }
        }
        self.apps = app_set.into_iter().collect();

        let mut preset_set = BTreeSet::new();
        for raw in &self.preset_ids {
            let norm = raw.trim().to_ascii_lowercase();
            if !norm.is_empty() {
                preset_set.insert(norm);
            }
        }
        self.preset_ids = preset_set.into_iter().collect();

        let mut excluded_domain_set = BTreeSet::new();
        for raw in &self.excluded_domains {
            if let Some(norm) = normalize_domain_target(raw) {
                excluded_domain_set.insert(norm);
            }
        }
        self.excluded_domains = excluded_domain_set.into_iter().collect();

        let mut excluded_app_set = BTreeSet::new();
        for raw in &self.excluded_apps {
            if let Some(norm) = normalize_app_target(raw) {
                excluded_app_set.insert(norm);
            }
        }
        self.excluded_apps = excluded_app_set.into_iter().collect();

        self
    }
}

pub fn normalize_domain_target(raw: &str) -> Option<String> {
    normalize_domain(raw)
}

pub fn normalize_app_target(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_lowercase();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivePass {
    pub rule_id: String,
    pub started_at_utc: i64,
    pub expires_at_utc: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EffectiveBlockSet {
    pub domains: BTreeSet<String>,
    pub apps: BTreeSet<String>,
}

impl EffectiveBlockSet {
    pub fn is_empty(&self) -> bool {
        self.domains.is_empty() && self.apps.is_empty()
    }

    pub fn domains_vec(&self) -> Vec<String> {
        self.domains.iter().cloned().collect()
    }

    pub fn apps_vec(&self) -> Vec<String> {
        self.apps.iter().cloned().collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvaluationContext {
    pub is_focus_active: bool,
    pub is_break_active: bool,
    pub is_idle: bool,
    pub now_utc: i64,
}

impl EvaluationContext {
    pub fn idle(now_utc: i64) -> Self {
        Self {
            is_focus_active: false,
            is_break_active: false,
            is_idle: true,
            now_utc,
        }
    }

    pub fn from_timer_state(state: &TimerState, now_utc: i64) -> Self {
        match state {
            TimerState::Idle => Self::idle(now_utc),
            TimerState::Focus { .. }
            | TimerState::AwaitingDecision { .. }
            | TimerState::FlowExtension { .. }
            | TimerState::CircuitBreaker { .. } => Self {
                is_focus_active: true,
                is_break_active: false,
                is_idle: false,
                now_utc,
            },
            TimerState::ShortBreak { .. } | TimerState::LongBreak { .. } => Self {
                is_focus_active: false,
                is_break_active: true,
                is_idle: false,
                now_utc,
            },
        }
    }
}

pub fn resolve_rule_targets(rule: &BlockRule) -> EffectiveBlockSet {
    let mut domains = BTreeSet::new();
    let mut apps = BTreeSet::new();

    for preset_id in &rule.preset_ids {
        let norm_id = preset_id.trim().to_ascii_lowercase();
        if let Some(preset) = crate::presets::find_preset(&norm_id) {
            for raw in preset.domains {
                if let Some(norm) = normalize_domain_target(raw) {
                    domains.insert(norm);
                }
            }
            for raw in preset.apps {
                if let Some(norm) = normalize_app_target(raw) {
                    apps.insert(norm);
                }
            }
        }
    }

    for raw in &rule.domains {
        if let Some(norm) = normalize_domain_target(raw) {
            domains.insert(norm);
        }
    }
    for raw in &rule.apps {
        if let Some(norm) = normalize_app_target(raw) {
            apps.insert(norm);
        }
    }

    for raw in &rule.excluded_domains {
        if let Some(norm) = normalize_domain_target(raw) {
            domains.remove(&norm);
        }
    }
    for raw in &rule.excluded_apps {
        if let Some(norm) = normalize_app_target(raw) {
            apps.remove(&norm);
        }
    }

    EffectiveBlockSet { domains, apps }
}

fn insert_rule_targets(out: &mut EffectiveBlockSet, rule: &BlockRule) {
    let resolved = resolve_rule_targets(rule);
    out.domains.extend(resolved.domains);
    out.apps.extend(resolved.apps);
}

pub fn compute_effective_block_set(
    rules: &[BlockRule],
    ctx: &EvaluationContext,
    active_passes: &[ActivePass],
) -> EffectiveBlockSet {
    let mut out = EffectiveBlockSet::default();

    for rule in rules {
        if !rule.enabled {
            continue;
        }
        let active = match &rule.mode {
            RuleMode::Always => true,
            RuleMode::Detox { ends_at_utc } => ctx.now_utc < *ends_at_utc,
            RuleMode::DuringFocus => ctx.is_focus_active,
            RuleMode::Quota {
                allow_during_breaks,
                ..
            } => {
                let has_valid_pass = active_passes
                    .iter()
                    .any(|p| p.rule_id == rule.id && ctx.now_utc < p.expires_at_utc);
                let suspended_by_pass = has_valid_pass
                    && !ctx.is_focus_active
                    && (ctx.is_idle || (*allow_during_breaks && ctx.is_break_active));
                !suspended_by_pass
            }
        };

        if active {
            insert_rule_targets(&mut out, rule);
        }
    }

    out
}

/// Computes the union of domains and apps that must remain enforced even when Hyperlock exits.
/// Includes enabled `Always`, non-expired `Detox`, and closed-by-default `Quota` rules; excludes `DuringFocus`.
pub fn compute_persistent_block_set(rules: &[BlockRule], now_utc: i64) -> EffectiveBlockSet {
    let mut out = EffectiveBlockSet::default();
    for rule in rules {
        if !rule.enabled {
            continue;
        }
        let persistent = match &rule.mode {
            RuleMode::Always => true,
            RuleMode::Detox { ends_at_utc } => now_utc < *ends_at_utc,
            RuleMode::Quota { .. } => true,
            RuleMode::DuringFocus => false,
        };
        if persistent {
            insert_rule_targets(&mut out, rule);
        }
    }
    out
}

pub fn expire_finished_detox_rules(rules: &mut [BlockRule], now_utc: i64) -> Vec<String> {
    let mut expired_ids = Vec::new();
    for rule in rules.iter_mut() {
        if rule.enabled {
            if let RuleMode::Detox { ends_at_utc } = rule.mode {
                if now_utc >= ends_at_utc {
                    rule.enabled = false;
                    expired_ids.push(rule.id.clone());
                }
            }
        }
    }
    expired_ids
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleMutation {
    // Hardening (always allowed)
    AddTarget,
    Enable,
    RaiseLockLevel,
    ExtendDetox { new_ends_at_utc: i64 },
    TightenQuota,
    // Weakening (protected by L1/L2/L3 ratchet)
    RemoveTarget,
    Disable,
    Delete,
    LowerLockLevel,
    ShortenDetox,
    LoosenQuota,
    BypassQuotaWhenEmpty,
}

impl RuleMutation {
    pub fn is_hardening(&self) -> bool {
        matches!(
            self,
            Self::AddTarget
                | Self::Enable
                | Self::RaiseLockLevel
                | Self::ExtendDetox { .. }
                | Self::TightenQuota
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardDenyReason {
    DuringActiveFocus,
    DetoxIrreversibleUntilExpiry { remaining_secs: i64 },
    QuotaLockedUntilReset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardDecision {
    Allowed,
    RequiresConfirmation,
    RequiresFriction { wait_secs: u64 },
    RequiresCooldown { cooldown_secs: i64 },
    CooldownPending { remaining_secs: i64 },
    Denied { reason: GuardDenyReason },
}

fn evaluate_l3_cooldown(rule: &BlockRule, now_utc: i64) -> GuardDecision {
    match rule.pending_unlock {
        Some(pending) if now_utc >= pending.unlocks_at_utc => GuardDecision::Allowed,
        Some(pending) => GuardDecision::CooldownPending {
            remaining_secs: (pending.unlocks_at_utc - now_utc).max(1),
        },
        None => GuardDecision::RequiresCooldown {
            cooldown_secs: L3_COOLDOWN_SECS,
        },
    }
}

pub fn evaluate_rule_mutation(
    rule: &BlockRule,
    mutation: &RuleMutation,
    ctx: &EvaluationContext,
    quota_remaining_secs: Option<u64>,
) -> GuardDecision {
    if mutation.is_hardening() {
        return GuardDecision::Allowed;
    }

    // Weakening mutations:
    match &rule.mode {
        RuleMode::DuringFocus => match rule.lock_level {
            LockLevel::Level1 => GuardDecision::Allowed,
            LockLevel::Level2 | LockLevel::Level3 => {
                if ctx.is_focus_active {
                    GuardDecision::Denied {
                        reason: GuardDenyReason::DuringActiveFocus,
                    }
                } else {
                    GuardDecision::Allowed
                }
            }
        },

        RuleMode::Always => match rule.lock_level {
            LockLevel::Level1 => GuardDecision::RequiresConfirmation,
            LockLevel::Level2 => GuardDecision::RequiresFriction {
                wait_secs: L2_FRICTION_WAIT_SECS,
            },
            LockLevel::Level3 => evaluate_l3_cooldown(rule, ctx.now_utc),
        },

        RuleMode::Detox { ends_at_utc } => {
            if ctx.now_utc >= *ends_at_utc {
                return GuardDecision::Allowed;
            }
            let remaining_secs = (*ends_at_utc - ctx.now_utc).max(1);
            match rule.lock_level {
                LockLevel::Level1 => GuardDecision::RequiresConfirmation,
                LockLevel::Level2 => GuardDecision::RequiresFriction {
                    wait_secs: L2_FRICTION_WAIT_SECS,
                },
                LockLevel::Level3 => GuardDecision::Denied {
                    reason: GuardDenyReason::DetoxIrreversibleUntilExpiry { remaining_secs },
                },
            }
        }

        RuleMode::Quota { .. } => {
            let quota_exhausted = matches!(quota_remaining_secs, Some(0));
            match rule.lock_level {
                LockLevel::Level1 => GuardDecision::RequiresConfirmation,
                LockLevel::Level2 => {
                    if quota_exhausted {
                        GuardDecision::Denied {
                            reason: GuardDenyReason::QuotaLockedUntilReset,
                        }
                    } else {
                        GuardDecision::RequiresFriction {
                            wait_secs: L2_FRICTION_WAIT_SECS,
                        }
                    }
                }
                LockLevel::Level3 => {
                    if quota_exhausted {
                        GuardDecision::Denied {
                            reason: GuardDenyReason::QuotaLockedUntilReset,
                        }
                    } else {
                        evaluate_l3_cooldown(rule, ctx.now_utc)
                    }
                }
            }
        }
    }
}

pub fn request_l3_unlock(rule: &mut BlockRule, now_utc: i64) {
    rule.pending_unlock = Some(PendingUnlock {
        requested_at_utc: now_utc,
        unlocks_at_utc: now_utc.saturating_add(L3_COOLDOWN_SECS),
    });
}

pub fn cancel_l3_unlock(rule: &mut BlockRule) {
    rule.pending_unlock = None;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleQuotaState {
    pub rule_id: String,
    pub cycle_start_utc: i64,
    pub completed_focus_cycles: u32,
    pub consumed_secs: u32,
}

impl RuleQuotaState {
    pub fn new(rule_id: impl Into<String>, cycle_start_utc: i64) -> Self {
        Self {
            rule_id: rule_id.into(),
            cycle_start_utc,
            completed_focus_cycles: 0,
            consumed_secs: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PassError {
    #[error("rule not found")]
    RuleNotFound,
    #[error("rule is disabled")]
    RuleDisabled,
    #[error("rule is not a quota rule")]
    NotAQuotaRule,
    #[error("pass is already active until {expires_at_utc}")]
    AlreadyActive { expires_at_utc: i64 },
    #[error("passes cannot be started while focus is active")]
    FocusActive,
    #[error("passes are disabled during breaks for this rule")]
    BreaksDisallowed,
    #[error("daily quota balance is exhausted")]
    QuotaExhausted,
}

const SECS_PER_DAY: i64 = 86_400;
const SECS_PER_HOUR: i64 = 3_600;

/// Computes the most recent local `reset_hour:00:00` boundary converted back to Unix UTC seconds.
pub fn compute_quota_cycle_start(now_utc: i64, reset_hour: u8, utc_offset_secs: i64) -> i64 {
    let local_secs = now_utc.saturating_add(utc_offset_secs);
    let local_day_start = local_secs.div_euclid(SECS_PER_DAY) * SECS_PER_DAY;
    let reset_offset = i64::from(reset_hour.min(23)) * SECS_PER_HOUR;
    let today_reset_local = local_day_start.saturating_add(reset_offset);
    let cycle_start_local = if local_secs >= today_reset_local {
        today_reset_local
    } else {
        today_reset_local.saturating_sub(SECS_PER_DAY)
    };
    cycle_start_local.saturating_sub(utc_offset_secs)
}

/// Resets quota counters if the current local cycle differs from `state.cycle_start_utc`.
pub fn rollover_quota_if_needed(
    state: &mut RuleQuotaState,
    reset_hour: u8,
    now_utc: i64,
    utc_offset_secs: i64,
) -> bool {
    let expected = compute_quota_cycle_start(now_utc, reset_hour, utc_offset_secs);
    if state.cycle_start_utc != expected {
        state.cycle_start_utc = expected;
        state.completed_focus_cycles = 0;
        state.consumed_secs = 0;
        true
    } else {
        false
    }
}

pub fn quota_reset_hour(source: &QuotaSource) -> u8 {
    match source {
        QuotaSource::DailyFixed { reset_hour, .. }
        | QuotaSource::EarnedByFocus { reset_hour, .. } => (*reset_hour).min(23),
    }
}

/// Rolls over any existing `RuleQuotaState` entries for enabled/configured `Quota` rules.
pub fn rollover_all_quota_states(
    rules: &[BlockRule],
    states: &mut HashMap<String, RuleQuotaState>,
    now_utc: i64,
    utc_offset_secs: i64,
) -> Vec<String> {
    let mut rolled_over = Vec::new();
    for rule in rules {
        if let RuleMode::Quota { source, .. } = &rule.mode {
            let reset_hour = quota_reset_hour(source);
            if let Some(state) = states.get_mut(&rule.id) {
                if rollover_quota_if_needed(state, reset_hour, now_utc, utc_offset_secs) {
                    rolled_over.push(rule.id.clone());
                }
            }
        }
    }
    rolled_over
}

pub fn earned_budget_secs(source: &QuotaSource, state: &RuleQuotaState) -> u32 {
    match source {
        QuotaSource::DailyFixed { daily_minutes, .. } => daily_minutes.saturating_mul(60),
        QuotaSource::EarnedByFocus {
            pomodoros_per_reward,
            reward_minutes,
            daily_cap_minutes,
            ..
        } => {
            let cycles = state.completed_focus_cycles / (*pomodoros_per_reward).max(1);
            cycles
                .saturating_mul(*reward_minutes)
                .min(*daily_cap_minutes)
                .saturating_mul(60)
        }
    }
}

pub fn remaining_budget_secs(source: &QuotaSource, state: &RuleQuotaState) -> u32 {
    earned_budget_secs(source, state).saturating_sub(state.consumed_secs)
}

pub fn record_completed_focus_cycle(
    rules: &[BlockRule],
    states: &mut HashMap<String, RuleQuotaState>,
    now_utc: i64,
    utc_offset_secs: i64,
) -> Vec<String> {
    let mut updated_ids = Vec::new();
    for rule in rules {
        if !rule.enabled {
            continue;
        }
        if let RuleMode::Quota {
            source: QuotaSource::EarnedByFocus { reset_hour, .. },
            ..
        } = &rule.mode
        {
            let cycle_start = compute_quota_cycle_start(now_utc, *reset_hour, utc_offset_secs);
            let state = states
                .entry(rule.id.clone())
                .or_insert_with(|| RuleQuotaState::new(rule.id.clone(), cycle_start));
            rollover_quota_if_needed(state, *reset_hour, now_utc, utc_offset_secs);
            state.completed_focus_cycles = state.completed_focus_cycles.saturating_add(1);
            updated_ids.push(rule.id.clone());
        }
    }
    updated_ids
}

pub fn start_pass(
    rule: &BlockRule,
    state: &mut RuleQuotaState,
    active_passes: &mut Vec<ActivePass>,
    ctx: &EvaluationContext,
    utc_offset_secs: i64,
) -> Result<ActivePass, PassError> {
    if !rule.enabled {
        return Err(PassError::RuleDisabled);
    }
    let RuleMode::Quota {
        source,
        pass_duration_minutes,
        allow_during_breaks,
    } = &rule.mode
    else {
        return Err(PassError::NotAQuotaRule);
    };

    if ctx.is_focus_active {
        return Err(PassError::FocusActive);
    }
    if ctx.is_break_active && !allow_during_breaks {
        return Err(PassError::BreaksDisallowed);
    }

    if let Some(existing) = active_passes
        .iter()
        .find(|p| p.rule_id == rule.id && ctx.now_utc < p.expires_at_utc)
    {
        return Err(PassError::AlreadyActive {
            expires_at_utc: existing.expires_at_utc,
        });
    }

    // Clear any stale expired entry for the same rule before starting a fresh pass.
    active_passes.retain(|p| p.rule_id != rule.id);

    let reset_hour = quota_reset_hour(source);
    rollover_quota_if_needed(state, reset_hour, ctx.now_utc, utc_offset_secs);

    let remaining = remaining_budget_secs(source, state);
    if remaining == 0 {
        return Err(PassError::QuotaExhausted);
    }

    let requested_secs = (*pass_duration_minutes).max(1).saturating_mul(60);
    let actual_secs = requested_secs.min(remaining);
    state.consumed_secs = state.consumed_secs.saturating_add(actual_secs);

    let pass = ActivePass {
        rule_id: rule.id.clone(),
        started_at_utc: ctx.now_utc,
        expires_at_utc: ctx.now_utc.saturating_add(i64::from(actual_secs)),
    };
    active_passes.push(pass.clone());
    Ok(pass)
}

fn refund_unused_pass_secs(
    pass: &ActivePass,
    states: &mut HashMap<String, RuleQuotaState>,
    now_utc: i64,
) {
    let unused_secs = u32::try_from((pass.expires_at_utc - now_utc).max(0)).unwrap_or(u32::MAX);
    if unused_secs > 0 {
        if let Some(state) = states.get_mut(&pass.rule_id) {
            state.consumed_secs = state.consumed_secs.saturating_sub(unused_secs);
        }
    }
}

pub fn revoke_pass(
    rule_id: &str,
    active_passes: &mut Vec<ActivePass>,
    states: &mut HashMap<String, RuleQuotaState>,
    now_utc: i64,
) -> bool {
    let Some(pos) = active_passes.iter().position(|p| p.rule_id == rule_id) else {
        return false;
    };
    let pass = active_passes.remove(pos);
    refund_unused_pass_secs(&pass, states, now_utc);
    true
}

pub fn revoke_passes_for_focus(
    active_passes: &mut Vec<ActivePass>,
    states: &mut HashMap<String, RuleQuotaState>,
    now_utc: i64,
) -> Vec<String> {
    let mut revoked = Vec::with_capacity(active_passes.len());
    for pass in active_passes.drain(..) {
        refund_unused_pass_secs(&pass, states, now_utc);
        revoked.push(pass.rule_id);
    }
    revoked
}

pub fn revoke_disallowed_passes_for_break(
    rules: &[BlockRule],
    active_passes: &mut Vec<ActivePass>,
    states: &mut HashMap<String, RuleQuotaState>,
    now_utc: i64,
) -> Vec<String> {
    let mut revoked = Vec::new();
    let mut kept = Vec::with_capacity(active_passes.len());

    for pass in active_passes.drain(..) {
        let allowed_in_break = rules.iter().any(|r| {
            r.id == pass.rule_id
                && matches!(
                    r.mode,
                    RuleMode::Quota {
                        allow_during_breaks: true,
                        ..
                    }
                )
        });
        if allowed_in_break {
            kept.push(pass);
        } else {
            refund_unused_pass_secs(&pass, states, now_utc);
            revoked.push(pass.rule_id);
        }
    }

    *active_passes = kept;
    revoked
}

pub fn prune_expired_passes(active_passes: &mut Vec<ActivePass>, now_utc: i64) -> Vec<String> {
    let mut expired = Vec::new();
    active_passes.retain(|pass| {
        if now_utc >= pass.expires_at_utc {
            expired.push(pass.rule_id.clone());
            false
        } else {
            true
        }
    });
    expired
}

pub fn attach_preset_to_rule(rule: &mut BlockRule, preset_id: &str) -> bool {
    let norm = preset_id.trim().to_ascii_lowercase();
    if norm.is_empty() || crate::presets::find_preset(&norm).is_none() {
        return false;
    }
    if rule
        .preset_ids
        .iter()
        .any(|id| id.trim().eq_ignore_ascii_case(&norm))
    {
        return false;
    }
    rule.preset_ids.push(norm);
    rule.preset_ids.sort();
    true
}

pub fn detach_preset_from_rule(rule: &mut BlockRule, preset_id: &str) -> bool {
    let norm = preset_id.trim().to_ascii_lowercase();
    let before = rule.preset_ids.len();
    rule.preset_ids
        .retain(|id| !id.trim().eq_ignore_ascii_case(&norm));
    rule.preset_ids.len() != before
}

pub fn add_rule_exception_domain(rule: &mut BlockRule, domain: &str) -> bool {
    let Some(norm) = normalize_domain_target(domain) else {
        return false;
    };
    if rule
        .excluded_domains
        .iter()
        .any(|existing| normalize_domain_target(existing).as_deref() == Some(norm.as_str()))
    {
        return false;
    }
    rule.excluded_domains.push(norm);
    rule.excluded_domains.sort();
    true
}

pub fn remove_rule_exception_domain(rule: &mut BlockRule, domain: &str) -> bool {
    let Some(norm) = normalize_domain_target(domain) else {
        return false;
    };
    let before = rule.excluded_domains.len();
    rule.excluded_domains
        .retain(|existing| normalize_domain_target(existing).as_deref() != Some(norm.as_str()));
    rule.excluded_domains.len() != before
}

pub fn add_rule_exception_app(rule: &mut BlockRule, app: &str) -> bool {
    let Some(norm) = normalize_app_target(app) else {
        return false;
    };
    if rule
        .excluded_apps
        .iter()
        .any(|existing| normalize_app_target(existing).as_deref() == Some(norm.as_str()))
    {
        return false;
    }
    rule.excluded_apps.push(norm);
    rule.excluded_apps.sort();
    true
}

pub fn remove_rule_exception_app(rule: &mut BlockRule, app: &str) -> bool {
    let Some(norm) = normalize_app_target(app) else {
        return false;
    };
    let before = rule.excluded_apps.len();
    rule.excluded_apps
        .retain(|existing| normalize_app_target(existing).as_deref() != Some(norm.as_str()));
    rule.excluded_apps.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rule(
        id: &str,
        mode: RuleMode,
        lock_level: LockLevel,
        dom: &str,
        app: &str,
    ) -> BlockRule {
        BlockRule {
            id: id.to_string(),
            name: id.to_string(),
            enabled: true,
            mode,
            lock_level,
            domains: vec![dom.to_string()],
            apps: vec![app.to_string()],
            preset_ids: Vec::new(),
            excluded_domains: Vec::new(),
            excluded_apps: Vec::new(),
            pending_unlock: None,
        }
    }

    #[test]
    fn effective_set_combines_all_four_modes_across_timer_states() {
        let now = 1_700_000_000;
        let rules = vec![
            sample_rule(
                "focus",
                RuleMode::DuringFocus,
                LockLevel::Level1,
                "reddit.com",
                "steam",
            ),
            sample_rule(
                "always",
                RuleMode::Always,
                LockLevel::Level2,
                "gambling.com",
                "poker",
            ),
            sample_rule(
                "detox-live",
                RuleMode::Detox {
                    ends_at_utc: now + 3600,
                },
                LockLevel::Level3,
                "tiktok.com",
                "tiktok",
            ),
            sample_rule(
                "detox-expired",
                RuleMode::Detox {
                    ends_at_utc: now - 10,
                },
                LockLevel::Level3,
                "expired.com",
                "expired",
            ),
            sample_rule(
                "quota-idle",
                RuleMode::Quota {
                    source: QuotaSource::DailyFixed {
                        daily_minutes: 30,
                        reset_hour: 4,
                    },
                    pass_duration_minutes: 10,
                    allow_during_breaks: false,
                },
                LockLevel::Level2,
                "youtube.com",
                "youtube",
            ),
            sample_rule(
                "quota-break",
                RuleMode::Quota {
                    source: QuotaSource::EarnedByFocus {
                        pomodoros_per_reward: 2,
                        reward_minutes: 15,
                        daily_cap_minutes: 60,
                        reset_hour: 4,
                    },
                    pass_duration_minutes: 15,
                    allow_during_breaks: true,
                },
                LockLevel::Level2,
                "twitch.tv",
                "twitch",
            ),
        ];

        // Idle without passes: Always + Detox(live) + both Quotas. Excludes DuringFocus & expired Detox.
        let idle_ctx = EvaluationContext::idle(now);
        let eff_idle = compute_effective_block_set(&rules, &idle_ctx, &[]);
        assert_eq!(
            eff_idle.domains_vec(),
            vec!["gambling.com", "tiktok.com", "twitch.tv", "youtube.com"]
        );
        assert_eq!(
            eff_idle.apps_vec(),
            vec!["poker", "tiktok", "twitch", "youtube"]
        );

        // Focus: adds DuringFocus too.
        let focus_ctx = EvaluationContext {
            is_focus_active: true,
            is_break_active: false,
            is_idle: false,
            now_utc: now,
        };
        let eff_focus = compute_effective_block_set(&rules, &focus_ctx, &[]);
        assert_eq!(
            eff_focus.domains_vec(),
            vec![
                "gambling.com",
                "reddit.com",
                "tiktok.com",
                "twitch.tv",
                "youtube.com"
            ]
        );

        // FlowExtension maps to focus active as well.
        let flow_state = TimerState::FlowExtension {
            elapsed_extra_secs: 120,
            max_extension_secs: 3600,
        };
        let eff_flow = compute_effective_block_set(
            &rules,
            &EvaluationContext::from_timer_state(&flow_state, now),
            &[],
        );
        assert!(eff_flow.domains.contains("reddit.com"));

        // ShortBreak: excludes DuringFocus, keeps Always + Detox(live) + Quotas.
        let break_state = TimerState::ShortBreak {
            remaining_secs: 300,
            total_secs: 300,
        };
        let eff_break = compute_effective_block_set(
            &rules,
            &EvaluationContext::from_timer_state(&break_state, now),
            &[],
        );
        assert!(!eff_break.domains.contains("reddit.com"));
        assert!(eff_break.domains.contains("gambling.com"));
        assert!(eff_break.domains.contains("tiktok.com"));
        assert!(eff_break.domains.contains("youtube.com"));
        assert!(eff_break.domains.contains("twitch.tv"));
    }

    #[test]
    fn quota_passes_honor_idle_only_default_break_override_and_focus_precedence() {
        let now = 1_700_000_500;
        let rules = vec![
            sample_rule(
                "q-idle-only",
                RuleMode::Quota {
                    source: QuotaSource::DailyFixed {
                        daily_minutes: 20,
                        reset_hour: 0,
                    },
                    pass_duration_minutes: 10,
                    allow_during_breaks: false,
                },
                LockLevel::Level2,
                "youtube.com",
                "vlc",
            ),
            sample_rule(
                "q-break-ok",
                RuleMode::Quota {
                    source: QuotaSource::DailyFixed {
                        daily_minutes: 20,
                        reset_hour: 0,
                    },
                    pass_duration_minutes: 10,
                    allow_during_breaks: true,
                },
                LockLevel::Level2,
                "x.com",
                "discord",
            ),
        ];

        let passes = vec![
            ActivePass {
                rule_id: "q-idle-only".to_string(),
                started_at_utc: now - 60,
                expires_at_utc: now + 540,
            },
            ActivePass {
                rule_id: "q-break-ok".to_string(),
                started_at_utc: now - 60,
                expires_at_utc: now + 540,
            },
        ];

        // Idle: both active passes suspend their rules.
        let eff_idle = compute_effective_block_set(&rules, &EvaluationContext::idle(now), &passes);
        assert!(eff_idle.is_empty());

        // ShortBreak: q-idle-only stays blocked, q-break-ok is suspended.
        let break_ctx = EvaluationContext {
            is_focus_active: false,
            is_break_active: true,
            is_idle: false,
            now_utc: now,
        };
        let eff_break = compute_effective_block_set(&rules, &break_ctx, &passes);
        assert_eq!(eff_break.domains_vec(), vec!["youtube.com"]);
        assert_eq!(eff_break.apps_vec(), vec!["vlc"]);

        // Focus: absolute priority — BOTH rules block even with valid active passes!
        let focus_ctx = EvaluationContext {
            is_focus_active: true,
            is_break_active: false,
            is_idle: false,
            now_utc: now,
        };
        let eff_focus = compute_effective_block_set(&rules, &focus_ctx, &passes);
        assert_eq!(eff_focus.domains_vec(), vec!["x.com", "youtube.com"]);
        assert_eq!(eff_focus.apps_vec(), vec!["discord", "vlc"]);

        // Expired pass does NOT suspend even in Idle.
        let eff_expired =
            compute_effective_block_set(&rules, &EvaluationContext::idle(now + 600), &passes);
        assert_eq!(eff_expired.domains_vec(), vec!["x.com", "youtube.com"]);
    }

    #[test]
    fn detox_expiration_and_persistent_block_set_work_deterministically() {
        let now = 2_000_000;
        let mut rules = vec![
            sample_rule(
                "focus",
                RuleMode::DuringFocus,
                LockLevel::Level1,
                "a.com",
                "app_a",
            ),
            sample_rule(
                "always",
                RuleMode::Always,
                LockLevel::Level3,
                "b.com",
                "app_b",
            ),
            sample_rule(
                "detox-soon",
                RuleMode::Detox { ends_at_utc: now },
                LockLevel::Level3,
                "c.com",
                "app_c",
            ),
            sample_rule(
                "detox-future",
                RuleMode::Detox {
                    ends_at_utc: now + 500,
                },
                LockLevel::Level3,
                "d.com",
                "app_d",
            ),
            sample_rule(
                "quota",
                RuleMode::Quota {
                    source: QuotaSource::DailyFixed {
                        daily_minutes: 15,
                        reset_hour: 0,
                    },
                    pass_duration_minutes: 15,
                    allow_during_breaks: false,
                },
                LockLevel::Level1,
                "e.com",
                "app_e",
            ),
        ];

        // Before detox-soon hits ends_at_utc
        let before = compute_persistent_block_set(&rules, now - 1);
        assert_eq!(
            before.domains_vec(),
            vec!["b.com", "c.com", "d.com", "e.com"]
        );

        // At exact ends_at_utc, detox-soon auto-disables and persistent drops DuringFocus & detox-soon.
        let expired = expire_finished_detox_rules(&mut rules, now);
        assert_eq!(expired, vec!["detox-soon".to_string()]);
        assert!(!rules[2].enabled);

        let after = compute_persistent_block_set(&rules, now);
        assert_eq!(after.domains_vec(), vec!["b.com", "d.com", "e.com"]);
        assert_eq!(after.apps_vec(), vec!["app_b", "app_d", "app_e"]);
        assert!(!after.domains.contains("a.com"));
    }

    #[test]
    fn hardening_mutations_are_always_allowed_across_all_levels_and_modes() {
        let now = 1_000_000;
        let focus_ctx = EvaluationContext {
            is_focus_active: true,
            is_break_active: false,
            is_idle: false,
            now_utc: now,
        };
        let hardenings = [
            RuleMutation::AddTarget,
            RuleMutation::Enable,
            RuleMutation::RaiseLockLevel,
            RuleMutation::ExtendDetox {
                new_ends_at_utc: now + 99_999,
            },
            RuleMutation::TightenQuota,
        ];
        let modes = [
            RuleMode::DuringFocus,
            RuleMode::Always,
            RuleMode::Detox {
                ends_at_utc: now + 3600,
            },
            RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes: 20,
                    reset_hour: 0,
                },
                pass_duration_minutes: 10,
                allow_during_breaks: false,
            },
        ];

        for level in [LockLevel::Level1, LockLevel::Level2, LockLevel::Level3] {
            for mode in &modes {
                let rule = sample_rule("r", mode.clone(), level, "x.com", "steam");
                for m in &hardenings {
                    assert_eq!(
                        evaluate_rule_mutation(&rule, m, &focus_ctx, Some(0)),
                        GuardDecision::Allowed
                    );
                }
            }
        }
    }

    #[test]
    fn ratchet_guards_enforce_l1_l2_and_l3_detox_always_and_quota() {
        let now = 5_000_000;
        let idle_ctx = EvaluationContext::idle(now);
        let focus_ctx = EvaluationContext {
            is_focus_active: true,
            is_break_active: false,
            is_idle: false,
            now_utc: now,
        };

        // L1
        let l1_focus = sample_rule("f1", RuleMode::DuringFocus, LockLevel::Level1, "a.com", "a");
        assert_eq!(
            evaluate_rule_mutation(&l1_focus, &RuleMutation::Disable, &focus_ctx, None),
            GuardDecision::Allowed
        );
        let l1_always = sample_rule("a1", RuleMode::Always, LockLevel::Level1, "b.com", "b");
        assert_eq!(
            evaluate_rule_mutation(&l1_always, &RuleMutation::Delete, &idle_ctx, None),
            GuardDecision::RequiresConfirmation
        );

        // L2
        let l2_focus = sample_rule("f2", RuleMode::DuringFocus, LockLevel::Level2, "a.com", "a");
        assert_eq!(
            evaluate_rule_mutation(&l2_focus, &RuleMutation::RemoveTarget, &focus_ctx, None),
            GuardDecision::Denied {
                reason: GuardDenyReason::DuringActiveFocus
            }
        );
        assert_eq!(
            evaluate_rule_mutation(&l2_focus, &RuleMutation::RemoveTarget, &idle_ctx, None),
            GuardDecision::Allowed
        );
        let l2_always = sample_rule("a2", RuleMode::Always, LockLevel::Level2, "b.com", "b");
        assert_eq!(
            evaluate_rule_mutation(&l2_always, &RuleMutation::Disable, &idle_ctx, None),
            GuardDecision::RequiresFriction {
                wait_secs: L2_FRICTION_WAIT_SECS
            }
        );

        // L3 Detox irreversible until expiry, then Allowed
        let l3_detox = sample_rule(
            "d3",
            RuleMode::Detox {
                ends_at_utc: now + 7200,
            },
            LockLevel::Level3,
            "c.com",
            "c",
        );
        assert_eq!(
            evaluate_rule_mutation(&l3_detox, &RuleMutation::ShortenDetox, &idle_ctx, None),
            GuardDecision::Denied {
                reason: GuardDenyReason::DetoxIrreversibleUntilExpiry {
                    remaining_secs: 7200
                }
            }
        );
        let after_detox = EvaluationContext::idle(now + 7200);
        assert_eq!(
            evaluate_rule_mutation(&l3_detox, &RuleMutation::Delete, &after_detox, None),
            GuardDecision::Allowed
        );

        // L3 Always 24h cooldown lifecycle: requires -> pending -> allowed -> cancel
        let mut l3_always = sample_rule("a3", RuleMode::Always, LockLevel::Level3, "d.com", "d");
        assert_eq!(
            evaluate_rule_mutation(&l3_always, &RuleMutation::Delete, &idle_ctx, None),
            GuardDecision::RequiresCooldown {
                cooldown_secs: L3_COOLDOWN_SECS
            }
        );

        request_l3_unlock(&mut l3_always, now);
        assert_eq!(
            evaluate_rule_mutation(
                &l3_always,
                &RuleMutation::Disable,
                &EvaluationContext::idle(now + 3600),
                None
            ),
            GuardDecision::CooldownPending {
                remaining_secs: L3_COOLDOWN_SECS - 3600
            }
        );
        assert_eq!(
            evaluate_rule_mutation(
                &l3_always,
                &RuleMutation::Disable,
                &EvaluationContext::idle(now + L3_COOLDOWN_SECS),
                None
            ),
            GuardDecision::Allowed
        );
        cancel_l3_unlock(&mut l3_always);
        assert_eq!(
            evaluate_rule_mutation(&l3_always, &RuleMutation::Disable, &idle_ctx, None),
            GuardDecision::RequiresCooldown {
                cooldown_secs: L3_COOLDOWN_SECS
            }
        );

        // Quota locked when exhausted (0s left) vs friction/cooldown when budget remains
        let l3_quota = sample_rule(
            "q3",
            RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes: 30,
                    reset_hour: 0,
                },
                pass_duration_minutes: 10,
                allow_during_breaks: false,
            },
            LockLevel::Level3,
            "yt.com",
            "yt",
        );
        assert_eq!(
            evaluate_rule_mutation(
                &l3_quota,
                &RuleMutation::BypassQuotaWhenEmpty,
                &idle_ctx,
                Some(0)
            ),
            GuardDecision::Denied {
                reason: GuardDenyReason::QuotaLockedUntilReset
            }
        );
        assert_eq!(
            evaluate_rule_mutation(&l3_quota, &RuleMutation::LoosenQuota, &idle_ctx, Some(600)),
            GuardDecision::RequiresCooldown {
                cooldown_secs: L3_COOLDOWN_SECS
            }
        );

        let l2_quota = sample_rule(
            "q2",
            RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes: 30,
                    reset_hour: 0,
                },
                pass_duration_minutes: 10,
                allow_during_breaks: false,
            },
            LockLevel::Level2,
            "yt.com",
            "yt",
        );
        assert_eq!(
            evaluate_rule_mutation(&l2_quota, &RuleMutation::LoosenQuota, &idle_ctx, Some(0)),
            GuardDecision::Denied {
                reason: GuardDenyReason::QuotaLockedUntilReset
            }
        );
        assert_eq!(
            evaluate_rule_mutation(&l2_quota, &RuleMutation::LoosenQuota, &idle_ctx, Some(300)),
            GuardDecision::RequiresFriction {
                wait_secs: L2_FRICTION_WAIT_SECS
            }
        );
    }

    #[test]
    fn quota_cycle_start_handles_negative_and_positive_offsets_across_reset_hour() {
        // UTC-5 (-18_000s), reset_hour = 4:
        // Day 10_000 * 86_400: 03:30 local = 08:30 UTC
        let base_day = 20_000 * SECS_PER_DAY;
        let offset_utc_minus_5 = -5 * SECS_PER_HOUR;
        let local_0330_in_utc = base_day + 3 * SECS_PER_HOUR + 1800 - offset_utc_minus_5;
        let expected_prev_day_0400_utc =
            base_day - SECS_PER_DAY + 4 * SECS_PER_HOUR - offset_utc_minus_5;
        assert_eq!(
            compute_quota_cycle_start(local_0330_in_utc, 4, offset_utc_minus_5),
            expected_prev_day_0400_utc
        );

        // Exact 04:00 local = today's cycle start
        let local_0400_in_utc = base_day + 4 * SECS_PER_HOUR - offset_utc_minus_5;
        assert_eq!(
            compute_quota_cycle_start(local_0400_in_utc, 4, offset_utc_minus_5),
            local_0400_in_utc
        );

        // Positive offset UTC+2 (+7_200s), reset_hour = 22:
        // 21:30 UTC == 23:30 local -> already passed today's 22:00 local (= 20:00 UTC)
        let offset_utc_plus_2 = 2 * SECS_PER_HOUR;
        let utc_2130 = base_day + 21 * SECS_PER_HOUR + 1800;
        let expected_local_2200_utc = base_day + 22 * SECS_PER_HOUR - offset_utc_plus_2;
        assert_eq!(
            compute_quota_cycle_start(utc_2130, 22, offset_utc_plus_2),
            expected_local_2200_utc
        );
    }

    #[test]
    fn quota_rollover_and_earned_budget_cap_work_deterministically() {
        let base = 20_000 * SECS_PER_DAY;
        let offset = -5 * SECS_PER_HOUR;
        let source_fixed = QuotaSource::DailyFixed {
            daily_minutes: 30,
            reset_hour: 4,
        };
        let source_earned = QuotaSource::EarnedByFocus {
            pomodoros_per_reward: 2,
            reward_minutes: 15,
            daily_cap_minutes: 25,
            reset_hour: 4,
        };

        let rules = vec![
            sample_rule(
                "q-earned",
                RuleMode::Quota {
                    source: source_earned.clone(),
                    pass_duration_minutes: 10,
                    allow_during_breaks: false,
                },
                LockLevel::Level2,
                "youtube.com",
                "youtube",
            ),
            sample_rule(
                "q-fixed",
                RuleMode::Quota {
                    source: source_fixed.clone(),
                    pass_duration_minutes: 10,
                    allow_during_breaks: false,
                },
                LockLevel::Level1,
                "x.com",
                "x",
            ),
        ];

        let mut states = HashMap::new();
        let t1 = base + 10 * SECS_PER_HOUR;
        // 1st Pomodoro -> 1 cycle (< 2) => 0 earned mins
        assert_eq!(
            record_completed_focus_cycle(&rules, &mut states, t1, offset),
            vec!["q-earned".to_string()]
        );
        assert_eq!(earned_budget_secs(&source_earned, &states["q-earned"]), 0);
        assert_eq!(earned_budget_secs(&source_fixed, &states["q-earned"]), 1800);

        // 2nd Pomodoro -> 2 cycles => 15 earned mins (900s)
        record_completed_focus_cycle(&rules, &mut states, t1 + 60, offset);
        assert_eq!(earned_budget_secs(&source_earned, &states["q-earned"]), 900);

        // 4th Pomodoro -> would be 30 mins, capped at daily_cap_minutes = 25 (1500s)
        record_completed_focus_cycle(&rules, &mut states, t1 + 120, offset);
        record_completed_focus_cycle(&rules, &mut states, t1 + 180, offset);
        assert_eq!(
            earned_budget_secs(&source_earned, &states["q-earned"]),
            1500
        );
        states.get_mut("q-earned").expect("exists").consumed_secs = 600;
        assert_eq!(
            remaining_budget_secs(&source_earned, &states["q-earned"]),
            900
        );

        // Same cycle check: no rollover
        assert!(!rollover_quota_if_needed(
            states.get_mut("q-earned").expect("exists"),
            4,
            t1 + 3600,
            offset
        ));

        // Cross local reset_hour next day -> resets completed_focus_cycles and consumed_secs
        let next_day_after_reset = t1 + SECS_PER_DAY;
        assert!(rollover_quota_if_needed(
            states.get_mut("q-earned").expect("exists"),
            4,
            next_day_after_reset,
            offset
        ));
        assert_eq!(states["q-earned"].completed_focus_cycles, 0);
        assert_eq!(states["q-earned"].consumed_secs, 0);
    }

    #[test]
    fn start_pass_clamps_duration_enforces_state_guards_and_refunds_on_revoke() {
        let now = 20_000 * SECS_PER_DAY + 12 * SECS_PER_HOUR;
        let offset = 0;
        let cycle = compute_quota_cycle_start(now, 0, offset);

        let rule_idle_only = sample_rule(
            "q-idle",
            RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes: 12, // 720s total
                    reset_hour: 0,
                },
                pass_duration_minutes: 10, // 600s nominal
                allow_during_breaks: false,
            },
            LockLevel::Level2,
            "youtube.com",
            "youtube",
        );
        let rule_break_ok = sample_rule(
            "q-break",
            RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes: 20,
                    reset_hour: 0,
                },
                pass_duration_minutes: 5,
                allow_during_breaks: true,
            },
            LockLevel::Level1,
            "reddit.com",
            "reddit",
        );

        let mut states = HashMap::from([
            ("q-idle".to_string(), RuleQuotaState::new("q-idle", cycle)),
            ("q-break".to_string(), RuleQuotaState::new("q-break", cycle)),
        ]);
        let mut active_passes = Vec::new();

        // Rejected during Focus
        let focus_ctx = EvaluationContext {
            is_focus_active: true,
            is_break_active: false,
            is_idle: false,
            now_utc: now,
        };
        assert_eq!(
            start_pass(
                &rule_idle_only,
                states.get_mut("q-idle").expect("state"),
                &mut active_passes,
                &focus_ctx,
                offset
            ),
            Err(PassError::FocusActive)
        );

        // Rejected during Break when allow_during_breaks == false; allowed when true
        let break_ctx = EvaluationContext {
            is_focus_active: false,
            is_break_active: true,
            is_idle: false,
            now_utc: now,
        };
        assert_eq!(
            start_pass(
                &rule_idle_only,
                states.get_mut("q-idle").expect("state"),
                &mut active_passes,
                &break_ctx,
                offset
            ),
            Err(PassError::BreaksDisallowed)
        );
        let break_pass = start_pass(
            &rule_break_ok,
            states.get_mut("q-break").expect("state"),
            &mut active_passes,
            &break_ctx,
            offset,
        )
        .expect("break pass allowed");
        assert_eq!(break_pass.expires_at_utc, now + 300);

        // Start in Idle on q-idle (consumes 600s out of 720s)
        let idle_ctx = EvaluationContext::idle(now);
        let first_pass = start_pass(
            &rule_idle_only,
            states.get_mut("q-idle").expect("state"),
            &mut active_passes,
            &idle_ctx,
            offset,
        )
        .expect("idle pass starts");
        assert_eq!(first_pass.expires_at_utc, now + 600);
        assert_eq!(states["q-idle"].consumed_secs, 600);

        // Duplicate active pass rejected
        assert_eq!(
            start_pass(
                &rule_idle_only,
                states.get_mut("q-idle").expect("state"),
                &mut active_passes,
                &EvaluationContext::idle(now + 100),
                offset
            ),
            Err(PassError::AlreadyActive {
                expires_at_utc: now + 600
            })
        );

        // Revoking q-idle at now + 200s refunds 400s unused => consumed becomes 200s (520s left)
        assert!(revoke_pass(
            "q-idle",
            &mut active_passes,
            &mut states,
            now + 200
        ));
        assert_eq!(states["q-idle"].consumed_secs, 200);

        // Force remaining down to 120s and confirm next pass clamps from 600s -> 120s
        states.get_mut("q-idle").expect("state").consumed_secs = 600;
        let clamped_pass = start_pass(
            &rule_idle_only,
            states.get_mut("q-idle").expect("state"),
            &mut active_passes,
            &EvaluationContext::idle(now + 200),
            offset,
        )
        .expect("clamped pass");
        assert_eq!(clamped_pass.expires_at_utc, now + 200 + 120);
        assert_eq!(states["q-idle"].consumed_secs, 720);

        // Prune expired passes at q-break expiry (+300), leaving only q-idle (+320)
        let pruned_break = prune_expired_passes(&mut active_passes, now + 300);
        assert_eq!(pruned_break, vec!["q-break".to_string()]);
        assert_eq!(active_passes.len(), 1);
        assert_eq!(active_passes[0].rule_id, "q-idle");

        // Prune q-idle at +320 -> empty
        let pruned_idle = prune_expired_passes(&mut active_passes, now + 320);
        assert_eq!(pruned_idle, vec!["q-idle".to_string()]);
        assert!(active_passes.is_empty());

        // Quota now exhausted (720/720 consumed) -> next start_pass rejected
        assert_eq!(
            start_pass(
                &rule_idle_only,
                states.get_mut("q-idle").expect("state"),
                &mut active_passes,
                &EvaluationContext::idle(now + 320),
                offset
            ),
            Err(PassError::QuotaExhausted)
        );
    }

    #[test]
    fn revoke_helpers_and_prune_handle_break_focus_and_expiry_precisely() {
        let now = 20_000 * SECS_PER_DAY + 10 * SECS_PER_HOUR;
        let cycle = compute_quota_cycle_start(now, 0, 0);
        let rules = vec![
            sample_rule(
                "q-idle",
                RuleMode::Quota {
                    source: QuotaSource::DailyFixed {
                        daily_minutes: 20,
                        reset_hour: 0,
                    },
                    pass_duration_minutes: 10,
                    allow_during_breaks: false,
                },
                LockLevel::Level2,
                "youtube.com",
                "yt",
            ),
            sample_rule(
                "q-break",
                RuleMode::Quota {
                    source: QuotaSource::DailyFixed {
                        daily_minutes: 20,
                        reset_hour: 0,
                    },
                    pass_duration_minutes: 10,
                    allow_during_breaks: true,
                },
                LockLevel::Level1,
                "reddit.com",
                "reddit",
            ),
        ];

        let mut states = HashMap::from([
            (
                "q-idle".to_string(),
                RuleQuotaState {
                    rule_id: "q-idle".to_string(),
                    cycle_start_utc: cycle,
                    completed_focus_cycles: 0,
                    consumed_secs: 600,
                },
            ),
            (
                "q-break".to_string(),
                RuleQuotaState {
                    rule_id: "q-break".to_string(),
                    cycle_start_utc: cycle,
                    completed_focus_cycles: 0,
                    consumed_secs: 600,
                },
            ),
        ]);
        let mut passes = vec![
            ActivePass {
                rule_id: "q-idle".to_string(),
                started_at_utc: now,
                expires_at_utc: now + 600,
            },
            ActivePass {
                rule_id: "q-break".to_string(),
                started_at_utc: now,
                expires_at_utc: now + 600,
            },
        ];

        // Entering Break revokes only q-idle and keeps q-break; refunds unused 450s on q-idle
        let revoked_break =
            revoke_disallowed_passes_for_break(&rules, &mut passes, &mut states, now + 150);
        assert_eq!(revoked_break, vec!["q-idle".to_string()]);
        assert_eq!(states["q-idle"].consumed_secs, 150);
        assert_eq!(passes.len(), 1);
        assert_eq!(passes[0].rule_id, "q-break");

        // Starting Focus revokes remaining q-break pass and refunds unused 300s
        let revoked_focus = revoke_passes_for_focus(&mut passes, &mut states, now + 300);
        assert_eq!(revoked_focus, vec!["q-break".to_string()]);
        assert!(passes.is_empty());
        assert_eq!(states["q-break"].consumed_secs, 300);
    }

    #[test]
    fn resolve_rule_targets_expands_presets_and_subtracts_rule_exceptions() {
        let mut rule = BlockRule {
            id: "streaming".to_string(),
            name: "Video".to_string(),
            enabled: true,
            mode: RuleMode::DuringFocus,
            lock_level: LockLevel::Level1,
            domains: vec!["custom-focus-site.org".to_string()],
            apps: vec!["customapp".to_string()],
            preset_ids: vec!["streaming".to_string(), "unknown-category".to_string()],
            excluded_domains: vec!["https://www.youtube.com/watch?v=123".to_string()],
            excluded_apps: Vec::new(),
            pending_unlock: None,
        }
        .normalized();

        let resolved = resolve_rule_targets(&rule);
        assert!(!resolved.domains.contains("youtube.com"));
        assert!(resolved.domains.contains("twitch.tv"));
        assert!(resolved.domains.contains("custom-focus-site.org"));
        assert!(resolved.apps.contains("customapp"));

        assert!(remove_rule_exception_domain(&mut rule, "youtube.com"));
        assert!(resolve_rule_targets(&rule).domains.contains("youtube.com"));
    }

    #[test]
    fn exception_in_one_rule_does_not_override_another_active_rule() {
        let mut streaming_rule = BlockRule {
            id: "rule-a".to_string(),
            name: "Streaming".to_string(),
            enabled: true,
            mode: RuleMode::Always,
            lock_level: LockLevel::Level2,
            domains: Vec::new(),
            apps: Vec::new(),
            preset_ids: vec!["streaming".to_string()],
            excluded_domains: vec!["youtube.com".to_string()],
            excluded_apps: Vec::new(),
            pending_unlock: None,
        };
        let social_or_youtube_rule = BlockRule {
            id: "rule-b".to_string(),
            name: "No YouTube".to_string(),
            enabled: true,
            mode: RuleMode::DuringFocus,
            lock_level: LockLevel::Level1,
            domains: vec!["youtube.com".to_string()],
            apps: Vec::new(),
            preset_ids: Vec::new(),
            excluded_domains: Vec::new(),
            excluded_apps: Vec::new(),
            pending_unlock: None,
        };

        let rules = vec![streaming_rule.clone(), social_or_youtube_rule];
        let idle_set = compute_effective_block_set(&rules, &EvaluationContext::idle(100), &[]);
        assert!(!idle_set.domains.contains("youtube.com"));
        assert!(idle_set.domains.contains("netflix.com"));

        let focus_ctx = EvaluationContext {
            is_focus_active: true,
            is_break_active: false,
            is_idle: false,
            now_utc: 100,
        };
        let focus_set = compute_effective_block_set(&rules, &focus_ctx, &[]);
        assert!(focus_set.domains.contains("youtube.com"));

        let persistent = compute_persistent_block_set(&rules, 100);
        assert!(!persistent.domains.contains("youtube.com"));
        assert!(persistent.domains.contains("netflix.com"));

        assert!(!attach_preset_to_rule(&mut streaming_rule, "streaming"));
        assert!(attach_preset_to_rule(&mut streaming_rule, "social"));
        assert!(detach_preset_from_rule(&mut streaming_rule, "streaming"));
        assert!(add_rule_exception_app(&mut streaming_rule, "Discord.exe"));
        assert!(remove_rule_exception_app(
            &mut streaming_rule,
            "discord.exe"
        ));
    }
}
