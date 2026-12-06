use std::collections::{BTreeSet, HashMap};

use hyperlock_config::{BlockRule, QuotaSource, RuleMode};
use hyperlock_core::{
    compute_quota_cycle_start, normalize_app_target, normalize_domain_target, quota_reset_hour,
    remaining_budget_secs, rollover_quota_if_needed, ActivePass, EvaluationContext, LockLevel,
    RuleKind, RuleMutation, RuleQuotaState,
};

use crate::i18n::{strings, Lang};

pub fn format_detox_remaining(remaining_secs: i64, _lang: Lang) -> String {
    let secs = remaining_secs.max(0);
    if secs == 0 {
        return "0m".to_string();
    }
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours:02}h")
    } else if hours > 0 {
        format!("{hours}h {mins:02}m")
    } else if mins > 0 {
        format!("{mins}m")
    } else {
        "<1m".to_string()
    }
}

pub fn format_cooldown_remaining(remaining_secs: i64, lang: Lang) -> String {
    format_detox_remaining(remaining_secs, lang)
}

pub fn format_quota_balance_mins(remaining_secs: u32) -> String {
    if remaining_secs == 0 {
        "0m".to_string()
    } else if remaining_secs < 60 {
        "<1m".to_string()
    } else {
        format!("{}m", remaining_secs / 60)
    }
}

