use std::collections::HashSet;

use hyperlock_core::blocker::normalize_domain;
use hyperlock_core::{BlockRule, RuleKind, RuleMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickPack {
    Social,
    VideoStreaming,
    News,
    Games,
}

impl QuickPack {
    pub const ALL: [Self; 4] = [Self::Social, Self::VideoStreaming, Self::News, Self::Games];

    pub fn label_for(self, lang: crate::i18n::Lang) -> &'static str {
        let s = crate::i18n::strings(lang);
        match self {
            Self::Social => s.pack_social,
            Self::VideoStreaming => s.pack_video,
            Self::News => s.pack_news,
            Self::Games => s.pack_games,
        }
    }

    pub fn entries(self) -> &'static [(RuleKind, &'static str)] {
        match self {
            Self::Social => &[
                (RuleKind::Domain, "x.com"),
                (RuleKind::Domain, "twitter.com"),
                (RuleKind::Domain, "instagram.com"),
                (RuleKind::Domain, "facebook.com"),
                (RuleKind::Domain, "tiktok.com"),
                (RuleKind::Domain, "reddit.com"),
                (RuleKind::Domain, "threads.net"),
            ],
            Self::VideoStreaming => &[
                (RuleKind::Domain, "youtube.com"),
                (RuleKind::Domain, "twitch.tv"),
                (RuleKind::Domain, "netflix.com"),
                (RuleKind::Domain, "kick.com"),
                (RuleKind::Domain, "primevideo.com"),
            ],
            Self::News => &[
                (RuleKind::Domain, "news.ycombinator.com"),
                (RuleKind::Domain, "bbc.com"),
                (RuleKind::Domain, "cnn.com"),
                (RuleKind::Domain, "elpais.com"),
                (RuleKind::Domain, "infobae.com"),
            ],
            Self::Games => &[
                (RuleKind::App, "steam"),
                (RuleKind::App, "epicgameslauncher"),
                (RuleKind::App, "riotclientservices"),
                (RuleKind::App, "robloxplayerbeta"),
                (RuleKind::Domain, "store.steampowered.com"),
            ],
        }
    }
}

/// Parses `.txt` or `.csv` rule lists supporting:
/// - `web,youtube.com` / `domain,youtube.com` / `app,discord`
/// - `web,youtube.com,blacklist` / `app,slack,allowlist`
/// - `web:youtube.com` / `app:discord`
/// - Plain single-value lines (`youtube.com` or `discord`) using `default_kind`
pub fn parse_rules_text(
    raw: &str,
    default_kind: RuleKind,
    default_mode: RuleMode,
) -> Vec<(RuleKind, String, RuleMode)> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }

        let (kind, pattern_raw, mode) = if trimmed.contains(',') {
            let parts: Vec<&str> = trimmed.split(',').map(str::trim).collect();
            let first_lower = parts.first().copied().unwrap_or("").to_lowercase();
            if matches!(first_lower.as_str(), "kind" | "type" | "tipo" | "rule_type") {
                continue;
            }
            let kind = match parse_rule_kind(&first_lower) {
                Some(k) => k,
                None => continue,
            };
            let pat = parts.get(1).copied().unwrap_or("");
            let mode = parts
                .get(2)
                .and_then(|m| parse_rule_mode(m))
                .unwrap_or(default_mode);
            (kind, pat, mode)
        } else if let Some((prefix, rest)) = trimmed.split_once(':') {
            let prefix_lower = prefix.trim().to_lowercase();
            if prefix_lower == "http" || prefix_lower == "https" {
                (RuleKind::Domain, trimmed, default_mode)
            } else if let Some(kind) = parse_rule_kind(&prefix_lower) {
                (kind, rest.trim(), default_mode)
            } else {
                (default_kind, trimmed, default_mode)
            }
        } else {
            (default_kind, trimmed, default_mode)
        };

        let normalized = match kind {
            RuleKind::Domain => match normalize_domain(pattern_raw) {
                Some(d) => d,
                None => continue,
            },
            RuleKind::App => {
                let cleaned = pattern_raw.trim().to_lowercase();
                if cleaned.is_empty() {
                    continue;
                }
                cleaned
            }
        };

        let mode_key = match mode {
            RuleMode::Blacklist => 0u8,
            RuleMode::Allowlist => 1u8,
        };
        let kind_key = match kind {
            RuleKind::Domain => 0u8,
            RuleKind::App => 1u8,
        };
        if seen.insert((kind_key, normalized.clone(), mode_key)) {
            out.push((kind, normalized, mode));
        }
    }

    out
}

