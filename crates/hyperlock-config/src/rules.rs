use std::collections::BTreeSet;

pub use hyperlock_core::blocking::{
    normalize_app_target, normalize_domain_target, BlockRule, PendingUnlock, QuotaSource, RuleMode,
    DEFAULT_FOCUS_RULE_ID,
};
use hyperlock_core::LockLevel;

pub fn default_focus_rule_with_targets(
    lock_level: LockLevel,
    raw_domains: &[String],
    raw_apps: &[String],
) -> BlockRule {
    let mut domains = BTreeSet::new();
    for raw in raw_domains {
        if let Some(clean) = normalize_domain_target(raw) {
            domains.insert(clean);
        }
    }

    let mut apps = BTreeSet::new();
    for raw in raw_apps {
        if let Some(clean) = normalize_app_target(raw) {
            apps.insert(clean);
        }
    }

    BlockRule {
        id: DEFAULT_FOCUS_RULE_ID.to_string(),
        name: "Focus".to_string(),
        enabled: true,
        mode: RuleMode::DuringFocus {
            include_breaks: false,
        },
        lock_level,
        domains: domains.into_iter().collect(),
        apps: apps.into_iter().collect(),
        preset_ids: Vec::new(),
        excluded_domains: Vec::new(),
        excluded_apps: Vec::new(),
        pending_unlock: None,
    }
}