pub fn format_pass_countdown_mm_ss(remaining_secs: i64) -> String {
    let secs = remaining_secs.max(0);
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

pub fn effective_remaining_quota_secs(
    rule: &BlockRule,
    quota_states: &HashMap<String, RuleQuotaState>,
    now_utc: i64,
    utc_offset_secs: i64,
) -> (u32, u32) {
    let RuleMode::Quota { source, .. } = &rule.mode else {
        return (0, 0);
    };
    let reset_hour = quota_reset_hour(source);
    let cycle_start = compute_quota_cycle_start(now_utc, reset_hour, utc_offset_secs);
    let mut state = quota_states
        .get(&rule.id)
        .cloned()
        .unwrap_or_else(|| RuleQuotaState::new(rule.id.clone(), cycle_start));
    rollover_quota_if_needed(&mut state, reset_hour, now_utc, utc_offset_secs);
    (
        remaining_budget_secs(source, &state),
        state.completed_focus_cycles,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleModeKind {
    DuringFocus,
    Always,
    Detox,
    Quota,
}

impl RuleModeKind {
    pub const ALL: [Self; 4] = [Self::DuringFocus, Self::Always, Self::Detox, Self::Quota];

    pub fn from_mode(mode: &RuleMode) -> Self {
        match mode {
            RuleMode::DuringFocus => Self::DuringFocus,
            RuleMode::Always => Self::Always,
            RuleMode::Detox { .. } => Self::Detox,
            RuleMode::Quota { .. } => Self::Quota,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorQuotaSourceKind {
    DailyFixed,
    EarnedByFocus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleEditorValidationError {
    EmptyName,
    InvalidDetoxHours,
    InvalidQuotaDailyMinutes,
    InvalidQuotaPomodoros,
    InvalidQuotaRewardMinutes,
    InvalidQuotaCapMinutes,
    InvalidQuotaPassMinutes,
    InvalidQuotaResetHour,
}

impl RuleEditorValidationError {
    pub fn localized(&self, lang: Lang) -> &'static str {
        let s = strings(lang);
        match self {
            Self::EmptyName => s.rule_err_empty_name,
            Self::InvalidDetoxHours => s.rule_err_detox_hours,
            Self::InvalidQuotaDailyMinutes => s.rule_err_quota_daily,
            Self::InvalidQuotaPomodoros => s.rule_err_quota_pomodoros,
            Self::InvalidQuotaRewardMinutes => s.rule_err_quota_reward,
            Self::InvalidQuotaCapMinutes => s.rule_err_quota_cap,
            Self::InvalidQuotaPassMinutes => s.rule_err_quota_pass,
            Self::InvalidQuotaResetHour => s.rule_err_quota_reset_hour,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RuleEditorDraft {
    pub editing_rule_id: Option<String>,
    pub name: String,
    pub mode_kind: RuleModeKind,
    pub lock_level: LockLevel,
    pub detox_hours_input: String,
    pub quota_source_kind: EditorQuotaSourceKind,
    pub quota_daily_mins_input: String,
    pub quota_pomodoros_input: String,
    pub quota_reward_mins_input: String,
    pub quota_daily_cap_input: String,
    pub quota_pass_mins_input: String,
    pub quota_reset_hour_input: String,
    pub quota_allow_during_breaks: bool,
    pub initial_domains_input: String,
    pub initial_apps_input: String,
    pub validation_error: Option<String>,
}

impl RuleEditorDraft {
    pub fn new_default(default_lock: LockLevel) -> Self {
        Self {
            editing_rule_id: None,
            name: String::new(),
            mode_kind: RuleModeKind::Always,
            lock_level: default_lock,
            detox_hours_input: "24".to_string(),
            quota_source_kind: EditorQuotaSourceKind::DailyFixed,
            quota_daily_mins_input: "30".to_string(),
            quota_pomodoros_input: "2".to_string(),
            quota_reward_mins_input: "15".to_string(),
            quota_daily_cap_input: "60".to_string(),
            quota_pass_mins_input: "10".to_string(),
            quota_reset_hour_input: "4".to_string(),
            quota_allow_during_breaks: true,
            initial_domains_input: String::new(),
            initial_apps_input: String::new(),
            validation_error: None,
        }
    }

    pub fn from_rule(rule: &BlockRule, now_utc: i64) -> Self {
        let mut draft = Self::new_default(rule.lock_level);
        draft.editing_rule_id = Some(rule.id.clone());
        draft.name = rule.name.clone();
        draft.mode_kind = RuleModeKind::from_mode(&rule.mode);
        draft.lock_level = rule.lock_level;
        match &rule.mode {
            RuleMode::Detox { ends_at_utc } => {
                let remaining_secs = (*ends_at_utc - now_utc).max(0);
                let remaining_hours = ((remaining_secs + 3_599) / 3_600).max(1);
                draft.detox_hours_input = remaining_hours.to_string();
            }
            RuleMode::Quota {
                source,
                pass_duration_minutes,
                allow_during_breaks,
            } => {
                draft.quota_pass_mins_input = pass_duration_minutes.to_string();
                draft.quota_allow_during_breaks = *allow_during_breaks;
                match source {
                    QuotaSource::DailyFixed {
                        daily_minutes,
                        reset_hour,
                    } => {
                        draft.quota_source_kind = EditorQuotaSourceKind::DailyFixed;
                        draft.quota_daily_mins_input = daily_minutes.to_string();
                        draft.quota_reset_hour_input = reset_hour.to_string();
                    }
                    QuotaSource::EarnedByFocus {
                        pomodoros_per_reward,
                        reward_minutes,
                        daily_cap_minutes,
                        reset_hour,
                    } => {
                        draft.quota_source_kind = EditorQuotaSourceKind::EarnedByFocus;
                        draft.quota_pomodoros_input = pomodoros_per_reward.to_string();
                        draft.quota_reward_mins_input = reward_minutes.to_string();
                        draft.quota_daily_cap_input = daily_cap_minutes.to_string();
                        draft.quota_reset_hour_input = reset_hour.to_string();
                    }
                }
            }
            RuleMode::DuringFocus | RuleMode::Always => {}
        }
        draft
    }

    pub fn to_block_rule(
        &self,
        existing: Option<&BlockRule>,
        generated_id: &str,
        now_utc: i64,
    ) -> Result<BlockRule, RuleEditorValidationError> {
        let trimmed_name = self.name.trim();
        if trimmed_name.is_empty() {
            return Err(RuleEditorValidationError::EmptyName);
        }

        let mode = match self.mode_kind {
            RuleModeKind::DuringFocus => RuleMode::DuringFocus,
            RuleModeKind::Always => RuleMode::Always,
            RuleModeKind::Detox => {
                let hours = self
                    .detox_hours_input
                    .trim()
                    .parse::<i64>()
                    .map_err(|_| RuleEditorValidationError::InvalidDetoxHours)?;
                if hours < 1 || hours > 8_760 {
                    return Err(RuleEditorValidationError::InvalidDetoxHours);
                }
                let target_end = now_utc + hours * 3_600;
                RuleMode::Detox {
                    ends_at_utc: target_end,
                }
            }
            RuleModeKind::Quota => {
                let pass_mins = self
                    .quota_pass_mins_input
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| RuleEditorValidationError::InvalidQuotaPassMinutes)?;
                if pass_mins == 0 || pass_mins > 720 {
                    return Err(RuleEditorValidationError::InvalidQuotaPassMinutes);
                }
                let reset_hour = self
                    .quota_reset_hour_input
                    .trim()
                    .parse::<u8>()
                    .map_err(|_| RuleEditorValidationError::InvalidQuotaResetHour)?;
                if reset_hour > 23 {
                    return Err(RuleEditorValidationError::InvalidQuotaResetHour);
                }
                let source =
                    match self.quota_source_kind {
                        EditorQuotaSourceKind::DailyFixed => {
                            let daily_minutes =
                                self.quota_daily_mins_input.trim().parse::<u32>().map_err(
                                    |_| RuleEditorValidationError::InvalidQuotaDailyMinutes,
                                )?;
                            if daily_minutes > 1_440 {
                                return Err(RuleEditorValidationError::InvalidQuotaDailyMinutes);
                            }
                            QuotaSource::DailyFixed {
                                daily_minutes,
                                reset_hour,
                            }
                        }
                        EditorQuotaSourceKind::EarnedByFocus => {
                            let pomodoros_per_reward = self
                                .quota_pomodoros_input
                                .trim()
                                .parse::<u32>()
                                .map_err(|_| RuleEditorValidationError::InvalidQuotaPomodoros)?;
                            if pomodoros_per_reward == 0 || pomodoros_per_reward > 48 {
                                return Err(RuleEditorValidationError::InvalidQuotaPomodoros);
                            }
                            let reward_minutes =
                                self.quota_reward_mins_input.trim().parse::<u32>().map_err(
                                    |_| RuleEditorValidationError::InvalidQuotaRewardMinutes,
                                )?;
                            if reward_minutes == 0 || reward_minutes > 480 {
                                return Err(RuleEditorValidationError::InvalidQuotaRewardMinutes);
                            }
                            let daily_cap_minutes = self
                                .quota_daily_cap_input
                                .trim()
                                .parse::<u32>()
                                .map_err(|_| RuleEditorValidationError::InvalidQuotaCapMinutes)?;
                            if daily_cap_minutes == 0 || daily_cap_minutes > 1_440 {
                                return Err(RuleEditorValidationError::InvalidQuotaCapMinutes);
                            }
                            QuotaSource::EarnedByFocus {
                                pomodoros_per_reward,
                                reward_minutes,
                                daily_cap_minutes,
                                reset_hour,
                            }
                        }
                    };
                RuleMode::Quota {
                    source,
                    pass_duration_minutes: pass_mins,
                    allow_during_breaks: self.quota_allow_during_breaks,
                }
            }
        };

        let (id, enabled, mut domains, mut apps, pending_unlock) = match existing {
            Some(prev) => (
                prev.id.clone(),
                prev.enabled,
                prev.domains.clone(),
                prev.apps.clone(),
                prev.pending_unlock,
            ),
            None => (generated_id.to_string(), true, Vec::new(), Vec::new(), None),
        };

        if existing.is_none() {
            for part in self.initial_domains_input.split([',', ';', '\n']) {
                if let Some(clean) = normalize_domain_target(part) {
                    domains.push(clean);
                }
            }
            for part in self.initial_apps_input.split([',', ';', '\n']) {
                if let Some(clean) = normalize_app_target(part) {
                    apps.push(clean);
                }
            }
        }

        Ok(BlockRule {
            id,
            name: trimmed_name.to_string(),
            enabled,
            mode,
            lock_level: self.lock_level,
            domains,
            apps,
            pending_unlock,
        }
        .normalized())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingRatchetAction {
    ToggleEnabled {
        rule_id: String,
        enable: bool,
    },
    DeleteRule {
        rule_id: String,
    },
    RemoveTarget {
        rule_id: String,
        kind: RuleKind,
        target: String,
    },
    SaveRuleEdit {
        rule_id: String,
        updated: BlockRule,
    },
}

impl PendingRatchetAction {
    pub fn rule_id(&self) -> &str {
        match self {
            Self::ToggleEnabled { rule_id, .. }
            | Self::DeleteRule { rule_id }
            | Self::RemoveTarget { rule_id, .. }
            | Self::SaveRuleEdit { rule_id, .. } => rule_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RatchetModalKind {
    ConfirmL1,
    FrictionL2 {
        wait_secs: u64,
        elapsed_secs: u64,
        phrase_input: String,
        paste_blocked: bool,
    },
    CooldownL3Request {
        cooldown_secs: i64,
    },
    CooldownL3Pending {
        remaining_secs: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatchetModalState {
    pub rule_id: String,
    pub rule_name: String,
    pub lock_level: LockLevel,
    pub action: PendingRatchetAction,
    pub kind: RatchetModalKind,
}

fn is_quota_loosened(old_mode: &RuleMode, new_mode: &RuleMode) -> Option<bool> {
    let (
        RuleMode::Quota {
            source: old_src,
            pass_duration_minutes: old_pass,
            allow_during_breaks: old_breaks,
        },
        RuleMode::Quota {
            source: new_src,
            pass_duration_minutes: new_pass,
            allow_during_breaks: new_breaks,
        },
    ) = (old_mode, new_mode)
    else {
        return None;
    };

    if new_pass > old_pass || (*new_breaks && !*old_breaks) {
        return Some(true);
    }

    let source_loosened = match (old_src, new_src) {
        (
            QuotaSource::DailyFixed {
                daily_minutes: old_m,
                reset_hour: old_h,
            },
            QuotaSource::DailyFixed {
                daily_minutes: new_m,
                reset_hour: new_h,
            },
        ) => {
            if new_m > old_m {
                return Some(true);
            }
            if new_h != old_h {
                return Some(true);
            }
            new_m < old_m
        }
        (
            QuotaSource::EarnedByFocus {
                pomodoros_per_reward: old_p,
                reward_minutes: old_r,
                daily_cap_minutes: old_c,
                reset_hour: old_h,
            },
            QuotaSource::EarnedByFocus {
                pomodoros_per_reward: new_p,
                reward_minutes: new_r,
                daily_cap_minutes: new_c,
                reset_hour: new_h,
            },
        ) => {
            if new_p < old_p || new_r > old_r || new_c > old_c || new_h != old_h {
                return Some(true);
            }
            new_p > old_p || new_r < old_r || new_c < old_c
        }
        // Switching source kind can yield extra budget immediately in the current cycle.
        _ => return Some(true),
    };

    if source_loosened || new_pass < old_pass || (*old_breaks && !*new_breaks) {
        // Tightened
        Some(false)
    } else {
        None
    }
}

/// Classifies whether an edit from `original` to `updated` is hardening (instant `Allowed`)
/// or weakening (subject to `evaluate_rule_mutation` ratchet guard).
pub fn classify_rule_edit_mutation(
    original: &BlockRule,
    updated: &BlockRule,
    now_utc: i64,
) -> RuleMutation {
    if !updated.enabled && original.enabled {
        return RuleMutation::Disable;
    }
    if updated.lock_level.as_u8() < original.lock_level.as_u8() {
        return RuleMutation::LowerLockLevel;
    }

    let orig_domains: BTreeSet<&String> = original.domains.iter().collect();
    let new_domains: BTreeSet<&String> = updated.domains.iter().collect();
    if !orig_domains.is_subset(&new_domains) {
        return RuleMutation::RemoveTarget;
    }

    let orig_apps: BTreeSet<&String> = original.apps.iter().collect();
    let new_apps: BTreeSet<&String> = updated.apps.iter().collect();
    if !orig_apps.is_subset(&new_apps) {
        return RuleMutation::RemoveTarget;
    }

    // Check mode transitions and mode-specific weakening first.
    match (&original.mode, &updated.mode) {
        (
            RuleMode::Detox {
                ends_at_utc: old_end,
            },
            RuleMode::Detox {
                ends_at_utc: new_end,
            },
        ) => {
            // Allow 60s tolerance for UI rounding when user edits another field in Detox mode.
            if *old_end > now_utc && (*new_end + 60) < *old_end {
                return RuleMutation::ShortenDetox;
            }
        }
        (
            RuleMode::Detox {
                ends_at_utc: old_end,
            },
            _,
        ) if *old_end > now_utc => {
            return RuleMutation::ShortenDetox;
        }
        (RuleMode::Always, RuleMode::DuringFocus) | (RuleMode::Always, RuleMode::Quota { .. }) => {
            return RuleMutation::Disable;
        }
        (RuleMode::Quota { .. }, RuleMode::DuringFocus) => {
            return RuleMutation::LoosenQuota;
        }
        (RuleMode::Quota { .. }, RuleMode::Quota { .. }) => {
            if is_quota_loosened(&original.mode, &updated.mode) == Some(true) {
                return RuleMutation::LoosenQuota;
            }
        }
        _ => {}
    }

    // Hardening or purely cosmetic updates:
    if updated.lock_level.as_u8() > original.lock_level.as_u8() {
        return RuleMutation::RaiseLockLevel;
    }
    if let (
        RuleMode::Detox {
            ends_at_utc: old_end,
        },
        RuleMode::Detox {
            ends_at_utc: new_end,
        },
    ) = (&original.mode, &updated.mode)
    {
        if *new_end > *old_end {
            return RuleMutation::ExtendDetox {
                new_ends_at_utc: *new_end,
            };
        }
    }
    if let (RuleMode::Quota { .. }, RuleMode::Quota { .. }) = (&original.mode, &updated.mode) {
        if is_quota_loosened(&original.mode, &updated.mode) == Some(false) {
            return RuleMutation::TightenQuota;
        }
    }
    if new_domains.len() > orig_domains.len() || new_apps.len() > orig_apps.len() {
        return RuleMutation::AddTarget;
    }

    RuleMutation::Enable
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayQuotaPassItem {
    pub rule_id: String,
    pub rule_name: String,
    pub active_pass_remaining_secs: Option<i64>,
    pub available_mins: u32,
    pub pass_duration_mins: u32,
    pub enabled_in_tray: bool,
}

pub fn build_tray_quota_items(
    rules: &[BlockRule],
    quota_states: &HashMap<String, RuleQuotaState>,
    active_passes: &[ActivePass],
    ctx: &EvaluationContext,
    utc_offset_secs: i64,
) -> Vec<TrayQuotaPassItem> {
    let mut items = Vec::new();
    for rule in rules {
        if !rule.enabled {
            continue;
        }
        let RuleMode::Quota {
            pass_duration_minutes,
            allow_during_breaks,
            ..
        } = &rule.mode
        else {
            continue;
        };

        let active_pass_remaining_secs = active_passes
            .iter()
            .find(|p| p.rule_id == rule.id && p.expires_at_utc > ctx.now_utc)
            .map(|p| (p.expires_at_utc - ctx.now_utc).max(1));

        let (remaining_secs, _) =
            effective_remaining_quota_secs(rule, quota_states, ctx.now_utc, utc_offset_secs);
        let available_mins = remaining_secs / 60;

        let allowed_in_phase =
            !ctx.is_focus_active && (ctx.is_idle || (*allow_during_breaks && ctx.is_break_active));
        let enabled_in_tray = if active_pass_remaining_secs.is_some() {
            true
        } else {
            allowed_in_phase && remaining_secs > 0
        };

        items.push(TrayQuotaPassItem {
            rule_id: rule.id.clone(),
            rule_name: rule.name.clone(),
            active_pass_remaining_secs,
            available_mins,
            pass_duration_mins: *pass_duration_minutes,
            enabled_in_tray,
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rule(mode: RuleMode, lock_level: LockLevel) -> BlockRule {
        BlockRule {
            id: "r1".to_string(),
            name: "Redes".to_string(),
            enabled: true,
            mode,
            lock_level,
            domains: vec!["x.com".to_string(), "reddit.com".to_string()],
            apps: vec!["discord".to_string()],
            pending_unlock: None,
        }
    }

    #[test]
    fn formatter_outputs_clean_detox_quota_and_countdown_strings() {
        assert_eq!(format_detox_remaining(0, Lang::Es), "0m");
        assert_eq!(format_detox_remaining(45, Lang::Es), "<1m");
        assert_eq!(format_detox_remaining(3_900, Lang::En), "1h 05m");
        assert_eq!(
            format_detox_remaining(3 * 86_400 + 5 * 3_600, Lang::Es),
            "3d 05h"
        );
        assert_eq!(format_cooldown_remaining(86_340, Lang::Es), "23h 59m");
        assert_eq!(format_quota_balance_mins(0), "0m");
        assert_eq!(format_quota_balance_mins(35), "<1m");
        assert_eq!(format_quota_balance_mins(1_800), "30m");
        assert_eq!(format_pass_countdown_mm_ss(605), "10:05");
        assert_eq!(format_pass_countdown_mm_ss(-5), "00:00");
    }

    #[test]
    fn classifier_treats_hardening_edits_as_allowed_mutations() {
        let now = 1_700_000_000;
        let orig = sample_rule(
            RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes: 30,
                    reset_hour: 4,
                },
                pass_duration_minutes: 10,
                allow_during_breaks: true,
            },
            LockLevel::Level2,
        );

        let mut raised_lock = orig.clone();
        raised_lock.lock_level = LockLevel::Level3;
        assert!(classify_rule_edit_mutation(&orig, &raised_lock, now).is_hardening());

        let mut added_target = orig.clone();
        added_target.domains.push("tiktok.com".to_string());
        assert!(classify_rule_edit_mutation(&orig, &added_target, now).is_hardening());

        let mut tighter_quota = orig.clone();
        tighter_quota.mode = RuleMode::Quota {
            source: QuotaSource::DailyFixed {
                daily_minutes: 15,
                reset_hour: 4,
            },
            pass_duration_minutes: 10,
            allow_during_breaks: true,
        };
        assert_eq!(
            classify_rule_edit_mutation(&orig, &tighter_quota, now),
            RuleMutation::TightenQuota
        );

        let detox_orig = sample_rule(
            RuleMode::Detox {
                ends_at_utc: now + 86_400,
            },
            LockLevel::Level3,
        );
        let mut detox_extended = detox_orig.clone();
        detox_extended.mode = RuleMode::Detox {
            ends_at_utc: now + 3 * 86_400,
        };
        assert!(matches!(
            classify_rule_edit_mutation(&detox_orig, &detox_extended, now),
            RuleMutation::ExtendDetox { .. }
        ));
    }

    #[test]
    fn classifier_catches_all_weakening_edits() {
        let now = 1_700_000_000;
        let orig = sample_rule(
            RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes: 30,
                    reset_hour: 4,
                },
                pass_duration_minutes: 10,
                allow_during_breaks: false,
            },
            LockLevel::Level3,
        );

        let mut lower_lock = orig.clone();
        lower_lock.lock_level = LockLevel::Level1;
        assert_eq!(
            classify_rule_edit_mutation(&orig, &lower_lock, now),
            RuleMutation::LowerLockLevel
        );

        let mut removed = orig.clone();
        removed.domains.pop();
        assert_eq!(
            classify_rule_edit_mutation(&orig, &removed, now),
            RuleMutation::RemoveTarget
        );

        let mut disabled = orig.clone();
        disabled.enabled = false;
        assert_eq!(
            classify_rule_edit_mutation(&orig, &disabled, now),
            RuleMutation::Disable
        );

        let mut more_quota = orig.clone();
        more_quota.mode = RuleMode::Quota {
            source: QuotaSource::DailyFixed {
                daily_minutes: 45,
                reset_hour: 4,
            },
            pass_duration_minutes: 10,
            allow_during_breaks: false,
        };
        assert_eq!(
            classify_rule_edit_mutation(&orig, &more_quota, now),
            RuleMutation::LoosenQuota
        );

        let mut allow_breaks = orig.clone();
        allow_breaks.mode = RuleMode::Quota {
            source: QuotaSource::DailyFixed {
                daily_minutes: 30,
                reset_hour: 4,
            },
            pass_duration_minutes: 10,
            allow_during_breaks: true,
        };
        assert_eq!(
            classify_rule_edit_mutation(&orig, &allow_breaks, now),
            RuleMutation::LoosenQuota
        );

        let detox_orig = sample_rule(
            RuleMode::Detox {
                ends_at_utc: now + 86_400,
            },
            LockLevel::Level3,
        );
        let mut detox_shortened = detox_orig.clone();
        detox_shortened.mode = RuleMode::Detox {
            ends_at_utc: now + 3_600,
        };
        assert_eq!(
            classify_rule_edit_mutation(&detox_orig, &detox_shortened, now),
            RuleMutation::ShortenDetox
        );

        let mut detox_to_always = detox_orig.clone();
        detox_to_always.mode = RuleMode::Always;
        assert_eq!(
            classify_rule_edit_mutation(&detox_orig, &detox_to_always, now),
            RuleMutation::ShortenDetox
        );
    }

    #[test]
    fn tray_quota_items_reflect_phase_budget_and_active_pass() {
        let now = 1_700_000_000;
        let q_breaks = BlockRule {
            id: "q-breaks".to_string(),
            name: "Redes".to_string(),
            enabled: true,
            mode: RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes: 30,
                    reset_hour: 4,
                },
                pass_duration_minutes: 10,
                allow_during_breaks: true,
            },
            lock_level: LockLevel::Level2,
            domains: vec!["x.com".to_string()],
            apps: vec![],
            pending_unlock: None,
        };
        let q_no_breaks = BlockRule {
            id: "q-strict".to_string(),
            name: "Juegos".to_string(),
            enabled: true,
            mode: RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes: 30,
                    reset_hour: 4,
                },
                pass_duration_minutes: 15,
                allow_during_breaks: false,
            },
            lock_level: LockLevel::Level3,
            domains: vec![],
            apps: vec!["steam".to_string()],
            pending_unlock: None,
        };
        let rules = vec![q_breaks, q_no_breaks];
        let mut states = HashMap::new();
        let cycle = compute_quota_cycle_start(now, 4, 0);
        states.insert(
            "q-breaks".to_string(),
            RuleQuotaState {
                rule_id: "q-breaks".to_string(),
                cycle_start_utc: cycle,
                completed_focus_cycles: 0,
                consumed_secs: 600,
            },
        );
        // Idle with an active pass on q-breaks:
        let passes = vec![ActivePass {
            rule_id: "q-breaks".to_string(),
            started_at_utc: now - 60,
            expires_at_utc: now + 540,
        }];
        let idle_ctx = EvaluationContext::idle(now);
        let idle_items = build_tray_quota_items(&rules, &states, &passes, &idle_ctx, 0);
        assert_eq!(idle_items.len(), 2);
        assert_eq!(idle_items[0].active_pass_remaining_secs, Some(540));
        assert_eq!(idle_items[0].available_mins, 20);
        assert!(idle_items[0].enabled_in_tray);
        assert!(idle_items[1].enabled_in_tray);
        assert_eq!(idle_items[1].available_mins, 30);

        // Break without active pass: allow_during_breaks=true enabled, false disabled.
        let break_ctx = EvaluationContext {
            is_focus_active: false,
            is_break_active: true,
            is_idle: false,
            now_utc: now,
        };
        let break_items = build_tray_quota_items(&rules, &states, &[], &break_ctx, 0);
        assert!(break_items[0].enabled_in_tray);
        assert!(!break_items[1].enabled_in_tray);

        // Focus: both disabled when no active pass.
        let focus_ctx = EvaluationContext {
            is_focus_active: true,
            is_break_active: false,
            is_idle: false,
            now_utc: now,
        };
        let focus_items = build_tray_quota_items(&rules, &states, &[], &focus_ctx, 0);
        assert!(!focus_items[0].enabled_in_tray);
        assert!(!focus_items[1].enabled_in_tray);
    }
}
