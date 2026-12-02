use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DndLayer {
    Wnf,
    ToastEnabled,
}

impl DndLayer {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wnf => "wnf",
            Self::ToastEnabled => "toast_enabled",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim() {
            "wnf" => Ok(Self::Wnf),
            "toast_enabled" => Ok(Self::ToastEnabled),
            other => Err(format!("unknown DND layer in recovery snapshot: {other}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DndSnapshot {
    pub layer: DndLayer,
    pub wnf_prev_profile: Option<u32>,
    /// `Some(Some(val))` = previous DWORD value existed;
    /// `Some(None)` = `ToastEnabled` did not exist prior to Hyperlock;
    /// `None` = ToastEnabled layer was not modified.
    pub toast_prev_value: Option<Option<u32>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastRestoreAction {
    Write(u32),
    Delete,
}

pub fn wnf_restore_target(snapshot: Option<&DndSnapshot>) -> u32 {
    snapshot.and_then(|s| s.wnf_prev_profile).unwrap_or(0)
}

pub fn toast_restore_action(prev_value: Option<u32>) -> ToastRestoreAction {
    match prev_value {
        Some(v) => ToastRestoreAction::Write(v),
        None => ToastRestoreAction::Delete,
    }
}

pub fn toast_fallback_default() -> u32 {
    1
}

impl DndSnapshot {
    pub fn to_json(&self) -> String {
        let wnf = match self.wnf_prev_profile {
            Some(v) => v.to_string(),
            None => "null".to_string(),
        };
        let toast_captured = match self.toast_prev_value {
            Some(_) => "true",
            None => "false",
        };
        let toast_val = match self.toast_prev_value {
            Some(Some(v)) => v.to_string(),
            _ => "null".to_string(),
        };
        format!(
            "{{\n  \"layer\": \"{}\",\n  \"wnf_prev_profile\": {},\n  \"toast_captured\": {},\n  \"toast_prev_value\": {}\n}}\n",
            self.layer.as_str(),
            wnf,
            toast_captured,
            toast_val
        )
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let layer_str = extract_json_string(raw, "layer")
            .ok_or_else(|| "missing `layer` in dnd-state.json".to_string())?;
        let layer = DndLayer::parse(&layer_str)?;
        let wnf_prev_profile = extract_json_opt_u32(raw, "wnf_prev_profile")?;
        let toast_captured = extract_json_bool(raw, "toast_captured").unwrap_or(false);
        let toast_raw = extract_json_opt_u32(raw, "toast_prev_value")?;

        let toast_prev_value = if toast_captured || layer == DndLayer::ToastEnabled {
            Some(toast_raw)
        } else {
            None
        };

        Ok(Self {
            layer,
            wnf_prev_profile,
            toast_prev_value,
        })
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create DND state dir: {e}"))?;
            }
        }
        fs::write(path, self.to_json()).map_err(|e| format!("failed to write dnd-state.json: {e}"))
    }

    pub fn load_from_path(path: &Path) -> Result<Option<Self>, String> {
        if !path.exists() {
            return Ok(None);
        }
        let raw =
            fs::read_to_string(path).map_err(|e| format!("failed to read dnd-state.json: {e}"))?;
        let parsed = Self::from_json(&raw)?;
        Ok(Some(parsed))
    }
}

pub fn default_dnd_state_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|base| base.join("hyperlock").join("dnd-state.json"))
}

pub fn remove_recovery_file(path: &Path) {
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

pub fn recover_pending_with<F>(path: &Path, mut restore_fn: F) -> Result<bool, String>
where
    F: FnMut(&DndSnapshot) -> Result<(), String>,
{
    let Some(snapshot) = DndSnapshot::load_from_path(path)? else {
        return Ok(false);
    };
    restore_fn(&snapshot)?;
    remove_recovery_file(path);
    Ok(true)
}

fn extract_json_field<'a>(raw: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let pos = raw.find(&needle)?;
    let after_key = &raw[pos + needle.len()..];
    let colon = after_key.find(':')?;
    let val_start = after_key[colon + 1..].trim_start();
    Some(val_start)
}

