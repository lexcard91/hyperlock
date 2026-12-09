use std::fs;
use std::path::{Path, PathBuf};

use hyperlock_core::LockLevel;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::rules::{default_focus_rule_with_targets, BlockRule, RuleMode, DEFAULT_FOCUS_RULE_ID};
use crate::ConfigError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
    Paper,
    Midnight,
    Nord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeFamily {
    #[default]
    Neutral,
    Paper,
    Nord,
    Midnight,
}

impl ThemePreference {
    pub fn family(self) -> ThemeFamily {
        match self {
            Self::System | Self::Light | Self::Dark => ThemeFamily::Neutral,
            Self::Paper => ThemeFamily::Paper,
            Self::Nord => ThemeFamily::Nord,
            Self::Midnight => ThemeFamily::Midnight,
        }
    }

    /// Maps a family + mode back into a backward-compatible `ThemePreference` value.
    pub fn from_family_and_mode(family: ThemeFamily, mode: ThemeMode) -> Self {
        match family {
            ThemeFamily::Neutral => match mode {
                ThemeMode::System => Self::System,
                ThemeMode::Light => Self::Light,
                ThemeMode::Dark => Self::Dark,
            },
            ThemeFamily::Paper => Self::Paper,
            ThemeFamily::Nord => Self::Nord,
            ThemeFamily::Midnight => Self::Midnight,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndOfFocusAction {
    #[default]
    AskInPill,
    AutoBreak,
    AutoFlow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatePalette {
    #[default]
    Standard,
    Heatmap,
    TrafficLight,
    Monochrome,
    Rainbow,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomStateColors {
    pub focus: String,
    pub flow: String,
    pub break_color: String,
    pub paused: String,
}

impl Default for CustomStateColors {
    fn default() -> Self {
        Self {
            focus: "#3B82F6".to_string(),
            flow: "#8B5CF6".to_string(),
            break_color: "#10B981".to_string(),
            paused: "#D97706".to_string(),
        }
    }
}

impl CustomStateColors {
    pub fn resolve_focus_rgb(&self) -> (u8, u8, u8) {
        parse_hex_rgb(&self.focus).unwrap_or((13, 148, 136))
    }

    pub fn resolve_flow_rgb(&self) -> (u8, u8, u8) {
        parse_hex_rgb(&self.flow).unwrap_or((124, 58, 237))
    }

    pub fn resolve_break_rgb(&self) -> (u8, u8, u8) {
        parse_hex_rgb(&self.break_color).unwrap_or((16, 185, 129))
    }

    pub fn resolve_paused_rgb(&self) -> (u8, u8, u8) {
        parse_hex_rgb(&self.paused).unwrap_or((217, 119, 6))
    }
}

/// Parses `#RRGGBB` or `RRGGBB` safely without panicking on partial/invalid inputs.
pub fn parse_hex_rgb(raw: &str) -> Option<(u8, u8, u8)> {
    let hex = raw.trim().strip_prefix('#').unwrap_or_else(|| raw.trim());
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguagePreference {
    #[default]
    System,
    Es,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BubbleAnchor {
    TopLeft,
    TopCenter,
    #[default]
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl BubbleAnchor {
    pub const ALL: [Self; 6] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    pub const fn default_for_os() -> Self {
        if cfg!(target_os = "macos") {
            Self::TopRight
        } else {
            Self::BottomRight
        }
    }
}

impl<'de> serde::Deserialize<'de> for BubbleAnchor {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        let normalized = raw.trim().to_ascii_lowercase();
        let mapped = match normalized.as_str() {
            "top_left" => Self::TopLeft,
            "top_center" => Self::TopCenter,
            "top_right" => Self::TopRight,
            "bottom_left" | "middle_left" => Self::BottomLeft,
            "bottom_center" => Self::BottomCenter,
            "bottom_right" | "middle_right" => Self::BottomRight,
            "auto" => Self::default_for_os(),
            _ => Self::default(),
        };
        Ok(mapped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BubblePlacement {
    Anchor(BubbleAnchor),
    Free { x: f32, y: f32 },
}

impl Default for BubblePlacement {
    fn default() -> Self {
        Self::Anchor(BubbleAnchor::TopRight)
    }
}

fn default_webhook_events() -> Vec<String> {
    vec![
        "focus_started".to_string(),
        "flow_entered".to_string(),
        "break_started".to_string(),
        "session_completed".to_string(),
        "session_stopped".to_string(),
    ]
}

/// Validates that a webhook endpoint URL uses `http://` or `https://` with a non-empty host and no whitespace.
pub fn validate_webhook_url(raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Webhook URL is empty".to_string());
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err("Webhook URL cannot contain spaces".to_string());
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or_else(|| "Webhook URL must start with http:// or https://".to_string())?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.starts_with(':') {
        return Err("Webhook URL is missing a valid host".to_string());
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebhookConfig {
    pub enabled: bool,
    pub url: String,
    pub auth_header: Option<String>,
    #[serde(default = "default_webhook_events")]
    pub events: Vec<String>,
}

impl Default for WebhookConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            url: String::new(),
            auth_header: None,
            events: default_webhook_events(),
        }
    }
}

impl WebhookConfig {
    pub fn allows_event(&self, event_name: &str) -> bool {
        self.events.iter().any(|e| e == event_name)
    }

    pub fn set_event_enabled(&mut self, event_name: &str, enabled: bool) {
        if enabled {
            if !self.allows_event(event_name) {
                self.events.push(event_name.to_string());
            }
        } else {
            self.events.retain(|e| e != event_name);
        }
    }

    pub fn sanitized_bearer_header(&self) -> Option<String> {
        let token = self.auth_header.as_deref()?.trim();
        if token.is_empty() {
            return None;
        }
        if token.len() >= 7 && token[..7].eq_ignore_ascii_case("bearer ") {
            let suffix = token[7..].trim();
            if suffix.is_empty() {
                None
            } else {
                Some(format!("Bearer {suffix}"))
            }
        } else {
            Some(format!("Bearer {token}"))
        }
    }
}

/// Sanitizes an arbitrary hostname or identifier strictly to lowercase `[a-z0-9_-]` for MQTT topics & HA discovery.
pub fn sanitize_device_id(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_underscore = false;
    for ch in raw.trim().chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() || lower == '-' {
            out.push(lower);
            prev_underscore = false;
        } else if lower == '_' || !out.is_empty() {
            if !prev_underscore {
                out.push('_');
                prev_underscore = true;
            }
        }
    }
    let trimmed = out.trim_matches(['_', '-']);
    if trimmed.is_empty() {
        "hyperlock_pc".to_string()
    } else if trimmed.starts_with("hyperlock") {
        trimmed.to_string()
    } else {
        format!("hyperlock_{trimmed}")
    }
}

fn default_mqtt_device_id() -> String {
    let host = std::env::var("COMPUTERNAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            std::env::var("HOSTNAME")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .or_else(|| {
            fs::read_to_string("/etc/hostname")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_else(|| "pc".to_string());
    sanitize_device_id(&host)
}

fn default_mqtt_host() -> String {
    "localhost".to_string()
}

const fn default_mqtt_port() -> u16 {
    1883
}

fn default_mqtt_base_topic() -> String {
    "hyperlock".to_string()
}

fn default_mqtt_discovery_prefix() -> String {
    "homeassistant".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MqttConfig {
    pub enabled: bool,
    #[serde(default = "default_mqtt_host")]
    pub host: String,
    #[serde(default = "default_mqtt_port")]
    pub port: u16,
    pub use_tls: bool,
    pub username: Option<String>,
    pub password: Option<String>,
    #[serde(default = "default_mqtt_base_topic")]
    pub base_topic: String,
    #[serde(default = "default_mqtt_discovery_prefix")]
    pub discovery_prefix: String,
    #[serde(default = "default_mqtt_device_id")]
    pub device_id: String,
}

impl Default for MqttConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            host: default_mqtt_host(),
            port: default_mqtt_port(),
            use_tls: false,
            username: None,
            password: None,
            base_topic: default_mqtt_base_topic(),
            discovery_prefix: default_mqtt_discovery_prefix(),
            device_id: default_mqtt_device_id(),
        }
    }
}

impl MqttConfig {
    pub fn normalized_topic_prefix(raw: &str, fallback: &str) -> String {
        let cleaned = raw.trim().trim_matches('/');
        if cleaned.is_empty() {
            fallback.to_string()
        } else {
            cleaned.to_string()
        }
    }

    pub fn effective_base_topic(&self) -> String {
        Self::normalized_topic_prefix(&self.base_topic, "hyperlock")
    }

    pub fn effective_discovery_prefix(&self) -> String {
        Self::normalized_topic_prefix(&self.discovery_prefix, "homeassistant")
    }

    pub fn effective_device_id(&self) -> String {
        sanitize_device_id(&self.device_id)
    }

    pub fn topic(&self, suffix: &str) -> String {
        format!(
            "{}/{}/{}",
            self.effective_base_topic(),
            self.effective_device_id(),
            suffix.trim_matches('/')
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IntegrationsConfig {
    pub webhook: WebhookConfig,
    pub mqtt: MqttConfig,
}

const fn default_true() -> bool {
    true
}

const fn default_strict_break_grace_secs() -> u64 {
    15
}

const fn default_flowtime_break_divisor() -> u32 {
    5
}

const fn default_max_proportional_break_minutes() -> u32 {
    30
}

const fn default_flow_nudge_minutes() -> u32 {
    35
}

const fn default_passive_reading_max_idle_minutes() -> u32 {
    10
}

const fn default_snap_threshold_px() -> f32 {
    48.0
}

const fn default_edge_margin_px() -> f32 {
    16.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrictBreakBehavior {
    #[default]
    ResetTimer,
    GentleReminder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartupState {
    pub show_onboarding: bool,
    pub has_unseen_update: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub focus_duration_mins: u64,
    pub short_break_mins: u64,
    pub long_break_mins: u64,
    pub max_flow_extension_mins: u64,
    pub end_of_focus: EndOfFocusAction,
    #[serde(default = "default_true")]
    pub completion_sound_enabled: bool,
    #[serde(default = "default_true")]
    pub completion_notification_enabled: bool,
    pub strict_break_mode: bool,
    #[serde(default = "default_strict_break_grace_secs")]
    pub strict_break_grace_secs: u64,
    pub proportional_break_enabled: bool,
    #[serde(default = "default_flowtime_break_divisor")]
    pub flowtime_break_divisor: u32,
    #[serde(default = "default_max_proportional_break_minutes")]
    pub max_proportional_break_minutes: u32,
    #[serde(default = "default_true")]
    pub flow_nudge_enabled: bool,
    #[serde(default = "default_flow_nudge_minutes")]
    pub flow_nudge_minutes: u32,
    pub strict_break_behavior: StrictBreakBehavior,
    #[serde(default = "default_true")]
    pub passive_reading_auto_flow: bool,
    #[serde(default = "default_passive_reading_max_idle_minutes")]
    pub passive_reading_max_idle_minutes: u32,
    #[serde(default = "default_true")]
    pub transition_animations_enabled: bool,
    pub show_seconds: bool,
    pub default_lock_level: u8,
    pub brain_dump_hotkey: String,
    pub bubble_anchor: BubbleAnchor,
    pub bubble_placement: BubblePlacement,
    #[serde(default = "default_true")]
    pub magnetic_snap: bool,
    #[serde(default = "default_snap_threshold_px")]
    pub snap_threshold_px: f32,
    #[serde(default = "default_edge_margin_px")]
    pub edge_margin_px: f32,
    pub always_on_top_by_default: bool,
    pub theme: ThemePreference,
    #[serde(default)]
    pub theme_mode: Option<ThemeMode>,
    pub language: LanguagePreference,
    pub state_palette: StatePalette,
    pub custom_state_colors: CustomStateColors,
    pub integrations: IntegrationsConfig,
    #[serde(default = "default_true")]
    pub onboarding_completed: bool,
    #[serde(default)]
    pub last_seen_version: Option<String>,
    #[serde(default)]
    pub blocked_domains: Vec<String>,
    #[serde(default)]
    pub blocked_apps: Vec<String>,
    #[serde(default = "Vec::new")]
    pub block_rules: Vec<BlockRule>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            focus_duration_mins: 45,
            short_break_mins: 10,
            long_break_mins: 20,
            max_flow_extension_mins: 60,
            end_of_focus: EndOfFocusAction::AskInPill,
            completion_sound_enabled: true,
            completion_notification_enabled: true,
            strict_break_mode: false,
            strict_break_grace_secs: default_strict_break_grace_secs(),
            proportional_break_enabled: false,
            flowtime_break_divisor: default_flowtime_break_divisor(),
            max_proportional_break_minutes: default_max_proportional_break_minutes(),
            flow_nudge_enabled: true,
            flow_nudge_minutes: default_flow_nudge_minutes(),
            strict_break_behavior: StrictBreakBehavior::ResetTimer,
            passive_reading_auto_flow: true,
            passive_reading_max_idle_minutes: default_passive_reading_max_idle_minutes(),
            transition_animations_enabled: true,
            show_seconds: false,
            default_lock_level: 1,
            brain_dump_hotkey: "Control+Shift+Space".to_string(),
            bubble_anchor: BubbleAnchor::TopRight,
            bubble_placement: BubblePlacement::default(),
            magnetic_snap: true,
            snap_threshold_px: default_snap_threshold_px(),
            edge_margin_px: default_edge_margin_px(),
            always_on_top_by_default: false,
            theme: ThemePreference::System,
            theme_mode: Some(ThemeMode::System),
            language: LanguagePreference::System,
            state_palette: StatePalette::Standard,
            custom_state_colors: CustomStateColors::default(),
            integrations: IntegrationsConfig::default(),
            onboarding_completed: true,
            last_seen_version: None,
            blocked_domains: Vec::new(),
            blocked_apps: Vec::new(),
            block_rules: Vec::new(),
        }
    }
}

impl AppConfig {
    /// Returns the effective Light/Dark/System mode while preserving legacy `config.toml` behavior
    /// when `theme_mode` was not yet persisted (`paper` -> Light, `nord`/`midnight` -> Dark).
    pub fn effective_theme_mode(&self) -> ThemeMode {
        if let Some(mode) = self.theme_mode {
            return mode;
        }
        match self.theme {
            ThemePreference::System => ThemeMode::System,
            ThemePreference::Light | ThemePreference::Paper => ThemeMode::Light,
            ThemePreference::Dark | ThemePreference::Nord | ThemePreference::Midnight => {
                ThemeMode::Dark
            }
        }
    }

    /// Resets session timing durations to the classic Pomodoro preset (25m / 5m / 15m, 60m max flow).
    pub fn apply_pomodoro_preset(&mut self) {
        self.focus_duration_mins = 25;
        self.short_break_mins = 5;
        self.long_break_mins = 15;
        self.max_flow_extension_mins = 60;
    }

    pub fn is_pomodoro_preset(&self) -> bool {
        self.focus_duration_mins == 25
            && self.short_break_mins == 5
            && self.long_break_mins == 15
            && self.max_flow_extension_mins == 60
    }

    /// Normalizes out-of-range user-edited values into safe operating bounds.
    pub fn normalized(mut self) -> Self {
        if self.focus_duration_mins == 0 {
            self.focus_duration_mins = 1;
        }
        if self.short_break_mins == 0 {
            self.short_break_mins = 1;
        }
        if self.long_break_mins == 0 {
            self.long_break_mins = 1;
        }
        self.strict_break_grace_secs = self.strict_break_grace_secs.clamp(3, 120);
        self.flowtime_break_divisor = if self.flowtime_break_divisor == 0 {
            default_flowtime_break_divisor()
        } else {
            self.flowtime_break_divisor.clamp(3, 5)
        };
        self.max_proportional_break_minutes = self.max_proportional_break_minutes.clamp(5, 120);
        self.flow_nudge_minutes = self.flow_nudge_minutes.clamp(1, 180);
        self.passive_reading_max_idle_minutes = self.passive_reading_max_idle_minutes.clamp(1, 60);
        self.default_lock_level = self.default_lock_level.clamp(1, 3);
        if self.brain_dump_hotkey.trim().is_empty() {
            self.brain_dump_hotkey = "Control+Shift+Space".to_string();
        }
        self.snap_threshold_px = if self.snap_threshold_px.is_finite() {
            self.snap_threshold_px.clamp(8.0, 160.0)
        } else {
            default_snap_threshold_px()
        };
        self.edge_margin_px = if self.edge_margin_px.is_finite() {
            self.edge_margin_px.clamp(4.0, 96.0)
        } else {
            default_edge_margin_px()
        };
        match self.bubble_placement {
            BubblePlacement::Anchor(anchor) => {
                self.bubble_anchor = anchor;
            }
            BubblePlacement::Free { x, y } => {
                if !x.is_finite() || !y.is_finite() {
                    self.bubble_placement = BubblePlacement::Anchor(self.bubble_anchor);
                }
            }
        }
        self.integrations.webhook.url = self.integrations.webhook.url.trim().to_string();
        self.integrations.webhook.auth_header = self
            .integrations
            .webhook
            .auth_header
            .map(|tok| tok.trim().to_string())
            .filter(|tok| !tok.is_empty());
        self.integrations.mqtt.host = self.integrations.mqtt.host.trim().to_string();
        self.integrations.mqtt.port = self.integrations.mqtt.port.max(1);
        self.integrations.mqtt.username = self
            .integrations
            .mqtt
            .username
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty());
        self.integrations.mqtt.password = self.integrations.mqtt.password.filter(|p| !p.is_empty());
        self.integrations.mqtt.base_topic = self.integrations.mqtt.effective_base_topic();
        self.integrations.mqtt.discovery_prefix =
            self.integrations.mqtt.effective_discovery_prefix();
        self.integrations.mqtt.device_id = self.integrations.mqtt.effective_device_id();
        self.last_seen_version = self
            .last_seen_version
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        self.block_rules = self
            .block_rules
            .into_iter()
            .map(BlockRule::normalized)
            .collect();
        let _ = self.prune_redundant_manual_targets();
        self
    }

    /// Idempotently migrates legacy blocklist fields into the default `DuringFocus` rule
    /// whenever `block_rules` is currently empty.
    pub fn migrate_legacy_blocks(&mut self) {
        if !self.block_rules.is_empty() {
            return;
        }
        let lock_level = LockLevel::try_from(self.default_lock_level).unwrap_or(LockLevel::Level1);
        let default_rule =
            default_focus_rule_with_targets(lock_level, &self.blocked_domains, &self.blocked_apps);
        self.block_rules.push(default_rule);
    }

    /// Deduplicates manual `domains`/`apps` and removes entries already covered by attached `preset_ids`.
    /// Returns `true` if at least one rule's `domains` or `apps` changed.
    pub fn prune_redundant_manual_targets(&mut self) -> bool {
        let mut changed = false;
        for rule in &mut self.block_rules {
            let before_domains = rule.domains.clone();
            let before_apps = rule.apps.clone();
            hyperlock_core::prune_manual_targets_covered_by_presets(rule);
            if rule.domains != before_domains || rule.apps != before_apps {
                changed = true;
            }
        }
        changed
    }

    pub fn default_focus_rule(&self) -> Option<&BlockRule> {
        self.block_rules
            .iter()
            .find(|r| r.id == DEFAULT_FOCUS_RULE_ID)
            .or_else(|| {
                self.block_rules
                    .iter()
                    .find(|r| matches!(r.mode, RuleMode::DuringFocus { .. }))
            })
    }

    pub fn default_focus_rule_mut(&mut self) -> Option<&mut BlockRule> {
        if let Some(idx) = self
            .block_rules
            .iter()
            .position(|r| r.id == DEFAULT_FOCUS_RULE_ID)
        {
            return self.block_rules.get_mut(idx);
        }
        let idx = self
            .block_rules
            .iter()
            .position(|r| matches!(r.mode, RuleMode::DuringFocus { .. }))?;
        self.block_rules.get_mut(idx)
    }

    pub fn sync_default_focus_targets(
        &mut self,
        raw_domains: &[String],
        raw_apps: &[String],
        lock_level: LockLevel,
    ) {
        let updated = default_focus_rule_with_targets(lock_level, raw_domains, raw_apps);
        if let Some(rule) = self.default_focus_rule_mut() {
            rule.domains = updated.domains;
            rule.apps = updated.apps;
            rule.lock_level = lock_level;
        } else {
            self.block_rules.insert(0, updated);
        }
    }

    pub fn evaluate_startup_state(&self, current_version: &str) -> StartupState {
        if !self.onboarding_completed {
            StartupState {
                show_onboarding: true,
                has_unseen_update: false,
            }
        } else {
            StartupState {
                show_onboarding: false,
                has_unseen_update: self.last_seen_version.as_deref() != Some(current_version),
            }
        }
    }

    pub fn load_existing_or_default_readonly() -> Self {
        let Ok(path) = default_config_path() else {
            return Self::default();
        };
        if !path.exists() {
            return Self::default();
        }
        Self::load_from_path(&path).unwrap_or_default()
    }

    pub fn load_or_init() -> Result<Self, ConfigError> {
        let path = default_config_path()?;
        Self::load_from_path(&path)
    }

    pub fn load_or_init_with_prune_flag() -> Result<(Self, bool), ConfigError> {
        let path = default_config_path()?;
        Self::load_from_path_with_prune_flag(&path)
    }

    pub fn load_or_init_for_version(
        current_version: &str,
    ) -> Result<(Self, bool, StartupState), ConfigError> {
        let path = default_config_path()?;
        Self::load_from_path_for_version(&path, current_version)
    }

    pub fn save(&self) -> Result<(), ConfigError> {
        let path = default_config_path()?;
        self.save_to_path(&path)
    }

    pub fn load_from_path(path: &Path) -> Result<Self, ConfigError> {
        Self::load_from_path_with_prune_flag(path).map(|(cfg, _)| cfg)
    }

    pub fn load_from_path_with_prune_flag(path: &Path) -> Result<(Self, bool), ConfigError> {
        Self::load_from_path_for_version(path, env!("CARGO_PKG_VERSION"))
            .map(|(cfg, pruned, _)| (cfg, pruned))
    }

    pub fn load_from_path_for_version(
        path: &Path,
        current_version: &str,
    ) -> Result<(Self, bool, StartupState), ConfigError> {
        if !path.exists() {
            let mut defaults = Self::default();
            defaults.onboarding_completed = false;
            defaults.last_seen_version = Some(current_version.to_string());
            defaults.migrate_legacy_blocks();
            let pruned = defaults.prune_redundant_manual_targets();
            defaults.save_to_path(path)?;
            let startup = defaults.evaluate_startup_state(current_version);
            return Ok((defaults, pruned, startup));
        }
        let raw = fs::read_to_string(path)?;
        let mut parsed: Self = toml::from_str(&raw)?;
        if let Ok(table) = toml::from_str::<toml::Table>(&raw) {
            if !table.contains_key("bubble_placement") && table.contains_key("bubble_anchor") {
                parsed.bubble_placement = BubblePlacement::Anchor(parsed.bubble_anchor);
            }
        }
        parsed.migrate_legacy_blocks();
        let pruned = parsed.prune_redundant_manual_targets();
        let normalized = parsed.normalized();
        let startup = normalized.evaluate_startup_state(current_version);
        Ok((normalized, pruned, startup))
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let normalized = self.clone().normalized();
        let serialized = toml::to_string_pretty(&normalized)?;
        let tmp_name = format!(
            ".{}.{}.tmp",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("config.toml"),
            Uuid::new_v4()
        );
        let tmp_path = match path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent.join(tmp_name),
            _ => PathBuf::from(tmp_name),
        };
        fs::write(&tmp_path, serialized)?;
        if let Err(err) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(ConfigError::Io(err));
        }
        Ok(())
    }
}

pub fn default_config_path() -> Result<PathBuf, ConfigError> {
    let base = dirs::config_dir().ok_or(ConfigError::MissingDirectory("config_dir"))?;
    Ok(base.join("hyperlock").join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hyperlock_cfg_{label}_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn defaults_match_spec() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.focus_duration_mins, 45);
        assert_eq!(cfg.short_break_mins, 10);
        assert_eq!(cfg.long_break_mins, 20);
        assert_eq!(cfg.max_flow_extension_mins, 60);
        assert_eq!(cfg.end_of_focus, EndOfFocusAction::AskInPill);
        assert!(cfg.completion_sound_enabled);
        assert!(cfg.completion_notification_enabled);
        assert!(!cfg.strict_break_mode);
        assert_eq!(cfg.strict_break_grace_secs, 15);
        assert!(!cfg.proportional_break_enabled);
        assert_eq!(cfg.flowtime_break_divisor, 5);
        assert_eq!(cfg.max_proportional_break_minutes, 30);
        assert!(cfg.flow_nudge_enabled);
        assert_eq!(cfg.flow_nudge_minutes, 35);
        assert_eq!(cfg.strict_break_behavior, StrictBreakBehavior::ResetTimer);
        assert!(cfg.passive_reading_auto_flow);
        assert_eq!(cfg.passive_reading_max_idle_minutes, 10);
        assert!(cfg.transition_animations_enabled);
        assert!(!cfg.show_seconds);
        assert_eq!(cfg.default_lock_level, 1);
        assert_eq!(cfg.brain_dump_hotkey, "Control+Shift+Space");
        assert!(!cfg.always_on_top_by_default);
        assert_eq!(cfg.state_palette, StatePalette::Standard);
        assert_eq!(cfg.custom_state_colors, CustomStateColors::default());
    }

    #[test]
    fn load_missing_file_creates_defaults_and_roundtrips() {
        let dir = temp_test_dir("roundtrip");
        let cfg_path = dir.join("nested").join("config.toml");

        let loaded = AppConfig::load_from_path(&cfg_path).expect("init default config");
        let mut expected_default = AppConfig {
            onboarding_completed: false,
            last_seen_version: Some(env!("CARGO_PKG_VERSION").to_string()),
            ..AppConfig::default()
        };
        expected_default.migrate_legacy_blocks();
        assert_eq!(loaded, expected_default);
        assert!(cfg_path.exists());

        let custom = AppConfig {
            focus_duration_mins: 50,
            short_break_mins: 15,
            long_break_mins: 25,
            max_flow_extension_mins: 90,
            end_of_focus: EndOfFocusAction::AutoFlow,
            completion_sound_enabled: false,
            completion_notification_enabled: false,
            strict_break_mode: true,
            strict_break_grace_secs: 20,
            proportional_break_enabled: true,
            flowtime_break_divisor: 4,
            max_proportional_break_minutes: 45,
            flow_nudge_enabled: false,
            flow_nudge_minutes: 45,
            strict_break_behavior: StrictBreakBehavior::GentleReminder,
            passive_reading_auto_flow: false,
            passive_reading_max_idle_minutes: 15,
            transition_animations_enabled: false,
            show_seconds: true,
            default_lock_level: 3,
            brain_dump_hotkey: "Control+Alt+B".to_string(),
            bubble_anchor: BubbleAnchor::TopRight,
            bubble_placement: BubblePlacement::Anchor(BubbleAnchor::TopRight),
            magnetic_snap: false,
            snap_threshold_px: 48.0,
            edge_margin_px: 16.0,
            always_on_top_by_default: true,
            theme: ThemePreference::Dark,
            theme_mode: Some(ThemeMode::Dark),
            language: LanguagePreference::En,
            state_palette: StatePalette::Custom,
            custom_state_colors: CustomStateColors {
                focus: "#EC4899".to_string(),
                flow: "#3B82F6".to_string(),
                break_color: "#22C55E".to_string(),
                paused: "#F59E0B".to_string(),
            },
            integrations: IntegrationsConfig::default(),
            onboarding_completed: true,
            last_seen_version: Some("0.5.0".to_string()),
            blocked_domains: Vec::new(),
            blocked_apps: Vec::new(),
            block_rules: vec![default_focus_rule_with_targets(LockLevel::Level3, &[], &[])],
        };
        custom.save_to_path(&cfg_path).expect("save custom config");

        let reloaded = AppConfig::load_from_path(&cfg_path).expect("reload custom config");
        assert_eq!(reloaded, custom);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn partial_and_legacy_toml_ignores_unknown_fields_and_clamps_bounds() {
        let dir = temp_test_dir("partial");
        let cfg_path = dir.join("config.toml");
        fs::write(
            &cfg_path,
            r#"
focus_duration_mins = 0
default_lock_level = 99
brown_noise_volume = 0.6
auto_flow = true
auto_flow_extension = false
"#,
        )
        .expect("write partial toml");

        let loaded = AppConfig::load_from_path(&cfg_path).expect("parse partial legacy toml");
        assert_eq!(loaded.focus_duration_mins, 1);
        assert_eq!(loaded.default_lock_level, 3);
        assert_eq!(loaded.short_break_mins, 10);
        assert_eq!(loaded.end_of_focus, EndOfFocusAction::AskInPill);
        assert!(loaded.completion_sound_enabled);
        assert!(loaded.completion_notification_enabled);
        assert!(!loaded.strict_break_mode);
        assert_eq!(loaded.strict_break_grace_secs, 15);
        assert!(!loaded.always_on_top_by_default);
        assert_eq!(loaded.state_palette, StatePalette::Standard);
        assert_eq!(loaded.brain_dump_hotkey, "Control+Shift+Space");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bubble_anchor_and_end_of_focus_and_state_palettes_toml_compatible() {
        for (raw, expected) in [
            ("auto", BubbleAnchor::default_for_os()),
            ("top_left", BubbleAnchor::TopLeft),
            ("top_center", BubbleAnchor::TopCenter),
            ("top_right", BubbleAnchor::TopRight),
            ("middle_left", BubbleAnchor::BottomLeft),
            ("middle_right", BubbleAnchor::BottomRight),
            ("bottom_left", BubbleAnchor::BottomLeft),
            ("bottom_center", BubbleAnchor::BottomCenter),
            ("bottom_right", BubbleAnchor::BottomRight),
            ("unknown_future_anchor", BubbleAnchor::TopRight),
        ] {
            let parsed: AppConfig =
                toml::from_str(&format!("bubble_anchor = \"{raw}\"\n")).expect("parse anchor");
            assert_eq!(parsed.bubble_anchor, expected);
        }

        for (raw, expected) in [
            ("ask_in_pill", EndOfFocusAction::AskInPill),
            ("auto_break", EndOfFocusAction::AutoBreak),
            ("auto_flow", EndOfFocusAction::AutoFlow),
        ] {
            let parsed: AppConfig =
                toml::from_str(&format!("end_of_focus = \"{raw}\"\n")).expect("parse end_of_focus");
            assert_eq!(parsed.end_of_focus, expected);
        }

        for (raw, expected) in [
            ("standard", StatePalette::Standard),
            ("heatmap", StatePalette::Heatmap),
            ("traffic_light", StatePalette::TrafficLight),
            ("monochrome", StatePalette::Monochrome),
            ("rainbow", StatePalette::Rainbow),
            ("custom", StatePalette::Custom),
        ] {
            let parsed: AppConfig = toml::from_str(&format!("state_palette = \"{raw}\"\n"))
                .expect("parse state_palette");
            assert_eq!(parsed.state_palette, expected);
        }

        for (raw, expected) in [
            ("system", ThemePreference::System),
            ("light", ThemePreference::Light),
            ("dark", ThemePreference::Dark),
            ("paper", ThemePreference::Paper),
            ("midnight", ThemePreference::Midnight),
            ("nord", ThemePreference::Nord),
        ] {
            let parsed: AppConfig =
                toml::from_str(&format!("theme = \"{raw}\"\n")).expect("parse theme");
            assert_eq!(parsed.theme, expected);
        }

        // Legacy TOML without `theme_mode` preserves historical Light/Dark defaults.
        let legacy_paper: AppConfig = toml::from_str("theme = \"paper\"\n").expect("legacy paper");
        assert_eq!(legacy_paper.theme.family(), ThemeFamily::Paper);
        assert_eq!(legacy_paper.effective_theme_mode(), ThemeMode::Light);

        let legacy_nord: AppConfig = toml::from_str("theme = \"nord\"\n").expect("legacy nord");
        assert_eq!(legacy_nord.theme.family(), ThemeFamily::Nord);
        assert_eq!(legacy_nord.effective_theme_mode(), ThemeMode::Dark);

        let legacy_midnight: AppConfig =
            toml::from_str("theme = \"midnight\"\n").expect("legacy midnight");
        assert_eq!(legacy_midnight.theme.family(), ThemeFamily::Midnight);
        assert_eq!(legacy_midnight.effective_theme_mode(), ThemeMode::Dark);

        // Explicit `theme_mode` lets Paper, Nord, and Midnight follow System or flip Light/Dark.
        let adaptive_nord: AppConfig =
            toml::from_str("theme = \"nord\"\ntheme_mode = \"system\"\n").expect("adaptive nord");
        assert_eq!(adaptive_nord.theme.family(), ThemeFamily::Nord);
        assert_eq!(adaptive_nord.effective_theme_mode(), ThemeMode::System);

        let dark_paper: AppConfig =
            toml::from_str("theme = \"paper\"\ntheme_mode = \"dark\"\n").expect("dark paper");
        assert_eq!(dark_paper.theme.family(), ThemeFamily::Paper);
        assert_eq!(dark_paper.effective_theme_mode(), ThemeMode::Dark);

        let light_midnight: AppConfig =
            toml::from_str("theme = \"midnight\"\ntheme_mode = \"light\"\n")
                .expect("light midnight");
        assert_eq!(light_midnight.theme.family(), ThemeFamily::Midnight);
        assert_eq!(light_midnight.effective_theme_mode(), ThemeMode::Light);
    }

    #[test]
    fn custom_hex_parser_handles_valid_and_invalid_values() {
        assert_eq!(parse_hex_rgb("#0D9488"), Some((13, 148, 136)));
        assert_eq!(parse_hex_rgb(" #7c3aed "), Some((124, 58, 237)));
        assert_eq!(parse_hex_rgb("22C55E"), Some((34, 197, 94)));
        assert_eq!(parse_hex_rgb(""), None);
        assert_eq!(parse_hex_rgb("#123"), None);
        assert_eq!(parse_hex_rgb("#GGGGGG"), None);
        assert_eq!(parse_hex_rgb("#1234567"), None);
        assert_eq!(parse_hex_rgb("⚡12345"), None);

        let invalid = CustomStateColors {
            focus: "invalid".to_string(),
            flow: "#12".to_string(),
            break_color: "#ZZZZZZ".to_string(),
            paused: "".to_string(),
        };
        assert_eq!(invalid.resolve_focus_rgb(), (13, 148, 136));
        assert_eq!(invalid.resolve_flow_rgb(), (124, 58, 237));
        assert_eq!(invalid.resolve_break_rgb(), (16, 185, 129));
        assert_eq!(invalid.resolve_paused_rgb(), (217, 119, 6));
    }

    #[test]
    fn apply_pomodoro_preset_updates_only_durations() {
        let mut cfg = AppConfig {
            focus_duration_mins: 50,
            short_break_mins: 15,
            long_break_mins: 30,
            max_flow_extension_mins: 90,
            always_on_top_by_default: true,
            strict_break_mode: true,
            theme: ThemePreference::Dark,
            ..AppConfig::default()
        };
        assert!(!cfg.is_pomodoro_preset());

        cfg.apply_pomodoro_preset();
        assert!(cfg.is_pomodoro_preset());
        assert_eq!(cfg.focus_duration_mins, 25);
        assert_eq!(cfg.short_break_mins, 5);
        assert_eq!(cfg.long_break_mins, 15);
        assert_eq!(cfg.max_flow_extension_mins, 60);
        assert!(cfg.always_on_top_by_default);
        assert!(cfg.strict_break_mode);
        assert_eq!(cfg.theme, ThemePreference::Dark);
    }

    #[test]
    fn language_preference_serializes_and_defaults_to_system() {
        let legacy: AppConfig = toml::from_str("focus_duration_mins = 45\n").expect("legacy cfg");
        assert_eq!(legacy.language, LanguagePreference::System);

        for (raw, expected) in [
            ("system", LanguagePreference::System),
            ("es", LanguagePreference::Es),
            ("en", LanguagePreference::En),
        ] {
            let parsed: AppConfig =
                toml::from_str(&format!("language = \"{raw}\"\n")).expect("parse language");
            assert_eq!(parsed.language, expected);
        }
    }

    #[test]
    fn webhook_config_toml_roundtrips_and_handles_legacy_configs() {
        let legacy: AppConfig = toml::from_str("focus_duration_mins = 45\n").expect("legacy cfg");
        assert!(!legacy.integrations.webhook.enabled);
        assert!(legacy.integrations.webhook.url.is_empty());
        assert!(legacy.integrations.webhook.auth_header.is_none());
        assert!(legacy.integrations.webhook.allows_event("focus_started"));

        let parsed = toml::from_str::<AppConfig>(
            r#"
[integrations.webhook]
enabled = true
url = "  https://hooks.example.com/events  "
auth_header = "  my-secret  "
events = ["focus_started", "brain_dump_saved"]
"#,
        )
        .expect("parse webhook section")
        .normalized();

        assert!(parsed.integrations.webhook.enabled);
        assert_eq!(
            parsed.integrations.webhook.url,
            "https://hooks.example.com/events"
        );
        assert_eq!(
            parsed
                .integrations
                .webhook
                .sanitized_bearer_header()
                .as_deref(),
            Some("Bearer my-secret")
        );
        assert!(parsed.integrations.webhook.allows_event("brain_dump_saved"));
        assert!(!parsed.integrations.webhook.allows_event("break_started"));
    }

    #[test]
    fn sanitize_device_id_enforces_valid_mqtt_characters() {
        assert_eq!(
            sanitize_device_id("  My-Workstation.LOCAL "),
            "hyperlock_my-workstation_local"
        );
        assert_eq!(
            sanitize_device_id("DESKTOP_PC 01!"),
            "hyperlock_desktop_pc_01"
        );
        assert_eq!(sanitize_device_id("hyperlock_lab"), "hyperlock_lab");
        assert_eq!(sanitize_device_id("   "), "hyperlock_pc");
        let id = sanitize_device_id("Café#Host/Test");
        assert!(id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-'));
    }

    #[test]
    fn mqtt_config_toml_roundtrips_and_handles_legacy_configs() {
        let legacy: AppConfig = toml::from_str("focus_duration_mins = 45\n").expect("legacy cfg");
        assert!(!legacy.integrations.mqtt.enabled);
        assert_eq!(legacy.integrations.mqtt.host, "localhost");
        assert_eq!(legacy.integrations.mqtt.port, 1883);
        assert!(!legacy.integrations.mqtt.use_tls);
        assert_eq!(legacy.integrations.mqtt.base_topic, "hyperlock");
        assert_eq!(legacy.integrations.mqtt.discovery_prefix, "homeassistant");
        assert!(!legacy.integrations.mqtt.device_id.is_empty());

        let parsed = toml::from_str::<AppConfig>(
            r#"
[integrations.mqtt]
enabled = true
host = " 192.168.1.50 "
port = 8883
use_tls = true
username = " hyper "
password = "secret"
base_topic = "/custom/hyperlock/"
discovery_prefix = "/ha/"
device_id = "Office Desktop.01"
"#,
        )
        .expect("parse mqtt config")
        .normalized();

        let mqtt = &parsed.integrations.mqtt;
        assert!(mqtt.enabled);
        assert_eq!(mqtt.host, "192.168.1.50");
        assert_eq!(mqtt.port, 8883);
        assert!(mqtt.use_tls);
        assert_eq!(mqtt.username.as_deref(), Some("hyper"));
        assert_eq!(mqtt.password.as_deref(), Some("secret"));
        assert_eq!(mqtt.base_topic, "custom/hyperlock");
        assert_eq!(mqtt.discovery_prefix, "ha");
        assert_eq!(mqtt.device_id, "hyperlock_office_desktop_01");
        assert_eq!(
            mqtt.topic("availability"),
            "custom/hyperlock/hyperlock_office_desktop_01/availability"
        );
    }

    #[test]
    fn legacy_toml_without_bubble_placement_and_magnetic_snap_uses_safe_defaults() {
        let legacy = toml::from_str::<AppConfig>(
            r#"
focus_duration_mins = 25
bubble_anchor = "middle_left"
"#,
        )
        .expect("parse legacy config")
        .normalized();

        assert_eq!(legacy.bubble_anchor, BubbleAnchor::TopRight);
        assert_eq!(
            legacy.bubble_placement,
            BubblePlacement::Anchor(BubbleAnchor::TopRight)
        );
        assert!(legacy.magnetic_snap);
        assert!((legacy.snap_threshold_px - 48.0).abs() < f32::EPSILON);
        assert!((legacy.edge_margin_px - 16.0).abs() < f32::EPSILON);
        assert!(!legacy.proportional_break_enabled);
        assert_eq!(legacy.flowtime_break_divisor, 5);
        assert_eq!(legacy.max_proportional_break_minutes, 30);
        assert!(legacy.flow_nudge_enabled);
        assert_eq!(legacy.flow_nudge_minutes, 35);
        assert_eq!(
            legacy.strict_break_behavior,
            StrictBreakBehavior::ResetTimer
        );
        assert!(legacy.passive_reading_auto_flow);
        assert_eq!(legacy.passive_reading_max_idle_minutes, 10);
        assert!(legacy.transition_animations_enabled);

        let dir =
            std::env::temp_dir().join(format!("hyperlock_legacy_migrate_{}", uuid::Uuid::new_v4()));
        let path = dir.join("config.toml");
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(&path, "bubble_anchor = \"bottom_left\"\n").expect("write legacy file");
        let loaded = AppConfig::load_from_path(&path).expect("load legacy file");
        assert_eq!(loaded.bubble_anchor, BubbleAnchor::BottomLeft);
        assert_eq!(
            loaded.bubble_placement,
            BubblePlacement::Anchor(BubbleAnchor::BottomLeft)
        );
        assert!(loaded.magnetic_snap);
        let _ = fs::remove_dir_all(&dir);

        let free_cfg = AppConfig {
            bubble_placement: BubblePlacement::Free { x: 240.0, y: 120.0 },
            magnetic_snap: false,
            snap_threshold_px: 64.0,
            edge_margin_px: 20.0,
            ..AppConfig::default()
        };
        let toml_out = toml::to_string_pretty(&free_cfg).expect("serialize free placement");
        let reparsed = toml::from_str::<AppConfig>(&toml_out)
            .expect("reparse free placement")
            .normalized();
        assert_eq!(
            reparsed.bubble_placement,
            BubblePlacement::Free { x: 240.0, y: 120.0 }
        );
        assert!(!reparsed.magnetic_snap);
        assert!((reparsed.snap_threshold_px - 64.0).abs() < f32::EPSILON);
        assert!((reparsed.edge_margin_px - 20.0).abs() < f32::EPSILON);
    }

    #[test]
    fn legacy_toml_with_removed_pause_keys_deserializes_safely() {
        let legacy_with_pause = toml::from_str::<AppConfig>(
            r#"
focus_duration_mins = 30
pause_hotkey = "Ctrl+Shift+P"
allow_pause = true
timer_pause_enabled = true
"#,
        )
        .expect("parse legacy config containing obsolete pause keys")
        .normalized();

        assert_eq!(legacy_with_pause.focus_duration_mins, 30);
        assert!(legacy_with_pause.transition_animations_enabled);
    }

    #[test]
    fn legacy_toml_without_block_rules_migrates_idempotently() {
        let dir = temp_test_dir("legacy_blocks");
        let path = dir.join("config.toml");
        fs::write(
            &path,
            r#"
default_lock_level = 2
blocked_domains = ["https://www.YouTube.com/watch", "reddit.com", "YOUTUBE.com"]
blocked_apps = ["Discord.exe", " steam ", "discord.exe"]
"#,
        )
        .expect("write legacy config");

        let mut loaded = AppConfig::load_from_path(&path).expect("load and migrate legacy config");
        assert_eq!(loaded.block_rules.len(), 1);
        let focus = loaded
            .default_focus_rule()
            .expect("default-focus rule created");
        assert_eq!(focus.id, DEFAULT_FOCUS_RULE_ID);
        assert_eq!(
            focus.mode,
            RuleMode::DuringFocus {
                include_breaks: false,
            }
        );
        assert_eq!(focus.lock_level, LockLevel::Level2);
        assert_eq!(focus.domains, vec!["reddit.com", "youtube.com"]);
        assert_eq!(focus.apps, vec!["discord", "steam"]);
        assert!(focus.enabled);

        // Calling migrate_legacy_blocks again must be a pure idempotent no-op.
        loaded.blocked_domains.push("x.com".to_string());
        loaded.migrate_legacy_blocks();
        assert_eq!(loaded.block_rules.len(), 1);
        assert_eq!(
            loaded.default_focus_rule().expect("still exists").domains,
            vec!["reddit.com", "youtube.com"]
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn all_four_rule_modes_and_pending_unlock_roundtrip_in_toml() {
        use crate::rules::{PendingUnlock, QuotaSource};

        let cfg = AppConfig {
            block_rules: vec![
                default_focus_rule_with_targets(
                    LockLevel::Level1,
                    &["reddit.com".to_string()],
                    &["steam".to_string()],
                ),
                BlockRule {
                    id: "always-gambling".to_string(),
                    name: "Always Blocked".to_string(),
                    enabled: true,
                    mode: RuleMode::Always,
                    lock_level: LockLevel::Level3,
                    domains: vec!["bet365.com".to_string()],
                    apps: vec![],
                    preset_ids: Vec::new(),
                    excluded_domains: Vec::new(),
                    excluded_apps: Vec::new(),
                    pending_unlock: Some(PendingUnlock {
                        requested_at_utc: 1_700_000_000,
                        unlocks_at_utc: 1_700_086_400,
                    }),
                },
                BlockRule {
                    id: "detox-week".to_string(),
                    name: "Social Detox".to_string(),
                    enabled: true,
                    mode: RuleMode::Detox {
                        ends_at_utc: 1_700_500_000,
                    },
                    lock_level: LockLevel::Level3,
                    domains: vec!["tiktok.com".to_string()],
                    apps: vec!["tiktok".to_string()],
                    preset_ids: Vec::new(),
                    excluded_domains: Vec::new(),
                    excluded_apps: Vec::new(),
                    pending_unlock: None,
                },
                BlockRule {
                    id: "quota-fixed".to_string(),
                    name: "Daily Video".to_string(),
                    enabled: true,
                    mode: RuleMode::Quota {
                        source: QuotaSource::DailyFixed {
                            daily_minutes: 30,
                            reset_hour: 29, // verifies clamp to 23
                        },
                        pass_duration_minutes: 10,
                        allow_during_breaks: false,
                    },
                    lock_level: LockLevel::Level2,
                    domains: vec!["youtube.com".to_string()],
                    apps: vec![],
                    preset_ids: Vec::new(),
                    excluded_domains: Vec::new(),
                    excluded_apps: Vec::new(),
                    pending_unlock: None,
                },
                BlockRule {
                    id: "quota-earned".to_string(),
                    name: "Earned Gaming".to_string(),
                    enabled: false,
                    mode: RuleMode::Quota {
                        source: QuotaSource::EarnedByFocus {
                            pomodoros_per_reward: 2,
                            reward_minutes: 15,
                            daily_cap_minutes: 60,
                            reset_hour: 4,
                        },
                        pass_duration_minutes: 15,
                        allow_during_breaks: true,
                    },
                    lock_level: LockLevel::Level2,
                    domains: vec![],
                    apps: vec!["steam".to_string()],
                    preset_ids: Vec::new(),
                    excluded_domains: Vec::new(),
                    excluded_apps: Vec::new(),
                    pending_unlock: None,
                },
            ],
            ..AppConfig::default()
        };

        let toml_text = toml::to_string_pretty(&cfg).expect("serialize 4 rule modes");
        let mut parsed: AppConfig = toml::from_str(&toml_text).expect("parse 4 rule modes");
        parsed.migrate_legacy_blocks();
        let parsed = parsed.normalized();

        assert_eq!(parsed.block_rules.len(), 5);
        assert_eq!(
            parsed.block_rules[1].pending_unlock,
            cfg.block_rules[1].pending_unlock
        );
        assert_eq!(
            parsed.block_rules[3].mode,
            RuleMode::Quota {
                source: QuotaSource::DailyFixed {
                    daily_minutes: 30,
                    reset_hour: 23,
                },
                pass_duration_minutes: 10,
                allow_during_breaks: false,
            }
        );
        assert_eq!(parsed.block_rules[4].mode, cfg.block_rules[4].mode);
        assert!(!parsed.block_rules[4].enabled);
    }

    #[test]
    fn preset_references_and_exceptions_serialize_compactly_and_keep_legacy_toml_compat() {
        let adult = crate::find_preset("adult").expect("adult preset");
        let mut rule = crate::build_rule_from_preset(
            adult,
            "preset-adult".to_string(),
            "Adult Guard".to_string(),
            1_700_000_000,
        );
        hyperlock_core::add_rule_exception_domain(&mut rule, "reddit.com");

        let cfg = AppConfig {
            block_rules: vec![rule],
            ..AppConfig::default()
        };
        let toml_text = toml::to_string_pretty(&cfg).expect("serialize preset rule");
        assert!(toml_text.contains("preset_ids = [\"adult\"]"));
        assert!(toml_text.contains("excluded_domains = [\"reddit.com\"]"));
        assert!(!toml_text.contains("pornhub.com"));

        // Legacy TOML missing preset_ids / excluded_domains / excluded_apps
        let legacy_toml = r#"
[[block_rules]]
id = "legacy-focus"
name = "Legacy"
enabled = true
lock_level = "Level1"
domains = ["example.com"]

[block_rules.mode]
type = "during_focus"
"#;
        let parsed_legacy: AppConfig = toml::from_str(legacy_toml).expect("parse legacy rule");
        let parsed_legacy = parsed_legacy.normalized();
        assert_eq!(parsed_legacy.block_rules.len(), 1);
        assert!(parsed_legacy.block_rules[0].preset_ids.is_empty());
        assert!(parsed_legacy.block_rules[0].excluded_domains.is_empty());
        assert!(parsed_legacy.block_rules[0].excluded_apps.is_empty());
        assert_eq!(
            parsed_legacy.block_rules[0].mode,
            RuleMode::DuringFocus {
                include_breaks: false,
            }
        );

        let mut break_focus_cfg = parsed_legacy;
        break_focus_cfg.block_rules[0].mode = RuleMode::DuringFocus {
            include_breaks: true,
        };
        let encoded = toml::to_string_pretty(&break_focus_cfg).expect("serialize include_breaks");
        let reparsed: AppConfig = toml::from_str(&encoded).expect("roundtrip include_breaks");
        assert_eq!(
            reparsed.block_rules[0].mode,
            RuleMode::DuringFocus {
                include_breaks: true,
            }
        );
    }

    #[test]
    fn load_absorbs_redundant_manual_targets_covered_by_presets_while_preserving_custom_entries() {
        let dir = temp_test_dir("prune_preset_overlap");
        let path = dir.join("config.toml");
        fs::write(
            &path,
            r#"
[[block_rules]]
id = "adult-rule"
name = "Adult"
enabled = true
lock_level = "Level3"
preset_ids = ["adult"]
domains = ["pornhub.com", "https://www.Custom-Filter.org/path", "PORNHUB.COM"]

[block_rules.mode]
type = "always"
"#,
        )
        .expect("write config with overlapping manual domain");

        let (loaded, pruned) =
            AppConfig::load_from_path_with_prune_flag(&path).expect("load and prune config");
        assert!(pruned);
        assert_eq!(loaded.block_rules.len(), 1);
        let rule = &loaded.block_rules[0];
        assert_eq!(rule.domains, vec!["custom-filter.org".to_string()]);
        assert_eq!(rule.preset_ids, vec!["adult".to_string()]);

        let resolved = hyperlock_core::resolve_rule_targets(rule);
        assert!(resolved.domains.contains("pornhub.com"));
        assert!(resolved.domains.contains("custom-filter.org"));

        // Saving and reloading reports no further changes (pruned == false)
        loaded.save_to_path(&path).expect("save pruned config");
        let (reloaded, pruned_again) =
            AppConfig::load_from_path_with_prune_flag(&path).expect("reload clean config");
        assert!(!pruned_again);
        assert_eq!(reloaded.block_rules[0].domains, rule.domains);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clean_install_without_config_file_triggers_onboarding_without_update_banner() {
        let dir = temp_test_dir("clean_install");
        let path = dir.join("config.toml");
        assert!(!path.exists());

        let (cfg, _pruned, startup) =
            AppConfig::load_from_path_for_version(&path, "0.5.0").expect("clean install");
        assert!(path.exists());
        assert!(!cfg.onboarding_completed);
        assert_eq!(cfg.last_seen_version.as_deref(), Some("0.5.0"));
        assert_eq!(
            startup,
            StartupState {
                show_onboarding: true,
                has_unseen_update: false,
            }
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_v041_config_without_new_fields_migrates_onboarding_true_and_flags_update() {
        let dir = temp_test_dir("legacy_v041_upgrade");
        let path = dir.join("config.toml");
        fs::write(
            &path,
            r#"
focus_duration_mins = 45
default_lock_level = 2
"#,
        )
        .expect("write legacy v0.4.1 config");

        let (cfg, _pruned, startup) =
            AppConfig::load_from_path_for_version(&path, "0.5.0").expect("load legacy v0.4.1");
        assert!(cfg.onboarding_completed);
        assert_eq!(cfg.last_seen_version, None);
        assert_eq!(
            startup,
            StartupState {
                show_onboarding: false,
                has_unseen_update: true,
            }
        );

        // Startup detection must not auto-overwrite last_seen_version on disk.
        let (_, _, second_boot) =
            AppConfig::load_from_path_for_version(&path, "0.5.0").expect("reload without dismiss");
        assert_eq!(
            second_boot,
            StartupState {
                show_onboarding: false,
                has_unseen_update: true,
            }
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normal_startup_with_same_version_shows_neither_onboarding_nor_update() {
        let dir = temp_test_dir("normal_boot");
        let path = dir.join("config.toml");
        fs::write(
            &path,
            r#"
onboarding_completed = true
last_seen_version = "0.5.0"
"#,
        )
        .expect("write normal config");

        let (cfg, _pruned, startup) =
            AppConfig::load_from_path_for_version(&path, "0.5.0").expect("load normal config");
        assert!(cfg.onboarding_completed);
        assert_eq!(cfg.last_seen_version.as_deref(), Some("0.5.0"));
        assert_eq!(
            startup,
            StartupState {
                show_onboarding: false,
                has_unseen_update: false,
            }
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn upgrade_from_0_4_1_to_0_5_0_skips_onboarding_and_shows_unseen_update() {
        let dir = temp_test_dir("upgrade_041_to_050");
        let path = dir.join("config.toml");
        fs::write(
            &path,
            r#"
onboarding_completed = true
last_seen_version = "0.4.1"
"#,
        )
        .expect("write 0.4.1 config");

        let (cfg, _pruned, startup) =
            AppConfig::load_from_path_for_version(&path, "0.5.0").expect("load 0.4.1 -> 0.5.0");
        assert!(cfg.onboarding_completed);
        assert_eq!(cfg.last_seen_version.as_deref(), Some("0.4.1"));
        assert_eq!(
            startup,
            StartupState {
                show_onboarding: false,
                has_unseen_update: true,
            }
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
