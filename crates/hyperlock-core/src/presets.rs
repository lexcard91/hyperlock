use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::blocking::{BlockRule, QuotaSource, RuleMode};
use crate::LockLevel;

pub const PRESETS_ENV_VAR: &str = "HYPERLOCK_PRESETS_DIR";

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
            Self::DuringFocus => RuleMode::DuringFocus {
                include_breaks: false,
            },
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

fn parse_domain_strings(raw: &str) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut domains: Vec<String> = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if seen.insert(trimmed.to_string()) {
            domains.push(trimmed.to_string());
        }
    }
    domains
}

fn resolve_presets_dir_with(
    env_dir: Option<&Path>,
    exe_dir: Option<&Path>,
    manifest_presets_dir: &Path,
) -> Option<PathBuf> {
    if let Some(dir) = env_dir {
        if !dir.as_os_str().is_empty() && dir.is_dir() {
            return Some(dir.to_path_buf());
        }
    }

    if let Some(exe) = exe_dir {
        let alongside = exe.join("presets");
        if alongside.is_dir() {
            return Some(alongside);
        }

        if let Some(parent) = exe.parent() {
            let unix_share = parent.join("share").join("hyperlock").join("presets");
            if unix_share.is_dir() {
                return Some(unix_share);
            }

            let macos_resources = parent.join("Resources").join("presets");
            if macos_resources.is_dir() {
                return Some(macos_resources);
            }
        }
    }

    if manifest_presets_dir.is_dir() {
        return Some(manifest_presets_dir.to_path_buf());
    }

    None
}

fn resolve_presets_dir() -> Option<PathBuf> {
    let env_dir = std::env::var_os(PRESETS_ENV_VAR).map(PathBuf::from);
    let exe_path = std::env::current_exe().ok();
    let exe_dir = exe_path.as_deref().and_then(Path::parent);
    let manifest_dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/data/presets"));
    resolve_presets_dir_with(env_dir.as_deref(), exe_dir, manifest_dir)
}

fn load_preset_domain_vec(presets_dir: Option<&Path>, preset_id: &str) -> Vec<String> {
    let Some(dir) = presets_dir else {
        eprintln!("hyperlock-core: presets directory not found; preset '{preset_id}' loaded empty");
        return Vec::new();
    };

    let path = dir.join(format!("{preset_id}.txt"));
    match fs::read_to_string(&path) {
        Ok(contents) => parse_domain_strings(&contents),
        Err(err) => {
            eprintln!(
                "hyperlock-core: failed to read preset file '{}': {err}; loading empty list",
                path.display()
            );
            Vec::new()
        }
    }
}