fn extract_json_string(raw: &str, key: &str) -> Option<String> {
    let val = extract_json_field(raw, key)?;
    let rest = val.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_json_opt_u32(raw: &str, key: &str) -> Result<Option<u32>, String> {
    let Some(val) = extract_json_field(raw, key) else {
        return Ok(None);
    };
    let token_end = val.find([',', '}', '\n', '\r']).unwrap_or(val.len());
    let token = val[..token_end].trim();
    if token == "null" {
        Ok(None)
    } else {
        token
            .parse::<u32>()
            .map(Some)
            .map_err(|e| format!("invalid integer `{token}` for `{key}`: {e}"))
    }
}

fn extract_json_bool(raw: &str, key: &str) -> Option<bool> {
    let val = extract_json_field(raw, key)?;
    let token_end = val.find([',', '}', '\n', '\r']).unwrap_or(val.len());
    match val[..token_end].trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_state_file(label: &str) -> PathBuf {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir()
            .join(format!("hyperlock_dnd_{label}_{nanos}_{id}"))
            .join("dnd-state.json")
    }

    #[test]
    fn snapshot_json_roundtrip_wnf_and_toast() {
        let wnf_snap = DndSnapshot {
            layer: DndLayer::Wnf,
            wnf_prev_profile: Some(1),
            toast_prev_value: None,
        };
        let encoded = wnf_snap.to_json();
        let decoded = DndSnapshot::from_json(&encoded).expect("decode wnf snapshot");
        assert_eq!(decoded, wnf_snap);

        let toast_absent_snap = DndSnapshot {
            layer: DndLayer::ToastEnabled,
            wnf_prev_profile: None,
            toast_prev_value: Some(None),
        };
        let encoded2 = toast_absent_snap.to_json();
        let decoded2 = DndSnapshot::from_json(&encoded2).expect("decode toast absent snapshot");
        assert_eq!(decoded2, toast_absent_snap);

        let toast_present_snap = DndSnapshot {
            layer: DndLayer::ToastEnabled,
            wnf_prev_profile: None,
            toast_prev_value: Some(Some(1)),
        };
        let encoded3 = toast_present_snap.to_json();
        let decoded3 = DndSnapshot::from_json(&encoded3).expect("decode toast present snapshot");
        assert_eq!(decoded3, toast_present_snap);
    }

    #[test]
    fn restore_selection_logic_respects_previous_values_and_defaults() {
        let snap_priority = DndSnapshot {
            layer: DndLayer::Wnf,
            wnf_prev_profile: Some(1),
            toast_prev_value: None,
        };
        assert_eq!(wnf_restore_target(Some(&snap_priority)), 1);
        assert_eq!(wnf_restore_target(None), 0);

        assert_eq!(toast_restore_action(Some(0)), ToastRestoreAction::Write(0));
        assert_eq!(toast_restore_action(Some(1)), ToastRestoreAction::Write(1));
        assert_eq!(toast_restore_action(None), ToastRestoreAction::Delete);
        assert_eq!(toast_fallback_default(), 1);
    }

    #[test]
    fn pending_recovery_restores_and_cleans_up_or_preserves_on_failure() {
        let path = temp_state_file("recovery");
        assert_eq!(
            recover_pending_with(&path, |_| Ok(())).expect("missing file is no-op"),
            false
        );

        let snap = DndSnapshot {
            layer: DndLayer::ToastEnabled,
            wnf_prev_profile: None,
            toast_prev_value: Some(Some(1)),
        };
        snap.save_to_path(&path).expect("save recovery snapshot");
        assert!(path.exists());

        // Simulated failure keeps recovery file intact for retry.
        let fail_res = recover_pending_with(&path, |_| Err("simulated failure".to_string()));
        assert!(fail_res.is_err());
        assert!(path.exists());

        // Successful restore removes recovery file cleanly.
        let mut observed = None;
        let ok_res = recover_pending_with(&path, |s| {
            observed = Some(s.clone());
            Ok(())
        })
        .expect("recover succeeds");
        assert!(ok_res);
        assert_eq!(observed, Some(snap));
        assert!(!path.exists());

        if let Some(parent) = path.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn malformed_snapshot_returns_diagnostic_error() {
        assert!(DndSnapshot::from_json("{}").is_err());
        assert!(DndSnapshot::from_json(r#"{"layer":"unknown"}"#).is_err());
        assert!(DndSnapshot::from_json(r#"{"layer":"wnf","wnf_prev_profile":"bad"}"#).is_err());
    }
}
