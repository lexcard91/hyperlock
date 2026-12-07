use std::collections::BTreeSet;

use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::LockLevel;

pub const CHALLENGE_LEN: usize = 40;
pub const L1_WAIT_SECS: u64 = 10;
pub const L3_WAIT_SECS: u64 = 180;
const CHALLENGE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleKind {
    Domain,
    App,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleMode {
    Blacklist,
    Allowlist,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockRule {
    pub kind: RuleKind,
    pub pattern: String,
    pub mode: RuleMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockDecision {
    Allowed,
    Blocked {
        matched_pattern: Option<String>,
        target: String,
    },
}

#[derive(Debug, Clone, Default)]
pub struct BlockerEngine {
    rules: Vec<BlockRule>,
}

impl BlockerEngine {
    pub fn new(rules: Vec<BlockRule>) -> Self {
        let normalized = rules
            .into_iter()
            .filter_map(|rule| {
                let pattern = match rule.kind {
                    RuleKind::Domain => normalize_domain(&rule.pattern)?,
                    RuleKind::App => {
                        let trimmed = rule.pattern.trim().to_lowercase();
                        let stripped = strip_exe_suffix(&trimmed);
                        if stripped.is_empty() {
                            return None;
                        }
                        stripped.to_string()
                    }
                };
                Some(BlockRule {
                    kind: rule.kind,
                    pattern,
                    mode: rule.mode,
                })
            })
            .collect();
        Self { rules: normalized }
    }

    pub fn rules(&self) -> &[BlockRule] {
        &self.rules
    }

    /// Returns unique blacklisted domains ready to be passed to `hyperlock-helper apply --domains ...`.
    pub fn blacklisted_domains(&self) -> Vec<String> {
        let mut unique = BTreeSet::new();
        for rule in &self.rules {
            if rule.kind == RuleKind::Domain && rule.mode == RuleMode::Blacklist {
                unique.insert(rule.pattern.clone());
            }
        }
        unique.into_iter().collect()
    }

    pub fn is_domain_blocked(&self, domain: &str, lock_level: LockLevel) -> bool {
        let Some(normalized) = normalize_domain(domain) else {
            return false;
        };

        // Level 1 (Deny > Allow): explicit blacklist blocks always win regardless of allowlist/level.
        let in_blacklist = self.rules.iter().any(|rule| {
            rule.kind == RuleKind::Domain
                && rule.mode == RuleMode::Blacklist
                && domain_matches(&normalized, &rule.pattern)
        });
        if in_blacklist {
            return true;
        }

        // Level 2 & Level 3: only L3 vault enforces the strict allowlist on remaining domains.
        match lock_level {
            LockLevel::Level1 | LockLevel::Level2 => false,
            LockLevel::Level3 => !self.rules.iter().any(|rule| {
                rule.kind == RuleKind::Domain
                    && rule.mode == RuleMode::Allowlist
                    && domain_matches(&normalized, &rule.pattern)
            }),
        }
    }

    pub fn is_window_allowlisted(&self, app_name: &str, window_title: &str) -> bool {
        let app_lower = app_name.trim().to_lowercase();
        let title_lower = window_title.trim().to_lowercase();
        self.rules
            .iter()
            .filter(|r| r.mode == RuleMode::Allowlist)
            .any(|r| rule_matches_window(r, &app_lower, &title_lower))
    }

    pub fn evaluate_window(
        &self,
        app_name: &str,
        window_title: &str,
        lock_level: LockLevel,
    ) -> BlockDecision {
        let app_lower = app_name.trim().to_lowercase();
        let title_lower = window_title.trim().to_lowercase();

        // Hyperlock itself must never be blocked so the user can always interact with the cockpit/curtain.
        if app_lower.contains("hyperlock") || title_lower.contains("hyperlock") {
            return BlockDecision::Allowed;
        }

        // Level 1 (Deny > Allow): check explicit blacklist blocks BEFORE consulting any allowlist.
        if let Some(rule) = self
            .rules
            .iter()
            .filter(|r| r.mode == RuleMode::Blacklist)
            .find(|r| rule_matches_window(r, &app_lower, &title_lower))
        {
            let target = if !app_name.trim().is_empty() {
                app_name.trim().to_string()
            } else {
                rule.pattern.clone()
            };
            return BlockDecision::Blocked {
                matched_pattern: Some(rule.pattern.clone()),
                target,
            };
        }

        // Level 2 & Level 3: L3 vault applies allowlist only to targets not explicitly denied.
        match lock_level {
            LockLevel::Level1 | LockLevel::Level2 => BlockDecision::Allowed,
            LockLevel::Level3 => {
                if self.is_window_allowlisted(app_name, window_title) {
                    BlockDecision::Allowed
                } else {
                    let target = if !app_name.trim().is_empty() {
                        app_name.trim().to_string()
                    } else if !window_title.trim().is_empty() {
                        window_title.trim().to_string()
                    } else {
                        "Unknown Application".to_string()
                    };
                    BlockDecision::Blocked {
                        matched_pattern: None,
                        target,
                    }
                }
            }
        }
    }
}

pub fn generate_challenge() -> String {
    let mut rng = rand::thread_rng();
    generate_challenge_with_rng(&mut rng)
}

pub fn generate_challenge_with_rng<R: Rng>(rng: &mut R) -> String {
    (0..CHALLENGE_LEN)
        .map(|_| {
            let idx = rng.gen_range(0..CHALLENGE_ALPHABET.len());
            char::from(CHALLENGE_ALPHABET[idx])
        })
        .collect()
}

pub fn verify_challenge(expected: &str, attempt: &str) -> bool {
    expected.len() == CHALLENGE_LEN && expected == attempt.trim()
}

pub fn can_unlock_level1(elapsed_wait_secs: u64, reason: &str) -> bool {
    elapsed_wait_secs >= L1_WAIT_SECS && !reason.trim().is_empty()
}

pub fn can_unlock_level2(expected_challenge: &str, attempt: &str) -> bool {
    verify_challenge(expected_challenge, attempt)
}

pub fn can_unlock_level3(elapsed_wait_secs: u64) -> bool {
    elapsed_wait_secs >= L3_WAIT_SECS
}

pub fn normalize_domain(raw: &str) -> Option<String> {
    let mut value = raw.trim().to_lowercase();
    if value.is_empty() {
        return None;
    }
    if let Some(stripped) = value.strip_prefix("https://") {
        value = stripped.to_string();
    } else if let Some(stripped) = value.strip_prefix("http://") {
        value = stripped.to_string();
    }
    if let Some((host, _)) = value.split_once('/') {
        value = host.to_string();
    }
    if let Some((host, _)) = value.split_once(':') {
        value = host.to_string();
    }
    let value = value.trim_start_matches("www.").trim_end_matches('.');
    if value.is_empty()
        || !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return None;
    }
    Some(value.to_string())
}

fn domain_matches(candidate: &str, rule_domain: &str) -> bool {
    candidate == rule_domain || candidate.ends_with(&format!(".{rule_domain}"))
}

pub(crate) fn strip_exe_suffix(value: &str) -> &str {
    value.strip_suffix(".exe").unwrap_or(value)
}

fn rule_matches_window(rule: &BlockRule, app_lower: &str, title_lower: &str) -> bool {
    match rule.kind {
        RuleKind::App => {
            let pat_stem = strip_exe_suffix(&rule.pattern);
            let app_stem = strip_exe_suffix(app_lower);
            !pat_stem.is_empty()
                && (app_stem.contains(pat_stem)
                    || app_lower.contains(pat_stem)
                    || contains_token(title_lower, pat_stem))
        }
        RuleKind::Domain => {
            contains_token(title_lower, &rule.pattern) || contains_token(app_lower, &rule.pattern)
        }
    }
}

pub(crate) fn contains_token(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut start = 0;
    while let Some(offset) = haystack[start..].find(needle) {
        let match_start = start + offset;
        let match_end = match_start + needle.len();

        let prev_ok = match haystack[..match_start].chars().next_back() {
            None => true,
            Some(ch) => !ch.is_ascii_alphanumeric() && ch != '-',
        };
        let next_ok = match haystack[match_end..].chars().next() {
            None => true,
            Some(ch) => !ch.is_ascii_alphanumeric() && ch != '-',
        };

        if prev_ok && next_ok {
            return true;
        }
        start = match_end;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn sample_engine() -> BlockerEngine {
        BlockerEngine::new(vec![
            BlockRule {
                kind: RuleKind::Domain,
                pattern: "https://www.YouTube.com/watch?v=123".to_string(),
                mode: RuleMode::Blacklist,
            },
            BlockRule {
                kind: RuleKind::Domain,
                pattern: "x.com".to_string(),
                mode: RuleMode::Blacklist,
            },
            BlockRule {
                kind: RuleKind::App,
                pattern: "discord".to_string(),
                mode: RuleMode::Blacklist,
            },
            BlockRule {
                kind: RuleKind::App,
                pattern: "code".to_string(),
                mode: RuleMode::Allowlist,
            },
            BlockRule {
                kind: RuleKind::Domain,
                pattern: "docs.rs".to_string(),
                mode: RuleMode::Allowlist,
            },
        ])
    }

    #[test]
    fn blacklist_and_allowlist_rules_across_lock_levels() {
        let engine = sample_engine();

        assert_eq!(
            engine.blacklisted_domains(),
            vec!["x.com".to_string(), "youtube.com".to_string()]
        );

        // Domain matching in L1/L2
        assert!(engine.is_domain_blocked("www.youtube.com", LockLevel::Level1));
        assert!(engine.is_domain_blocked("m.youtube.com", LockLevel::Level2));
        assert!(!engine.is_domain_blocked("docs.rs", LockLevel::Level1));
        assert!(!engine.is_domain_blocked("rust-lang.org", LockLevel::Level2));

        // L3 strict allowlist blocks non-allowlisted domains
        assert!(engine.is_domain_blocked("rust-lang.org", LockLevel::Level3));
        assert!(!engine.is_domain_blocked("docs.rs", LockLevel::Level3));

        // Window matching in L1/L2
        assert!(matches!(
            engine.evaluate_window("Discord", "General - Discord", LockLevel::Level1),
            BlockDecision::Blocked { .. }
        ));
        assert!(matches!(
            engine.evaluate_window(
                "firefox",
                "Watch videos - youtube.com - Mozilla Firefox",
                LockLevel::Level2
            ),
            BlockDecision::Blocked { .. }
        ));
        // Token boundary prevents false positive on "box.com" for "x.com"
        assert_eq!(
            engine.evaluate_window("firefox", "box.com - Mozilla Firefox", LockLevel::Level1),
            BlockDecision::Allowed
        );
        // Allowed app in L1/L2
        assert_eq!(
            engine.evaluate_window("spotify", "Chill Beats", LockLevel::Level2),
            BlockDecision::Allowed
        );

        // L3 strict allowlist blocks spotify, allows VS Code and docs.rs
        assert!(matches!(
            engine.evaluate_window("spotify", "Chill Beats", LockLevel::Level3),
            BlockDecision::Blocked { .. }
        ));
        assert_eq!(
            engine.evaluate_window("code", "main.rs - hyperlock", LockLevel::Level3),
            BlockDecision::Allowed
        );
        assert_eq!(
            engine.evaluate_window("firefox", "iced - docs.rs", LockLevel::Level3),
            BlockDecision::Allowed
        );
        // Hyperlock itself is always allowed even in Level3
        assert_eq!(
            engine.evaluate_window("hyperlock", "Focus Cockpit", LockLevel::Level3),
            BlockDecision::Allowed
        );
    }

    #[test]
    fn explicit_blacklist_overrides_allowlist_across_all_lock_levels() {
        let overlapping = BlockerEngine::new(vec![
            BlockRule {
                kind: RuleKind::App,
                pattern: "discord.exe".to_string(),
                mode: RuleMode::Blacklist,
            },
            BlockRule {
                kind: RuleKind::App,
                pattern: "discord".to_string(),
                mode: RuleMode::Allowlist,
            },
            BlockRule {
                kind: RuleKind::Domain,
                pattern: "youtube.com".to_string(),
                mode: RuleMode::Blacklist,
            },
            BlockRule {
                kind: RuleKind::Domain,
                pattern: "youtube.com".to_string(),
                mode: RuleMode::Allowlist,
            },
        ]);

        for level in [LockLevel::Level1, LockLevel::Level2, LockLevel::Level3] {
            assert!(overlapping.is_domain_blocked("youtube.com", level));
            assert!(matches!(
                overlapping.evaluate_window("Discord", "General", level),
                BlockDecision::Blocked { .. }
            ));
            assert!(matches!(
                overlapping.evaluate_window("Discord.exe", "General", level),
                BlockDecision::Blocked { .. }
            ));
        }
    }

    #[test]
    fn challenge_generator_and_friction_unlock_rules() {
        let mut rng = StdRng::seed_from_u64(42);
        let challenge = generate_challenge_with_rng(&mut rng);
        assert_eq!(challenge.len(), 40);
        assert!(challenge.chars().all(|c| c.is_ascii_alphanumeric()));
        assert!(!challenge.contains(['0', 'O', '1', 'I', 'l']));

        assert!(can_unlock_level2(&challenge, &challenge));
        assert!(can_unlock_level2(&challenge, &format!(" {challenge} ")));
        assert!(!can_unlock_level2(&challenge, "wrong"));
        assert!(!can_unlock_level2("short", "short"));

        // L1 requires 10s AND non-empty reason
        assert!(!can_unlock_level1(9, "Need docs"));
        assert!(!can_unlock_level1(10, "   "));
        assert!(can_unlock_level1(10, "Need docs"));

        // L3 requires 180s
        assert!(!can_unlock_level3(179));
        assert!(can_unlock_level3(180));
    }
}
