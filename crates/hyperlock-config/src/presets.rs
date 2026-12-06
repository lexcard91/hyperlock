use std::collections::HashSet;
use std::sync::LazyLock;

use hyperlock_core::blocking::{
    normalize_app_target, normalize_domain_target, BlockRule, QuotaSource, RuleMode,
};
use hyperlock_core::LockLevel;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PresetCategory {
    Adult,
    Gambling,
    Gaming,
    Shopping,
    News,
    Streaming,
    Trading,
    Social,
    Messaging,
    Dating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestedRuleMode {
    DuringFocus,
    Always,
    DetoxDays(u32),
    QuotaDaily {
        daily_minutes: u32,
        pass_duration_minutes: u32,
    },
}

impl SuggestedRuleMode {
    pub fn to_rule_mode(self, now_utc: i64) -> RuleMode {
        match self {
            Self::DuringFocus => RuleMode::DuringFocus,
            Self::Always => RuleMode::Always,
            Self::DetoxDays(days) => {
                let secs = i64::from(days.max(1)).saturating_mul(86_400);
                RuleMode::Detox {
                    ends_at_utc: now_utc.saturating_add(secs),
                }
            }
            Self::QuotaDaily {
                daily_minutes,
                pass_duration_minutes,
            } => RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes,
                    reset_hour: 4,
                },
                pass_duration_minutes: pass_duration_minutes.max(1),
                allow_during_breaks: false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockingPreset {
    pub id: &'static str,
    pub category: PresetCategory,
    pub name_es: &'static str,
    pub name_en: &'static str,
    pub description_es: &'static str,
    pub description_en: &'static str,
    pub suggested_mode: SuggestedRuleMode,
    pub suggested_lock_level: LockLevel,
    pub domains: &'static [&'static str],
    pub apps: &'static [&'static str],
}

fn parse_domain_list(raw: &'static str) -> &'static [&'static str] {
    let mut seen: HashSet<&'static str> = HashSet::new();
    let mut domains: Vec<&'static str> = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if seen.insert(trimmed) {
            domains.push(trimmed);
        }
    }
    Box::leak(domains.into_boxed_slice())
}

const GAMING_APPS: &[&str] = &[
    "steam",
    "steamwebhelper",
    "epicgameslauncher",
    "epicwebhelper",
    "riotclientservices",
    "riotclientux",
    "leagueclient",
    "valorant",
    "robloxplayerbeta",
    "battle.net",
    "blizzard",
    "eadesktop",
    "origin",
    "ubisoftconnect",
    "upc",
    "galaxyclient",
    "playnite",
    "minecraftlauncher",
    "prismlauncher",
    "curseforge",
    "overwolf",
    "genshinimpact",
    "starrail",
    "zenlesszonezero",
    "hoyoverseplay",
    "heroic",
    "lutris",
    "retroarch",
];

const MESSAGING_APPS: &[&str] = &[
    "whatsapp",
    "telegram",
    "discord",
    "discordptb",
    "discordcanary",
    "slack",
    "teams",
    "ms-teams",
    "messenger",
    "wechat",
    "line",
    "kakaotalk",
    "viber",
    "signal",
    "element",
    "guilded",
    "skype",
];

const STREAMING_APPS: &[&str] = &[
    "stremio",
    "plex",
    "plexmediaplayer",
    "kodi",
    "vlc",
    "mpv",
    "freetube",
    "obs64",
    "obs",
    "twitchstudio",
];

