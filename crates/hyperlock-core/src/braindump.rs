use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};

use crate::CoreError;

pub fn default_brain_dump_path() -> Result<PathBuf, CoreError> {
    let home = dirs::home_dir().ok_or(CoreError::MissingHomeDirectory)?;
    Ok(home.join("Hyperlock").join("brain-dump.md"))
}

pub fn append_note(note: &str) -> Result<bool, CoreError> {
    let path = default_brain_dump_path()?;
    append_note_to_path(&path, note, Local::now())
}

pub fn append_note_to_path(
    path: &Path,
    note: &str,
    timestamp: DateTime<Local>,
) -> Result<bool, CoreError> {
    let sanitized = note
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");

    if sanitized.is_empty() {
        return Ok(false);
    }

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(
        file,
        "- [{}] {}",
        timestamp.format("%Y-%m-%d %H:%M:%S"),
        sanitized
    )?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn append_only_brain_dump_preserves_history_and_skips_empty() {
        let dir = std::env::temp_dir().join(format!("hyperlock_bd_{}", rand::random::<u64>()));
        let dump_path = dir.join("Hyperlock").join("brain-dump.md");
        let ts = Local
            .with_ymd_and_hms(2026, 12, 2, 9, 30, 0)
            .single()
            .expect("valid timestamp");

        assert!(!append_note_to_path(&dump_path, "   \n  ", ts).expect("empty note ok"));
        assert!(!dump_path.exists());

        assert!(append_note_to_path(&dump_path, "Comprar café", ts).expect("append first"));
        assert!(append_note_to_path(&dump_path, "Revisar PR\nmañana", ts).expect("append second"));

        let content = fs::read_to_string(&dump_path).expect("read brain dump");
        assert_eq!(
            content,
            "- [2026-12-02 09:30:00] Comprar café\n- [2026-12-02 09:30:00] Revisar PR mañana\n"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
