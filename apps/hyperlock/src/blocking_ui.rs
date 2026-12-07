use std::collections::{BTreeSet, HashMap};

use hyperlock_config::{find_preset, BlockRule, QuotaSource, RuleMode, SuggestedRuleMode};
use hyperlock_core::{
    add_manual_target_to_rule, compute_quota_cycle_start, find_overlapping_rules,
    normalize_app_target, normalize_domain_target, prune_manual_targets_covered_by_presets,
    quota_reset_hour, remaining_budget_secs, rollover_quota_if_needed, ActivePass,
    EvaluationContext, LockLevel, RuleKind, RuleMutation, RuleQuotaState, TargetAddOutcome,
    TargetKind,
};

use crate::i18n::{
    fmt_target_batch_parts, fmt_target_covered_by_preset, fmt_target_overlap_note, strings, Lang,
};

pub const DOMAIN_FILTER_THRESHOLD: usize = 15;
pub const DOMAIN_PAGE_LIMIT: usize = 25;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilteredDomains<'a> {
    pub visible: Vec<&'a String>,
    pub total_matching: usize,
    pub total_all: usize,
    pub truncated: bool,
}

pub fn filter_and_paginate_domains<'a>(
    domains: &'a [String],
    query: &str,
    show_all: bool,
) -> FilteredDomains<'a> {
    let q = query.trim().to_ascii_lowercase();
    let mut matching: Vec<&'a String> = if q.is_empty() {
        domains.iter().collect()
    } else {
        domains
            .iter()
            .filter(|d| d.to_ascii_lowercase().contains(&q))
            .collect()
    };
    let total_matching = matching.len();
    let truncated = !show_all && total_matching > DOMAIN_PAGE_LIMIT;
    if truncated {
        matching.truncate(DOMAIN_PAGE_LIMIT);
    }
    FilteredDomains {
        visible: matching,
        total_matching,
        total_all: domains.len(),
        truncated,
    }
}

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
            RuleMode::DuringFocus { .. } => Self::DuringFocus,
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
    pub include_breaks: bool,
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
    pub preset_ids: Vec<String>,
    pub validation_error: Option<String>,
}

impl RuleEditorDraft {
    pub fn new_default(default_lock: LockLevel) -> Self {
        Self {
            editing_rule_id: None,
            name: String::new(),
            mode_kind: RuleModeKind::Always,
            include_breaks: false,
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
            preset_ids: Vec::new(),
            validation_error: None,
        }
    }

    pub fn toggle_preset(&mut self, preset_id: &str, lang: Lang) {
        let Some(preset) = find_preset(preset_id) else {
            return;
        };

        if let Some(pos) = self
            .preset_ids
            .iter()
            .position(|id| id.eq_ignore_ascii_case(preset.id))
        {
            self.preset_ids.remove(pos);
        } else {
            let is_first = self.preset_ids.is_empty();
            self.preset_ids.push(preset.id.to_string());
            if is_first && self.editing_rule_id.is_none() {
                if self.name.trim().is_empty() {
                    self.name = match lang {
                        Lang::Es => preset.name_es.to_string(),
                        Lang::En => preset.name_en.to_string(),
                    };
                }
                self.lock_level = preset.suggested_lock_level;
                match preset.suggested_mode {
                    SuggestedRuleMode::DuringFocus => {
                        self.mode_kind = RuleModeKind::DuringFocus;
                    }
                    SuggestedRuleMode::Always => {
                        self.mode_kind = RuleModeKind::Always;
                    }
                    SuggestedRuleMode::DetoxDays(days) => {
                        self.mode_kind = RuleModeKind::Detox;
                        self.detox_hours_input = days.max(1).saturating_mul(24).to_string();
                    }
                    SuggestedRuleMode::QuotaDaily {
                        daily_minutes,
                        pass_duration_minutes,
                    } => {
                        self.mode_kind = RuleModeKind::Quota;
                        self.quota_source_kind = EditorQuotaSourceKind::DailyFixed;
                        self.quota_daily_mins_input = daily_minutes.to_string();
                        self.quota_pass_mins_input = pass_duration_minutes.max(1).to_string();
                        self.quota_reset_hour_input = "4".to_string();
                        self.quota_allow_during_breaks = false;
                    }
                }
            }
        }

        self.validation_error = None;
    }

