use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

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
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub apps: Vec<String>,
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

fn insert_rule_targets(out: &mut EffectiveBlockSet, rule: &BlockRule) {
    for raw in &rule.domains {
        if let Some(norm) = normalize_domain_target(raw) {
            out.domains.insert(norm);
        }
    }
    for raw in &rule.apps {
        if let Some(norm) = normalize_app_target(raw) {
            out.apps.insert(norm);
        }
    }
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
}
