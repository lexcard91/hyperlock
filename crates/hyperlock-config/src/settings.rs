use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::ConfigError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BubbleAnchor {
    #[default]
    Auto,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub focus_duration_mins: u64,
    pub short_break_mins: u64,
    pub long_break_mins: u64,
    pub max_flow_extension_mins: u64,
    pub auto_flow_extension: bool,
    pub show_seconds: bool,
    pub default_lock_level: u8,
    pub brown_noise_volume: f32,
    pub brain_dump_hotkey: String,
    pub bubble_anchor: BubbleAnchor,
    pub theme: ThemePreference,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            focus_duration_mins: 45,
            short_break_mins: 10,
            long_break_mins: 20,
            max_flow_extension_mins: 60,
            auto_flow_extension: true,
            show_seconds: false,
            default_lock_level: 1,
            brown_noise_volume: 0.25,
            brain_dump_hotkey: "Control+Shift+Space".to_string(),
            bubble_anchor: BubbleAnchor::Auto,
            theme: ThemePreference::System,
        }
    }
}

impl AppConfig {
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
        self.default_lock_level = self.default_lock_level.clamp(1, 3);
        self.brown_noise_volume = if self.brown_noise_volume.is_nan() {
            0.25
        } else {
            self.brown_noise_volume.clamp(0.0, 1.0)
        };
        if self.brain_dump_hotkey.trim().is_empty() {
            self.brain_dump_hotkey = "Control+Shift+Space".to_string();
        }
        self
    }

    pub fn load_or_init() -> Result<Self, ConfigError> {
        let path = default_config_path()?;
        Self::load_from_path(&path)
    }

    pub fn save(&self) -> Result<(), ConfigError> {
        let path = default_config_path()?;
        self.save_to_path(&path)
    }

    pub fn load_from_path(path: &Path) -> Result<Self, ConfigError> {
        if !path.exists() {
            let defaults = Self::default();
            defaults.save_to_path(path)?;
            return Ok(defaults);
        }
        let raw = fs::read_to_string(path)?;
        let parsed: Self = toml::from_str(&raw)?;
        Ok(parsed.normalized())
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
        assert!(cfg.auto_flow_extension);
        assert!(!cfg.show_seconds);
        assert_eq!(cfg.default_lock_level, 1);
        assert!((cfg.brown_noise_volume - 0.25).abs() < f32::EPSILON);
        assert_eq!(cfg.brain_dump_hotkey, "Control+Shift+Space");
    }

    #[test]
    fn load_missing_file_creates_defaults_and_roundtrips() {
        let dir = temp_test_dir("roundtrip");
        let cfg_path = dir.join("nested").join("config.toml");

        let loaded = AppConfig::load_from_path(&cfg_path).expect("init default config");
        assert_eq!(loaded, AppConfig::default());
        assert!(cfg_path.exists());

        let custom = AppConfig {
            focus_duration_mins: 50,
            short_break_mins: 15,
            long_break_mins: 25,
            max_flow_extension_mins: 90,
            auto_flow_extension: false,
            show_seconds: true,
            default_lock_level: 3,
            brown_noise_volume: 0.6,
            brain_dump_hotkey: "Control+Alt+B".to_string(),
            bubble_anchor: BubbleAnchor::TopRight,
            theme: ThemePreference::Dark,
        };
        custom.save_to_path(&cfg_path).expect("save custom config");

        let reloaded = AppConfig::load_from_path(&cfg_path).expect("reload custom config");
        assert_eq!(reloaded, custom);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn partial_toml_uses_defaults_and_clamps_bounds() {
        let dir = temp_test_dir("partial");
        let cfg_path = dir.join("config.toml");
        fs::write(
            &cfg_path,
            r#"
focus_duration_mins = 0
default_lock_level = 99
brown_noise_volume = 2.5
"#,
        )
        .expect("write partial toml");

        let loaded = AppConfig::load_from_path(&cfg_path).expect("parse partial toml");
        assert_eq!(loaded.focus_duration_mins, 1);
        assert_eq!(loaded.default_lock_level, 3);
        assert!((loaded.brown_noise_volume - 1.0).abs() < f32::EPSILON);
        assert_eq!(loaded.short_break_mins, 10);
        assert_eq!(loaded.brain_dump_hotkey, "Control+Shift+Space");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bubble_anchor_four_corners_and_legacy_toml_compatible() {
        for (raw, expected) in [
            ("auto", BubbleAnchor::Auto),
            ("top_left", BubbleAnchor::TopLeft),
            ("top_right", BubbleAnchor::TopRight),
            ("bottom_left", BubbleAnchor::BottomLeft),
            ("bottom_right", BubbleAnchor::BottomRight),
        ] {
            let parsed: AppConfig =
                toml::from_str(&format!("bubble_anchor = \"{raw}\"\n")).expect("parse anchor");
            assert_eq!(parsed.bubble_anchor, expected);
        }
    }
}
