pub mod db;
pub mod rules;
pub mod settings;

use thiserror::Error;

pub use db::{
    default_db_path, BlockRuleRecord, Database, FrictionLogRecord, ListMode, NewBlockRule,
    NewFrictionLog, RuleType, SessionRecord,
};
pub use hyperlock_core::presets::{
    self, all_presets, build_rule_from_preset, find_preset, BlockingPreset, PresetCategory,
    SuggestedRuleMode,
};
pub use rules::{
    default_focus_rule_with_targets, BlockRule, PendingUnlock, QuotaSource, RuleMode,
    DEFAULT_FOCUS_RULE_ID,
};
pub use settings::{
    default_config_path, parse_hex_rgb, sanitize_device_id, validate_webhook_url, AppConfig,
    BubbleAnchor, BubblePlacement, CustomStateColors, EndOfFocusAction, IntegrationsConfig,
    LanguagePreference, MqttConfig, StartupState, StatePalette, StrictBreakBehavior, ThemeFamily,
    ThemeMode, ThemePreference, WebhookConfig,
};

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("TOML deserialization error: {0}")]
    TomlDeserialize(#[from] toml::de::Error),

    #[error("TOML serialization error: {0}")]
    TomlSerialize(#[from] toml::ser::Error),

    #[error("unable to resolve system directory: {0}")]
    MissingDirectory(&'static str),

    #[error("invalid data in config/database: {0}")]
    InvalidData(String),
}