pub fn format_rules_csv(rules: &[BlockRule]) -> String {
    let mut lines = Vec::with_capacity(rules.len() + 1);
    lines.push("kind,pattern,mode".to_string());
    for r in rules {
        let kind = match r.kind {
            RuleKind::Domain => "web",
            RuleKind::App => "app",
        };
        let mode = match r.mode {
            RuleMode::Blacklist => "blacklist",
            RuleMode::Allowlist => "allowlist",
        };
        lines.push(format!("{kind},{},{mode}", r.pattern));
    }
    lines.join("\n") + "\n"
}

fn parse_rule_kind(s: &str) -> Option<RuleKind> {
    match s.trim().to_lowercase().as_str() {
        "web" | "domain" | "dominio" | "site" | "url" => Some(RuleKind::Domain),
        "app" | "aplicacion" | "aplicación" | "process" => Some(RuleKind::App),
        _ => None,
    }
}

fn parse_rule_mode(s: &str) -> Option<RuleMode> {
    match s.trim().to_lowercase().as_str() {
        "blacklist" | "blocked" | "bloqueado" | "bloqueados" => Some(RuleMode::Blacklist),
        "allowlist" | "allowed" | "permitido" | "permitidos" => Some(RuleMode::Allowlist),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rules_supports_txt_csv_comments_and_deduplicates() {
        let input = r#"
# Comentario
kind,pattern,mode
web,https://www.youtube.com/watch?v=123,blacklist
domain,youtube.com
app,Discord,blacklist
web,docs.rs,allowlist
reddit.com
app:steam
"#;
        let parsed = parse_rules_text(input, RuleKind::Domain, RuleMode::Blacklist);
        assert_eq!(
            parsed,
            vec![
                (
                    RuleKind::Domain,
                    "youtube.com".to_string(),
                    RuleMode::Blacklist
                ),
                (RuleKind::App, "discord".to_string(), RuleMode::Blacklist),
                (RuleKind::Domain, "docs.rs".to_string(), RuleMode::Allowlist),
                (
                    RuleKind::Domain,
                    "reddit.com".to_string(),
                    RuleMode::Blacklist
                ),
                (RuleKind::App, "steam".to_string(), RuleMode::Blacklist),
            ]
        );
    }

    #[test]
    fn csv_export_roundtrips_cleanly() {
        let rules = vec![
            BlockRule {
                kind: RuleKind::Domain,
                pattern: "youtube.com".to_string(),
                mode: RuleMode::Blacklist,
            },
            BlockRule {
                kind: RuleKind::App,
                pattern: "discord".to_string(),
                mode: RuleMode::Allowlist,
            },
        ];
        let csv = format_rules_csv(&rules);
        let reparsed = parse_rules_text(&csv, RuleKind::Domain, RuleMode::Blacklist);
        assert_eq!(
            reparsed,
            vec![
                (
                    RuleKind::Domain,
                    "youtube.com".to_string(),
                    RuleMode::Blacklist
                ),
                (RuleKind::App, "discord".to_string(), RuleMode::Allowlist),
            ]
        );
    }

    #[test]
    fn quick_packs_have_valid_entries() {
        for pack in QuickPack::ALL {
            assert!(!pack.entries().is_empty());
        }
    }
}
