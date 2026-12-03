pub use hyperlock_core::UserPresence;

const ACTIVE_IDLE_THRESHOLD_MS: u64 = 120_000;

const CURATED_READING_APPS: &[&str] = &[
    "chrome",
    "google-chrome",
    "google chrome",
    "msedge",
    "microsoft-edge",
    "microsoft edge",
    "firefox",
    "brave",
    "brave-browser",
    "brave browser",
    "arc",
    "zen",
    "safari",
    "acrobat",
    "acrord32",
    "sumatrapdf",
    "foxitpdfreader",
    "okular",
    "evince",
    "preview",
    "kindle",
    "calibre",
    "koreader",
    "obsidian",
    "notion",
    "logseq",
    "code",
    "zed",
    "cursor",
    "winword",
    "soffice",
];

fn normalize_app_token(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"');
    let base = trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(trimmed)
        .trim()
        .to_ascii_lowercase();
    base.strip_suffix(".exe")
        .or_else(|| base.strip_suffix(".app"))
        .or_else(|| base.strip_suffix(".bin"))
        .unwrap_or(&base)
        .to_string()
}

fn is_reading_app(foreground_app: Option<&str>, extra_allowed_apps: &[String]) -> bool {
    let Some(raw) = foreground_app else {
        return false;
    };
    let token = normalize_app_token(raw);
    if token.is_empty() {
        return false;
    }
    if CURATED_READING_APPS.contains(&token.as_str()) {
        return true;
    }
    extra_allowed_apps.iter().any(|entry| {
        let allowed = normalize_app_token(entry);
        !allowed.is_empty() && (token == allowed || token.contains(&allowed))
    })
}

/// Pure, privacy-preserving classifier for local user presence based solely on
/// transient in-RAM OS signals (idle duration, session lock state, and foreground app base name).
pub fn classify_presence(
    idle_ms: Option<u64>,
    session_locked: Option<bool>,
    foreground_app: Option<&str>,
    max_reading_idle_mins: u32,
    extra_allowed_apps: &[String],
) -> UserPresence {
    if session_locked == Some(true) {
        return UserPresence::Away;
    }

    let Some(ms) = idle_ms else {
        return UserPresence::Active;
    };

    if ms <= ACTIVE_IDLE_THRESHOLD_MS {
        return UserPresence::Active;
    }

    let max_reading_idle_ms = u64::from(max_reading_idle_mins.max(1)).saturating_mul(60_000);
    if ms <= max_reading_idle_ms && is_reading_app(foreground_app, extra_allowed_apps) {
        return UserPresence::PassiveReading;
    }

    UserPresence::Away
}

#[cfg(test)]
mod tests {
    use super::{classify_presence, UserPresence};

    #[test]
    fn locked_session_always_classifies_as_away() {
        assert_eq!(
            classify_presence(Some(100), Some(true), Some("obsidian.exe"), 10, &[]),
            UserPresence::Away
        );
        assert_eq!(
            classify_presence(None, Some(true), Some("chrome"), 10, &[]),
            UserPresence::Away
        );
    }

    #[test]
    fn recent_input_or_unavailable_idle_is_active() {
        assert_eq!(
            classify_presence(Some(500), Some(false), Some("explorer.exe"), 10, &[]),
            UserPresence::Active
        );
        assert_eq!(
            classify_presence(Some(120_000), Some(false), None, 10, &[]),
            UserPresence::Active
        );
        assert_eq!(
            classify_presence(None, Some(false), None, 10, &[]),
            UserPresence::Active
        );
    }

    #[test]
    fn curated_reader_or_browser_or_extra_app_within_window_is_passive_reading() {
        assert_eq!(
            classify_presence(Some(300_000), Some(false), Some("SumatraPDF.exe"), 10, &[]),
            UserPresence::PassiveReading
        );
        assert_eq!(
            classify_presence(
                Some(600_000),
                None,
                Some("/Applications/Firefox.app"),
                10,
                &[]
            ),
            UserPresence::PassiveReading
        );
        assert_eq!(
            classify_presence(
                Some(240_000),
                Some(false),
                Some("zathura"),
                10,
                &["zathura".to_string()]
            ),
            UserPresence::PassiveReading
        );
    }

    #[test]
    fn unknown_app_or_exceeded_idle_limit_is_away() {
        // Unknown desktop/shell app past 2 min -> Away
        assert_eq!(
            classify_presence(Some(180_000), Some(false), Some("explorer.exe"), 10, &[]),
            UserPresence::Away
        );
        assert_eq!(
            classify_presence(Some(180_000), Some(false), None, 10, &[]),
            UserPresence::Away
        );
        // Even a curated PDF reader past max_reading_idle_mins (10m) -> Away
        assert_eq!(
            classify_presence(Some(600_001), Some(false), Some("SumatraPDF.exe"), 10, &[]),
            UserPresence::Away
        );
    }
}
