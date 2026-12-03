use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use hyperlock_platform::ServiceStatus;

use crate::updater::REPO_SLUG;

const MAX_LOG_BYTES: u64 = 256 * 1024;
const KEEP_LOG_BYTES: u64 = 128 * 1024;
const MAX_FEEDBACK_URL_LEN: usize = 1900;

static LOG_MUTEX: Mutex<()> = Mutex::new(());

pub fn default_log_path() -> PathBuf {
    dirs::data_local_dir()
        .map(|d| d.join("hyperlock").join("hyperlock.log"))
        .unwrap_or_else(|| std::env::temp_dir().join("hyperlock.log"))
}

pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_string()
        };
        log_diagnostic("panic", &format!("at {location}: {payload}"));
        previous(info);
    }));
}

pub fn log_diagnostic(area: &str, detail: &str) {
    let path = default_log_path();
    let _ = append_diagnostic_to(&path, area, detail);
}

fn append_diagnostic_to(path: &Path, area: &str, detail: &str) -> Result<(), String> {
    let _guard = LOG_MUTEX
        .lock()
        .map_err(|_| "diagnostic log mutex poisoned".to_string())?;

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create log dir failed: {e}"))?;
    }

    if let Ok(meta) = fs::metadata(path) {
        if meta.len() > MAX_LOG_BYTES {
            let _ = trim_log_tail(path, KEEP_LOG_BYTES);
        }
    }

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("open log failed: {e}"))?;

    let clean_detail = detail.replace(['\r', '\n'], " ");
    let stamp = Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    writeln!(file, "[{stamp}] [{area}] {clean_detail}")
        .map_err(|e| format!("write log failed: {e}"))?;
    Ok(())
}

fn trim_log_tail(path: &Path, keep_bytes: u64) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .read(true)
        .open(path)
        .map_err(|e| format!("open log for trim failed: {e}"))?;
    let len = file
        .metadata()
        .map_err(|e| format!("stat log failed: {e}"))?
        .len();
    if len <= keep_bytes {
        return Ok(());
    }
    file.seek(SeekFrom::Start(len - keep_bytes))
        .map_err(|e| format!("seek log failed: {e}"))?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf)
        .map_err(|e| format!("read log tail failed: {e}"))?;
    let text = String::from_utf8_lossy(&buf);
    let aligned = text
        .find('\n')
        .map(|idx| &text[idx + 1..])
        .unwrap_or(text.as_ref());
    fs::write(path, aligned.as_bytes()).map_err(|e| format!("rewrite trimmed log failed: {e}"))
}

pub fn read_recent_logs(max_lines: usize) -> String {
    read_recent_logs_from(&default_log_path(), max_lines)
}

pub fn read_recent_logs_from(path: &Path, max_lines: usize) -> String {
    let Ok(content) = fs::read_to_string(path) else {
        return "Sin errores registrados.".to_string();
    };
    let lines: Vec<&str> = content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return "Sin errores registrados.".to_string();
    }
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

pub fn service_status_label(status: ServiceStatus) -> &'static str {
    if cfg!(not(target_os = "windows")) {
        return "No aplica (helper CLI)";
    }
    match status {
        ServiceStatus::Active => "Activo",
        ServiceStatus::InstalledStopped => "Instalado (detenido)",
        ServiceStatus::NotInstalled => "No instalado",
    }
}

pub fn format_diagnostic_report(
    version: &str,
    service_status: ServiceStatus,
    update_summary: &str,
    recent_logs: &str,
) -> String {
    format!(
        "### Entorno\n\
- **Versión:** v{version}\n\
- **Sistema:** {os} ({arch})\n\
- **Servicio web:** {service}\n\
- **Actualizador:** {update_summary}\n\n\
### Registro reciente (`hyperlock.log`)\n\
```text\n\
{recent_logs}\n\
```\n",
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        service = service_status_label(service_status),
    )
}

pub fn build_github_feedback_url(
    version: &str,
    service_status: ServiceStatus,
    update_summary: &str,
    recent_logs: &str,
) -> String {
    let base = format!("https://github.com/{REPO_SLUG}/issues/new");
    let title = format!("Feedback / Error en Hyperlock v{version}");

    let log_lines: Vec<&str> = recent_logs.lines().collect();
    let mut keep = log_lines.len().min(12);

    loop {
        let slice = if keep == 0 {
            "(ver copia de diagnóstico o archivo hyperlock.log)".to_string()
        } else {
            let start = log_lines.len().saturating_sub(keep);
            log_lines[start..].join("\n")
        };

        let body = format!(
            "### Descripción\n\
Describe qué ocurrió o qué mejora te gustaría ver:\n\n\n\
{}",
            format_diagnostic_report(version, service_status, update_summary, &slice)
        );
        let url = format!(
            "{base}?labels=feedback&title={}&body={}",
            percent_encode(&title),
            percent_encode(&body),
        );
        if url.len() <= MAX_FEEDBACK_URL_LEN || keep == 0 {
            return url;
        }
        keep /= 2;
    }
}

fn percent_encode(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            b' ' => out.push_str("%20"),
            b => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0x0F) as usize] as char);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_diagnostic_writes_and_reads_recent_lines() {
        let dir = std::env::temp_dir().join(format!("hyperlock_diag_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("hyperlock.log");

        assert_eq!(read_recent_logs_from(&path, 5), "Sin errores registrados.");

        append_diagnostic_to(&path, "updater", "timeout connecting").expect("append 1");
        append_diagnostic_to(&path, "guard", "line1\nline2").expect("append 2");

        let recent = read_recent_logs_from(&path, 5);
        assert!(recent.contains("[updater] timeout connecting"));
        assert!(recent.contains("[guard] line1 line2"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn percent_encoding_and_url_length_stay_bounded() {
        let long_logs = (0..40)
            .map(|i| format!("[2026-12-03T12:00:00Z] [guard] error sample line {i} with details"))
            .collect::<Vec<_>>()
            .join("\n");

        let url = build_github_feedback_url("0.2.1", ServiceStatus::Active, "Al día", &long_logs);
        assert!(url.starts_with("https://github.com/lexcard91/hyperlock/issues/new?"));
        assert!(url.len() <= MAX_FEEDBACK_URL_LEN);
        assert!(!url.contains(' '));
        assert!(!url.contains('\n'));
    }
}