fn load_preset_domains(presets_dir: Option<&Path>, preset_id: &str) -> &'static [&'static str] {
    let strings = load_preset_domain_vec(presets_dir, preset_id);
    if strings.is_empty() {
        return &[];
    }
    let leaked: Vec<&'static str> = strings
        .into_iter()
        .map(|s| -> &'static str { Box::leak(s.into_boxed_str()) })
        .collect();
    Box::leak(leaked.into_boxed_slice())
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
    let presets_dir = resolve_presets_dir();
    let dir = presets_dir.as_deref();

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
            domains: load_preset_domains(dir, "adult"),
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
            domains: load_preset_domains(dir, "gambling"),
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
            domains: load_preset_domains(dir, "social"),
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
            domains: load_preset_domains(dir, "gaming"),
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
            domains: load_preset_domains(dir, "streaming"),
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
            domains: load_preset_domains(dir, "shopping"),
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
            domains: load_preset_domains(dir, "trading"),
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
            domains: load_preset_domains(dir, "news"),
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
            domains: load_preset_domains(dir, "messaging"),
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
            domains: load_preset_domains(dir, "dating"),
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

    BlockRule {
        id: rule_id,
        name: clean_name,
        enabled: true,
        mode: preset.suggested_mode.to_rule_mode(now_utc),
        lock_level: preset.suggested_lock_level,
        domains: Vec::new(),
        apps: Vec::new(),
        preset_ids: vec![preset.id.to_string()],
        excluded_domains: Vec::new(),
        excluded_apps: Vec::new(),
        pending_unlock: None,
    }
    .normalized()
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
    fn attach_preset_to_rule_is_idempotent_and_preserves_manual_targets() {
        let mut rule = BlockRule {
            id: "r1".to_string(),
            name: "Work".to_string(),
            enabled: true,
            mode: RuleMode::DuringFocus {
                include_breaks: false,
            },
            lock_level: LockLevel::Level2,
            domains: vec!["example.com".to_string()],
            apps: vec!["customapp".to_string()],
            preset_ids: Vec::new(),
            excluded_domains: Vec::new(),
            excluded_apps: Vec::new(),
            pending_unlock: None,
        };

        assert!(crate::blocking::attach_preset_to_rule(&mut rule, "gaming"));
        assert!(!crate::blocking::attach_preset_to_rule(&mut rule, "GAMING"));
        assert_eq!(rule.preset_ids, vec!["gaming"]);
        assert_eq!(rule.domains, vec!["example.com"]);
        assert_eq!(rule.apps, vec!["customapp"]);

        let resolved = crate::blocking::resolve_rule_targets(&rule);
        assert!(resolved.domains.contains("steampowered.com"));
        assert!(resolved.domains.contains("example.com"));
        assert!(resolved.apps.contains("steam"));
        assert!(resolved.apps.contains("customapp"));
    }

    #[test]
    fn build_rule_from_preset_maps_all_four_suggested_rule_modes() {
        let now = 1_700_000_000;

        let adult = find_preset("adult").expect("adult");
        let adult_rule = build_rule_from_preset(adult, "r-adult".into(), "Adult".into(), now);
        assert_eq!(adult_rule.mode, RuleMode::Always);
        assert_eq!(adult_rule.lock_level, LockLevel::Level3);
        assert_eq!(adult_rule.preset_ids, vec!["adult"]);
        assert!(adult_rule.domains.is_empty());
        assert!(adult_rule.apps.is_empty());
        assert_eq!(
            crate::blocking::resolve_rule_targets(&adult_rule)
                .domains
                .len(),
            adult.domains.len()
        );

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
        assert_eq!(social_rule.preset_ids, vec!["social"]);

        let shopping = find_preset("shopping").expect("shopping");
        let shop_rule = build_rule_from_preset(shopping, "r-shop".into(), "Shop".into(), now);
        assert_eq!(
            shop_rule.mode,
            RuleMode::Detox {
                ends_at_utc: now + 7 * 86_400
            }
        );
        assert_eq!(shop_rule.lock_level, LockLevel::Level2);
        assert_eq!(shop_rule.preset_ids, vec!["shopping"]);

        let streaming = find_preset("streaming").expect("streaming");
        let stream_rule = build_rule_from_preset(streaming, "r-stream".into(), "Video".into(), now);
        assert_eq!(
            stream_rule.mode,
            RuleMode::DuringFocus {
                include_breaks: false,
            }
        );
        assert_eq!(stream_rule.lock_level, LockLevel::Level1);
        assert_eq!(stream_rule.preset_ids, vec!["streaming"]);
    }

    #[test]
    fn loads_external_presets_dir_with_priority_and_safe_fallback_on_missing_file() {
        let base = std::env::temp_dir().join(format!(
            "hyperlock_presets_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let env_presets = base.join("custom_env_presets");
        let exe_dir = base.join("bin");
        let alongside_presets = exe_dir.join("presets");
        let share_presets = base.join("share").join("hyperlock").join("presets");
        let manifest_presets = base.join("manifest_presets");

        fs::create_dir_all(&env_presets).expect("create env presets dir");
        fs::create_dir_all(&alongside_presets).expect("create exe presets dir");
        fs::create_dir_all(&share_presets).expect("create share presets dir");
        fs::create_dir_all(&manifest_presets).expect("create manifest presets dir");

        fs::write(
            alongside_presets.join("custom.txt"),
            "# comment line\n\nexample.com\n  reddit.com  \nexample.com\n",
        )
        .expect("write external preset file");

        // Priority 1: env override wins when present
        assert_eq!(
            resolve_presets_dir_with(Some(&env_presets), Some(&exe_dir), &manifest_presets),
            Some(env_presets.clone())
        );

        // Priority 2: <exe_dir>/presets wins when env is absent or non-existent
        let missing_dir = base.join("does_not_exist");
        assert_eq!(
            resolve_presets_dir_with(Some(&missing_dir), Some(&exe_dir), &manifest_presets),
            Some(alongside_presets.clone())
        );

        // Priority 3: <exe_dir>/../share/hyperlock/presets when <exe_dir>/presets missing
        fs::remove_dir_all(&alongside_presets).expect("remove alongside presets");
        assert_eq!(
            resolve_presets_dir_with(None, Some(&exe_dir), &manifest_presets),
            Some(share_presets.clone())
        );

        // Re-create alongside_presets to test reading file contents & fallback when file missing
        fs::create_dir_all(&alongside_presets).expect("recreate alongside presets");
        fs::write(
            alongside_presets.join("social.txt"),
            "# Social test\nx.com\ninstagram.com\nx.com\n",
        )
        .expect("write social.txt");

        let loaded = load_preset_domain_vec(Some(&alongside_presets), "social");
        assert_eq!(
            loaded,
            vec!["x.com".to_string(), "instagram.com".to_string()]
        );

        // Missing file or missing directory must safely return empty Vec without panic
        let missing_file = load_preset_domain_vec(Some(&alongside_presets), "nonexistent_cat");
        assert!(missing_file.is_empty());
        let no_dir = load_preset_domain_vec(None, "social");
        assert!(no_dir.is_empty());

        let _ = fs::remove_dir_all(&base);
    }
}