    pub fn from_rule(rule: &BlockRule, now_utc: i64) -> Self {
        let mut draft = Self::new_default(rule.lock_level);
        draft.editing_rule_id = Some(rule.id.clone());
        draft.name = rule.name.clone();
        draft.mode_kind = RuleModeKind::from_mode(&rule.mode);
        draft.lock_level = rule.lock_level;
        draft.preset_ids = rule.preset_ids.clone();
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
            RuleMode::DuringFocus { include_breaks } => {
                draft.include_breaks = *include_breaks;
            }
            RuleMode::Always => {}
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
            RuleModeKind::DuringFocus => RuleMode::DuringFocus {
                include_breaks: self.include_breaks,
            },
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

        let (id, enabled, mut domains, mut apps, excluded_domains, excluded_apps, pending_unlock) =
            match existing {
                Some(prev) => (
                    prev.id.clone(),
                    prev.enabled,
                    prev.domains.clone(),
                    prev.apps.clone(),
                    prev.excluded_domains.clone(),
                    prev.excluded_apps.clone(),
                    prev.pending_unlock,
                ),
                None => (
                    generated_id.to_string(),
                    true,
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    None,
                ),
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

        let mut built = BlockRule {
            id,
            name: trimmed_name.to_string(),
            enabled,
            mode,
            lock_level: self.lock_level,
            domains,
            apps,
            preset_ids: self.preset_ids.clone(),
            excluded_domains,
            excluded_apps,
            pending_unlock,
        }
        .normalized();
        prune_manual_targets_covered_by_presets(&mut built);
        Ok(built)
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
    DetachPreset {
        rule_id: String,
        preset_id: String,
    },
    AddException {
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
            | Self::DetachPreset { rule_id, .. }
            | Self::AddException { rule_id, .. }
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

    let orig_presets: BTreeSet<&String> = original.preset_ids.iter().collect();
    let new_presets: BTreeSet<&String> = updated.preset_ids.iter().collect();
    if !orig_presets.is_subset(&new_presets) {
        return RuleMutation::RemoveTarget;
    }

    let orig_ex_domains: BTreeSet<&String> = original.excluded_domains.iter().collect();
    let new_ex_domains: BTreeSet<&String> = updated.excluded_domains.iter().collect();
    if !new_ex_domains.is_subset(&orig_ex_domains) {
        return RuleMutation::RemoveTarget;
    }

    let orig_ex_apps: BTreeSet<&String> = original.excluded_apps.iter().collect();
    let new_ex_apps: BTreeSet<&String> = updated.excluded_apps.iter().collect();
    if !new_ex_apps.is_subset(&orig_ex_apps) {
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
        (RuleMode::Always, RuleMode::DuringFocus { .. })
        | (RuleMode::Always, RuleMode::Quota { .. }) => {
            return RuleMutation::Disable;
        }
        (RuleMode::Quota { .. }, RuleMode::DuringFocus { .. }) => {
            return RuleMutation::LoosenQuota;
        }
        (
            RuleMode::DuringFocus {
                include_breaks: true,
            },
            RuleMode::DuringFocus {
                include_breaks: false,
            },
        ) => {
            return RuleMutation::RemoveTarget;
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
    if let (
        RuleMode::DuringFocus {
            include_breaks: false,
        },
        RuleMode::DuringFocus {
            include_breaks: true,
        },
    ) = (&original.mode, &updated.mode)
    {
        return RuleMutation::AddTarget;
    }
    if new_domains.len() > orig_domains.len()
        || new_apps.len() > orig_apps.len()
        || new_presets.len() > orig_presets.len()
        || new_ex_domains.len() < orig_ex_domains.len()
        || new_ex_apps.len() < orig_ex_apps.len()
    {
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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TargetBatchReport {
    pub added: usize,
    pub restored: usize,
    pub already_manual: usize,
    pub covered_by_presets: Vec<String>,
    pub overlapping_persistent_rules: Vec<String>,
    pub invalid: usize,
}

impl TargetBatchReport {
    pub fn changed(&self) -> bool {
        self.added > 0 || self.restored > 0
    }

    pub fn processed_count(&self) -> usize {
        self.added + self.restored + self.already_manual + self.covered_by_presets.len()
    }

    pub fn merge(&mut self, other: TargetBatchReport) {
        self.added += other.added;
        self.restored += other.restored;
        self.already_manual += other.already_manual;
        self.invalid += other.invalid;
        self.covered_by_presets.extend(other.covered_by_presets);
        for name in other.overlapping_persistent_rules {
            if !self
                .overlapping_persistent_rules
                .iter()
                .any(|existing| existing == &name)
            {
                self.overlapping_persistent_rules.push(name);
            }
        }
    }
}

pub fn apply_target_batch_to_rule(
    rule_id: &str,
    kind: TargetKind,
    raw_items: &[String],
    rules: &mut [BlockRule],
    now_utc: i64,
) -> TargetBatchReport {
    let Some(idx) = rules.iter().position(|r| r.id == rule_id) else {
        return TargetBatchReport::default();
    };

    let mut report = TargetBatchReport::default();
    let mut items_for_overlap = Vec::new();
    {
        let rule = &mut rules[idx];
        for raw in raw_items {
            match add_manual_target_to_rule(rule, raw, kind) {
                TargetAddOutcome::Added => {
                    report.added += 1;
                    items_for_overlap.push(raw.clone());
                }
                TargetAddOutcome::RestoredFromException { .. } => {
                    report.restored += 1;
                    items_for_overlap.push(raw.clone());
                }
                TargetAddOutcome::AlreadyInManual => {
                    report.already_manual += 1;
                }
                TargetAddOutcome::CoveredByPreset { preset_id } => {
                    report.covered_by_presets.push(preset_id);
                }
                TargetAddOutcome::InvalidEmpty => {
                    report.invalid += 1;
                }
            }
        }
        if report.changed() {
            let owned = std::mem::replace(
                rule,
                BlockRule {
                    id: String::new(),
                    name: String::new(),
                    enabled: true,
                    mode: RuleMode::DuringFocus {
                        include_breaks: false,
                    },
                    lock_level: LockLevel::Level1,
                    domains: Vec::new(),
                    apps: Vec::new(),
                    preset_ids: Vec::new(),
                    excluded_domains: Vec::new(),
                    excluded_apps: Vec::new(),
                    pending_unlock: None,
                },
            );
            *rule = owned.normalized();
        }
    }

    for raw in &items_for_overlap {
        for overlap in find_overlapping_rules(raw, kind, rule_id, rules, now_utc) {
            if overlap.is_persistent
                && !report
                    .overlapping_persistent_rules
                    .iter()
                    .any(|n| n == &overlap.rule_name)
            {
                report.overlapping_persistent_rules.push(overlap.rule_name);
            }
        }
    }

    report
}

pub fn format_target_batch_notice(lang: Lang, report: &TargetBatchReport) -> Option<String> {
    let total = report.processed_count();
    if total == 0 {
        return None;
    }
    let s = strings(lang);

    if total == 1 {
        if report.already_manual == 1 {
            return Some(s.target_already_in_rule.to_string());
        }
        if report.covered_by_presets.len() == 1 {
            let preset_id = &report.covered_by_presets[0];
            let preset_name = find_preset(preset_id)
                .map(|p| match lang {
                    Lang::Es => p.name_es,
                    Lang::En => p.name_en,
                })
                .unwrap_or(preset_id.as_str());
            return Some(fmt_target_covered_by_preset(lang, preset_name));
        }
        let base = if report.restored == 1 {
            s.target_restored_notice
        } else {
            s.target_added_notice
        };
        if report.overlapping_persistent_rules.is_empty() {
            return Some(base.to_string());
        }
        return Some(fmt_target_overlap_note(
            lang,
            base,
            &report.overlapping_persistent_rules,
        ));
    }

    let already_covered = report.already_manual + report.covered_by_presets.len();
    let base = fmt_target_batch_parts(lang, report.added, report.restored, already_covered);
    if report.overlapping_persistent_rules.is_empty() {
        Some(base)
    } else {
        Some(fmt_target_overlap_note(
            lang,
            &base,
            &report.overlapping_persistent_rules,
        ))
    }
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
            preset_ids: Vec::new(),
            excluded_domains: Vec::new(),
            excluded_apps: Vec::new(),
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
            preset_ids: Vec::new(),
            excluded_domains: Vec::new(),
            excluded_apps: Vec::new(),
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
            preset_ids: Vec::new(),
            excluded_domains: Vec::new(),
            excluded_apps: Vec::new(),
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

    #[test]
    fn rule_editor_draft_stores_preset_ids_without_polluting_manual_targets() {
        let mut draft = RuleEditorDraft::new_default(LockLevel::Level1);
        draft.toggle_preset("social", Lang::Es);
        assert_eq!(draft.name, "Redes sociales");
        assert_eq!(draft.mode_kind, RuleModeKind::Quota);
        assert_eq!(draft.quota_daily_mins_input, "20");
        assert_eq!(draft.quota_pass_mins_input, "10");
        assert!(!draft.quota_allow_during_breaks);
        assert_eq!(draft.lock_level, LockLevel::Level2);
        assert!(draft.initial_domains_input.is_empty());
        assert!(draft.initial_apps_input.is_empty());

        // Selecting a second preset combines IDs while preserving first preset mode/lock/name.
        draft.toggle_preset("gaming", Lang::Es);
        assert_eq!(draft.name, "Redes sociales");
        assert_eq!(draft.mode_kind, RuleModeKind::Quota);
        assert_eq!(draft.lock_level, LockLevel::Level2);
        assert_eq!(draft.preset_ids, vec!["social", "gaming"]);

        // Deselecting social leaves gaming reference cleanly.
        draft.toggle_preset("social", Lang::Es);
        assert_eq!(draft.preset_ids, vec!["gaming"]);

        draft.initial_domains_input = "example.com".to_string();
        let built = draft
            .to_block_rule(None, "rule-test", 1_700_000_000)
            .expect("valid built rule");
        assert_eq!(built.preset_ids, vec!["gaming"]);
        assert_eq!(built.domains, vec!["example.com"]);
        assert!(built.apps.is_empty());

        let resolved = hyperlock_core::resolve_rule_targets(&built);
        assert!(resolved.domains.contains("example.com"));
        assert!(resolved.domains.contains("store.steampowered.com"));
        assert!(resolved.apps.contains("steam"));
    }

    #[test]
    fn classify_rule_edit_handles_presets_and_exceptions_with_ratchet_direction() {
        let now = 1_700_000_000;
        let mut orig = sample_rule(RuleMode::Always, LockLevel::Level2);
        orig.preset_ids = vec!["streaming".to_string()];
        orig.excluded_domains = vec!["youtube.com".to_string()];

        // Attach preset = hardening
        let mut attach = orig.clone();
        attach.preset_ids.push("social".to_string());
        assert_eq!(
            classify_rule_edit_mutation(&orig, &attach, now),
            RuleMutation::AddTarget
        );

        // Detach preset = weakening
        let mut detach = orig.clone();
        detach.preset_ids.clear();
        assert_eq!(
            classify_rule_edit_mutation(&orig, &detach, now),
            RuleMutation::RemoveTarget
        );

        // Add exception = weakening
        let mut add_ex = orig.clone();
        add_ex.excluded_domains.push("twitch.tv".to_string());
        assert_eq!(
            classify_rule_edit_mutation(&orig, &add_ex, now),
            RuleMutation::RemoveTarget
        );

        // Remove exception = hardening
        let mut rem_ex = orig.clone();
        rem_ex.excluded_domains.clear();
        assert_eq!(
            classify_rule_edit_mutation(&orig, &rem_ex, now),
            RuleMutation::AddTarget
        );

        // Mixed edit (attaches social AND adds exception) = weakening
        let mut mixed = orig.clone();
        mixed.preset_ids.push("social".to_string());
        mixed.excluded_apps.push("discord".to_string());
        assert_eq!(
            classify_rule_edit_mutation(&orig, &mixed, now),
            RuleMutation::RemoveTarget
        );
    }

    #[test]
    fn filter_and_paginate_domains_caps_large_lists_to_25_and_filters_substrings() {
        let domains: Vec<String> = (0..60)
            .map(|i| {
                if i % 10 == 0 {
                    format!("bet-{i:02}.com")
                } else {
                    format!("portal-{i:02}.net")
                }
            })
            .collect();

        let default_view = filter_and_paginate_domains(&domains, "", false);
        assert_eq!(default_view.total_all, 60);
        assert_eq!(default_view.total_matching, 60);
        assert_eq!(default_view.visible.len(), DOMAIN_PAGE_LIMIT);
        assert!(default_view.truncated);

        let expanded_view = filter_and_paginate_domains(&domains, "", true);
        assert_eq!(expanded_view.visible.len(), 60);
        assert!(!expanded_view.truncated);

        let filtered = filter_and_paginate_domains(&domains, "BET-", false);
        assert_eq!(filtered.total_matching, 6);
        assert_eq!(filtered.visible.len(), 6);
        assert!(!filtered.truncated);
    }

    #[test]
    fn allowlist_conflict_detector_and_precedence_cover_detox_quota_presets_and_exclusions() {
        let now = 1_700_000_000;
        let detox_rule = BlockRule {
            id: "detox-gaming".to_string(),
            name: "Detox Juegos".to_string(),
            enabled: true,
            mode: RuleMode::Detox {
                ends_at_utc: now + 3_600,
            },
            lock_level: LockLevel::Level3,
            domains: Vec::new(),
            apps: Vec::new(),
            preset_ids: vec!["gaming".to_string()], // includes steam & discord
            excluded_domains: Vec::new(),
            excluded_apps: vec!["discord".to_string()],
            pending_unlock: None,
        };
        let quota_rule = BlockRule {
            id: "quota-chat".to_string(),
            name: "Cupo Chat".to_string(),
            enabled: true,
            mode: RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes: 20,
                    reset_hour: 4,
                },
                pass_duration_minutes: 10,
                allow_during_breaks: false,
            },
            lock_level: LockLevel::Level2,
            domains: Vec::new(),
            apps: vec!["slack".to_string()],
            preset_ids: Vec::new(),
            excluded_domains: Vec::new(),
            excluded_apps: Vec::new(),
            pending_unlock: None,
        };
        let rules = vec![detox_rule, quota_rule];

        // Conflict formatting in ES and EN
        let conflicts =
            hyperlock_core::find_allowlist_conflicts(RuleKind::App, "steam", &rules, now);
        assert_eq!(conflicts, vec!["Detox Juegos".to_string()]);
        let es_msg = crate::i18n::fmt_allowlist_conflict_notice(Lang::Es, "steam", &conflicts);
        assert!(es_msg.contains("siempre tienen prioridad sobre Permitidos en Bóveda L3"));
        let en_msg = crate::i18n::fmt_allowlist_conflict_notice(Lang::En, "steam", &conflicts);
        assert!(en_msg.contains("always take precedence over L3 Vault Allowlist"));

        // Excluded app ("discord") is omitted from conflicts
        assert!(
            hyperlock_core::find_allowlist_conflicts(RuleKind::App, "discord", &rules, now)
                .is_empty()
        );

        // Runtime evaluation: "steam" and "slack" in L3 allowlist are STILL BLOCKED under Focus L3,
        // while excluded "discord" in L3 allowlist is ALLOWED.
        let allowlist = hyperlock_core::BlockerEngine::new(vec![
            hyperlock_core::BlockRule {
                kind: RuleKind::App,
                pattern: "steam".to_string(),
                mode: hyperlock_core::RuleMode::Allowlist,
            },
            hyperlock_core::BlockRule {
                kind: RuleKind::App,
                pattern: "slack".to_string(),
                mode: hyperlock_core::RuleMode::Allowlist,
            },
            hyperlock_core::BlockRule {
                kind: RuleKind::App,
                pattern: "discord".to_string(),
                mode: hyperlock_core::RuleMode::Allowlist,
            },
        ]);
        let focus_ctx = EvaluationContext {
            is_focus_active: true,
            is_break_active: false,
            is_idle: false,
            now_utc: now,
        };
        let effective = hyperlock_core::compute_effective_block_set(&rules, &focus_ctx, &[]);
        assert!(matches!(
            hyperlock_core::evaluate_window_with_effective_blocks(
                &effective,
                &allowlist,
                "steam",
                "Store",
                &focus_ctx,
                LockLevel::Level3,
            ),
            hyperlock_core::BlockDecision::Blocked { .. }
        ));
        assert!(matches!(
            hyperlock_core::evaluate_window_with_effective_blocks(
                &effective,
                &allowlist,
                "Slack",
                "Workspace",
                &focus_ctx,
                LockLevel::Level3,
            ),
            hyperlock_core::BlockDecision::Blocked { .. }
        ));
        assert_eq!(
            hyperlock_core::evaluate_window_with_effective_blocks(
                &effective,
                &allowlist,
                "Discord",
                "Work call",
                &focus_ctx,
                LockLevel::Level3,
            ),
            hyperlock_core::BlockDecision::Allowed
        );
    }

    #[test]
    fn target_batch_report_and_editor_save_handle_duplicates_exclusions_and_overlaps() {
        let now = 1_700_000_000;
        let mut rules = vec![
            BlockRule {
                id: "focus".to_string(),
                name: "Trabajo".to_string(),
                enabled: true,
                mode: RuleMode::DuringFocus {
                    include_breaks: false,
                },
                lock_level: LockLevel::Level1,
                domains: vec!["reddit.com".to_string()],
                apps: Vec::new(),
                preset_ids: vec!["social".to_string()], // has tiktok.com
                excluded_domains: vec!["x.com".to_string()],
                excluded_apps: Vec::new(),
                pending_unlock: None,
            },
            BlockRule {
                id: "always".to_string(),
                name: "Bóveda Juegos".to_string(),
                enabled: true,
                mode: RuleMode::Always,
                lock_level: LockLevel::Level3,
                domains: vec!["twitch.tv".to_string()],
                apps: Vec::new(),
                preset_ids: Vec::new(),
                excluded_domains: Vec::new(),
                excluded_apps: Vec::new(),
                pending_unlock: None,
            },
        ];

        // Single already-in-manual
        let dup_rep = apply_target_batch_to_rule(
            "focus",
            TargetKind::Domain,
            &["https://www.reddit.com".to_string()],
            &mut rules,
            now,
        );
        assert!(!dup_rep.changed());
        assert_eq!(
            format_target_batch_notice(Lang::Es, &dup_rep).as_deref(),
            Some("Ya está en esta regla.")
        );

        // Single covered-by-preset
        let preset_rep = apply_target_batch_to_rule(
            "focus",
            TargetKind::Domain,
            &["tiktok.com".to_string()],
            &mut rules,
            now,
        );
        assert!(!preset_rep.changed());
        assert_eq!(
            format_target_batch_notice(Lang::Es, &preset_rep).as_deref(),
            Some("Ya está cubierto por la categoría Redes sociales.")
        );

        // Comma batch: 2 new (one overlapping Always), 1 restored from exception (x.com), 1 already covered
        let batch_rep = apply_target_batch_to_rule(
            "focus",
            TargetKind::Domain,
            &[
                "twitch.tv".to_string(),
                "example.org".to_string(),
                "x.com".to_string(),
                "instagram.com".to_string(),
            ],
            &mut rules,
            now,
        );
        assert!(batch_rep.changed());
        assert_eq!(batch_rep.added, 2);
        assert_eq!(batch_rep.restored, 1);
        assert_eq!(batch_rep.covered_by_presets, vec!["social".to_string()]);
        assert_eq!(
            batch_rep.overlapping_persistent_rules,
            vec!["Bóveda Juegos".to_string()]
        );

        let batch_es = format_target_batch_notice(Lang::Es, &batch_rep).expect("notice");
        assert!(batch_es.contains("2 añadidos · 1 restaurado de excepciones · 1 ya cubierto"));
        assert!(batch_es.contains("Nota: también está bloqueado por Bóveda Juegos."));
        let batch_en = format_target_batch_notice(Lang::En, &batch_rep).expect("notice");
        assert!(batch_en.contains("2 added · 1 restored from exceptions · 1 already covered"));
        assert!(batch_en.contains("Note: also blocked by Bóveda Juegos."));

        // RuleEditorDraft::to_block_rule deduplicates and prunes manual entries covered by selected presets
        let mut draft = RuleEditorDraft::new_default(LockLevel::Level2);
        draft.toggle_preset("gaming", Lang::Es);
        draft.initial_apps_input = "Steam.exe, steam, CustomApp.exe".to_string();
        draft.initial_domains_input = "store.steampowered.com, https://www.Custom.org".to_string();
        let built = draft
            .to_block_rule(None, "rule-clean", now)
            .expect("built rule");
        assert_eq!(built.apps, vec!["customapp".to_string()]);
        assert_eq!(built.domains, vec!["custom.org".to_string()]);
    }

    #[test]
    fn during_focus_include_breaks_draft_and_mutation_classification() {
        let now = 1_700_000_000;
        let base_false = sample_rule(
            RuleMode::DuringFocus {
                include_breaks: false,
            },
            LockLevel::Level2,
        );
        let mut draft = RuleEditorDraft::from_rule(&base_false, now);
        assert!(!draft.include_breaks);
        draft.include_breaks = true;
        let hardened = draft
            .to_block_rule(Some(&base_false), &base_false.id, now)
            .expect("hardened rule");
        assert_eq!(
            hardened.mode,
            RuleMode::DuringFocus {
                include_breaks: true,
            }
        );

        let mutation_harden = classify_rule_edit_mutation(&base_false, &hardened, now);
        assert!(mutation_harden.is_hardening());
        assert_eq!(mutation_harden, RuleMutation::AddTarget);

        let mut draft_back = RuleEditorDraft::from_rule(&hardened, now);
        assert!(draft_back.include_breaks);
        draft_back.include_breaks = false;
        let weakened = draft_back
            .to_block_rule(Some(&hardened), &hardened.id, now)
            .expect("weakened rule");
        let mutation_weaken = classify_rule_edit_mutation(&hardened, &weakened, now);
        assert!(!mutation_weaken.is_hardening());
        assert_eq!(mutation_weaken, RuleMutation::RemoveTarget);
    }
}
