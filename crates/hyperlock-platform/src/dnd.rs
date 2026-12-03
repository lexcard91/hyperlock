use std::fs;
use std::path::{Path, PathBuf};

/// Persisted snapshot of Windows Core Audio `SystemSoundsSession` mute state prior to focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DndSnapshot {
    pub prev_muted: bool,
}

impl DndSnapshot {
    pub fn to_json(&self) -> String {
        format!(
            "{{\n  \"system_sounds_prev_muted\": {}\n}}\n",
            self.prev_muted
        )
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let prev_muted = extract_json_bool(raw, "system_sounds_prev_muted").ok_or_else(|| {
            "missing or invalid `system_sounds_prev_muted` in dnd-state.json".to_string()
        })?;
        Ok(Self { prev_muted })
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

pub fn core_audio_restore_target(snapshot: Option<&DndSnapshot>) -> bool {
    snapshot.map(|s| s.prev_muted).unwrap_or(false)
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
    fn snapshot_json_roundtrip_and_restore_target() {
        for prev in [false, true] {
            let snap = DndSnapshot { prev_muted: prev };
            let encoded = snap.to_json();
            let decoded = DndSnapshot::from_json(&encoded).expect("decode Core Audio snapshot");
            assert_eq!(decoded, snap);
            assert_eq!(core_audio_restore_target(Some(&decoded)), prev);
        }
        assert!(!core_audio_restore_target(None));
    }

    #[test]
    fn pending_recovery_restores_and_cleans_up_or_preserves_on_failure() {
        let path = temp_state_file("recovery");
        assert_eq!(
            recover_pending_with(&path, |_| Ok(())).expect("missing file is no-op"),
            false
        );

        let snap = DndSnapshot { prev_muted: false };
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
        assert!(DndSnapshot::from_json(r#"{"system_sounds_prev_muted":"yes"}"#).is_err());
    }
}