static ALL_PRESETS: LazyLock<[BlockingPreset; 10]> = LazyLock::new(|| {
    [
        BlockingPreset {
            id: "adult",
            category: PresetCategory::Adult,
            name_es: "Contenido adulto",
            name_en: "Adult content",
            description_es: "Tubos globales, cámaras en vivo, creadores, estudios y boorus.",
            description_en: "Global tube platforms, live cams, creators, studios, and boorus.",
            suggested_mode: SuggestedRuleMode::Always,
            suggested_lock_level: LockLevel::Level3,
            domains: parse_domain_list(include_str!("../data/presets/adult.txt")),
            apps: &[],
        },
        BlockingPreset {
            id: "gambling",
            category: PresetCategory::Gambling,
            name_es: "Apuestas",
            name_en: "Gambling",
            description_es: "Casas deportivas globales, casinos, cripto-casinos, póker y fantasy.",
            description_en:
                "Global sportsbooks, online & crypto casinos, poker rooms, and fantasy.",
            suggested_mode: SuggestedRuleMode::Always,
            suggested_lock_level: LockLevel::Level3,
            domains: parse_domain_list(include_str!("../data/presets/gambling.txt")),
            apps: &[],
        },
        BlockingPreset {
            id: "social",
            category: PresetCategory::Social,
            name_es: "Redes sociales",
            name_en: "Social media",
            description_es: "Redes occidentales, asiáticas, foros, feeds virales y microblogging.",
            description_en: "Western & Asian social networks, forums, viral feeds, and microblogs.",
            suggested_mode: SuggestedRuleMode::QuotaDaily {
                daily_minutes: 20,
                pass_duration_minutes: 10,
            },
            suggested_lock_level: LockLevel::Level2,
            domains: parse_domain_list(include_str!("../data/presets/social.txt")),
            apps: &[],
        },
        BlockingPreset {
            id: "gaming",
            category: PresetCategory::Gaming,
            name_es: "Videojuegos",
            name_en: "Gaming",
            description_es: "Tiendas, lanzadores PC, juegos de navegador, wikis, mods y esports.",
            description_en: "Storefronts, PC launchers, browser games, wikis, mods, and esports.",
            suggested_mode: SuggestedRuleMode::DuringFocus,
            suggested_lock_level: LockLevel::Level2,
            domains: parse_domain_list(include_str!("../data/presets/gaming.txt")),
            apps: GAMING_APPS,
        },
        BlockingPreset {
            id: "streaming",
            category: PresetCategory::Streaming,
            name_es: "Video y streaming",
            name_en: "Video & streaming",
            description_es: "YouTube, Twitch, Kick, SVOD/AVOD, anime y clientes de reproducción.",
            description_en:
                "YouTube, Twitch, Kick, SVOD/AVOD, anime platforms, and desktop players.",
            suggested_mode: SuggestedRuleMode::DuringFocus,
            suggested_lock_level: LockLevel::Level1,
            domains: parse_domain_list(include_str!("../data/presets/streaming.txt")),
            apps: STREAMING_APPS,
        },
        BlockingPreset {
            id: "shopping",
            category: PresetCategory::Shopping,
            name_es: "Compras compulsivas",
            name_en: "Shopping",
            description_es: "Marketplaces globales, fast-fashion, sneakers y subastas.",
            description_en: "Global marketplaces, fast fashion, sneaker resale, and auctions.",
            suggested_mode: SuggestedRuleMode::DetoxDays(7),
            suggested_lock_level: LockLevel::Level2,
            domains: parse_domain_list(include_str!("../data/presets/shopping.txt")),
            apps: &[],
        },
        BlockingPreset {
            id: "trading",
            category: PresetCategory::Trading,
            name_es: "Trading y cripto",
            name_en: "Trading & crypto",
            description_es: "Exchanges CEX/DEX, memecoins, brokers retail, predicción y trackers.",
            description_en:
                "CEX/DEX exchanges, memecoins, retail brokers, prediction, and trackers.",
            suggested_mode: SuggestedRuleMode::DetoxDays(7),
            suggested_lock_level: LockLevel::Level2,
            domains: parse_domain_list(include_str!("../data/presets/trading.txt")),
            apps: &[],
        },
        BlockingPreset {
            id: "news",
            category: PresetCategory::News,
            name_es: "Noticias y deportes",
            name_en: "News & sports",
            description_es: "Prensa global, agencias, agregadores y portales deportivos.",
            description_en: "Global press, wire agencies, aggregators, and sports media.",
            suggested_mode: SuggestedRuleMode::DuringFocus,
            suggested_lock_level: LockLevel::Level1,
            domains: parse_domain_list(include_str!("../data/presets/news.txt")),
            apps: &[],
        },
        BlockingPreset {
            id: "messaging",
            category: PresetCategory::Messaging,
            name_es: "Mensajería y chats",
            name_en: "Messaging & chats",
            description_es: "Clientes web y de escritorio de mensajería y comunidades.",
            description_en: "Web and desktop messaging clients and team/community chats.",
            suggested_mode: SuggestedRuleMode::DuringFocus,
            suggested_lock_level: LockLevel::Level1,
            domains: parse_domain_list(include_str!("../data/presets/messaging.txt")),
            apps: MESSAGING_APPS,
        },
        BlockingPreset {
            id: "dating",
            category: PresetCategory::Dating,
            name_es: "Citas",
            name_en: "Dating",
            description_es: "Plataformas y aplicaciones globales de citas.",
            description_en: "Global online dating platforms and apps.",
            suggested_mode: SuggestedRuleMode::QuotaDaily {
                daily_minutes: 20,
                pass_duration_minutes: 10,
            },
            suggested_lock_level: LockLevel::Level2,
            domains: parse_domain_list(include_str!("../data/presets/dating.txt")),
            apps: &[],
        },
    ]
});

pub fn all_presets() -> &'static [BlockingPreset] {
    &*ALL_PRESETS
}

pub fn find_preset(id: &str) -> Option<&'static BlockingPreset> {
    ALL_PRESETS.iter().find(|p| p.id == id)
}

pub fn merge_preset_into_rule(rule: &mut BlockRule, preset: &BlockingPreset) -> (usize, usize) {
    let mut existing_domains: HashSet<String> = rule
        .domains
        .iter()
        .map(|d| d.trim().to_ascii_lowercase())
        .collect();
    let mut added_domains = 0usize;
    for raw in preset.domains {
        if let Some(norm) = normalize_domain_target(raw) {
            if existing_domains.insert(norm.clone()) {
                rule.domains.push(norm);
                added_domains += 1;
            }
        }
    }
    if added_domains > 0 {
        rule.domains.sort();
    }

    let mut existing_apps: HashSet<String> = rule
        .apps
        .iter()
        .map(|a| a.trim().to_ascii_lowercase())
        .collect();
    let mut added_apps = 0usize;
    for raw in preset.apps {
        if let Some(norm) = normalize_app_target(raw) {
            if existing_apps.insert(norm.clone()) {
                rule.apps.push(norm);
                added_apps += 1;
            }
        }
    }
    if added_apps > 0 {
        rule.apps.sort();
    }

    (added_domains, added_apps)
}

pub fn build_rule_from_preset(
    preset: &BlockingPreset,
    rule_id: String,
    name: String,
    now_utc: i64,
) -> BlockRule {
    let clean_name = if name.trim().is_empty() {
        preset.name_en.to_string()
    } else {
        name.trim().to_string()
    };

    let mut rule = BlockRule {
        id: rule_id,
        name: clean_name,
        enabled: true,
        mode: preset.suggested_mode.to_rule_mode(now_utc),
        lock_level: preset.suggested_lock_level,
        domains: Vec::with_capacity(preset.domains.len()),
        apps: Vec::with_capacity(preset.apps.len()),
        pending_unlock: None,
    };
    merge_preset_into_rule(&mut rule, preset);
    rule.normalized()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_strict_valid_root_domain(domain: &str) -> bool {
        !domain.is_empty()
            && domain.len() <= 253
            && domain.is_ascii()
            && domain == domain.to_ascii_lowercase()
            && !domain.chars().any(|c| c.is_whitespace())
            && !domain.starts_with("http://")
            && !domain.starts_with("https://")
            && !domain.starts_with("www.")
            && !domain.contains('/')
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && !domain.starts_with('-')
            && !domain.ends_with('-')
            && !domain.contains("..")
            && domain
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
    }

    #[test]
    fn catalog_contains_ten_unique_presets_meeting_global_domain_thresholds() {
        let presets = all_presets();
        assert_eq!(presets.len(), 10);

        let mut ids = HashSet::new();
        let mut categories = HashSet::new();
        let mut total_domains = 0usize;

        for preset in presets {
            assert!(ids.insert(preset.id), "duplicate preset id: {}", preset.id);
            assert!(
                categories.insert(preset.category),
                "duplicate category: {:?}",
                preset.category
            );
            assert!(!preset.name_es.trim().is_empty());
            assert!(!preset.name_en.trim().is_empty());
            assert!(!preset.description_es.trim().is_empty());
            assert!(!preset.description_en.trim().is_empty());
            assert_eq!(find_preset(preset.id), Some(preset));

            let min_expected = match preset.category {
                PresetCategory::Adult => 150,
                PresetCategory::Gambling => 120,
                PresetCategory::Gaming => 80,
                PresetCategory::Shopping => 80,
                PresetCategory::News => 80,
                PresetCategory::Streaming => 70,
                PresetCategory::Trading => 70,
                PresetCategory::Social => 50,
                PresetCategory::Messaging => 35,
                PresetCategory::Dating => 35,
            };
            assert!(
                preset.domains.len() >= min_expected,
                "preset {} had {} domains, expected >= {}",
                preset.id,
                preset.domains.len(),
                min_expected
            );
            total_domains += preset.domains.len();
        }

        assert!(
            total_domains >= 750,
            "expected >= 750 total domains, got {total_domains}"
        );
        assert!(find_preset("gaming").expect("gaming").apps.len() >= 20);
        assert!(find_preset("messaging").expect("messaging").apps.len() >= 10);
        assert!(!find_preset("streaming").expect("streaming").apps.is_empty());
    }

    #[test]
    fn every_domain_in_every_preset_matches_strict_format_without_duplicates() {
        for preset in all_presets() {
            let mut seen = HashSet::new();
            for &domain in preset.domains {
                assert!(
                    is_strict_valid_root_domain(domain),
                    "invalid domain '{}' in preset '{}'",
                    domain,
                    preset.id
                );
                assert!(
                    seen.insert(domain),
                    "duplicate domain '{}' in preset '{}'",
                    domain,
                    preset.id
                );
            }
        }
    }

    #[test]
    fn merge_preset_into_rule_is_idempotent_and_deduplicates_case_insensitively() {
        let gaming = find_preset("gaming").expect("gaming preset");
        let mut rule = BlockRule {
            id: "r1".to_string(),
            name: "Work".to_string(),
            enabled: true,
            mode: RuleMode::DuringFocus,
            lock_level: LockLevel::Level2,
            domains: vec!["STEAMPOWERED.COM".to_string(), "example.com".to_string()],
            apps: vec!["STEAM".to_string()],
            pending_unlock: None,
        };

        let (added_d1, added_a1) = merge_preset_into_rule(&mut rule, gaming);
        assert_eq!(added_d1, gaming.domains.len() - 1);
        assert_eq!(added_a1, gaming.apps.len() - 1);

        let (added_d2, added_a2) = merge_preset_into_rule(&mut rule, gaming);
        assert_eq!((added_d2, added_a2), (0, 0));
    }

    #[test]
    fn build_rule_from_preset_maps_all_four_suggested_rule_modes() {
        let now = 1_700_000_000;

        let adult = find_preset("adult").expect("adult");
        let adult_rule = build_rule_from_preset(adult, "r-adult".into(), "Adult".into(), now);
        assert_eq!(adult_rule.mode, RuleMode::Always);
        assert_eq!(adult_rule.lock_level, LockLevel::Level3);
        assert_eq!(adult_rule.domains.len(), adult.domains.len());

        let social = find_preset("social").expect("social");
        let social_rule = build_rule_from_preset(social, "r-social".into(), "Social".into(), now);
        assert!(matches!(
            social_rule.mode,
            RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes: 20,
                    ..
                },
                pass_duration_minutes: 10,
                ..
            }
        ));
        assert_eq!(social_rule.lock_level, LockLevel::Level2);

        let shopping = find_preset("shopping").expect("shopping");
        let shop_rule = build_rule_from_preset(shopping, "r-shop".into(), "Shop".into(), now);
        assert_eq!(
            shop_rule.mode,
            RuleMode::Detox {
                ends_at_utc: now + 7 * 86_400
            }
        );
        assert_eq!(shop_rule.lock_level, LockLevel::Level2);

        let streaming = find_preset("streaming").expect("streaming");
        let stream_rule = build_rule_from_preset(streaming, "r-stream".into(), "Video".into(), now);
        assert_eq!(stream_rule.mode, RuleMode::DuringFocus);
        assert_eq!(stream_rule.lock_level, LockLevel::Level1);
    }
}
