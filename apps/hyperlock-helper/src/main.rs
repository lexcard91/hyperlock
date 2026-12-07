mod pipe;
#[cfg(target_os = "windows")]
mod service;

use std::collections::BTreeSet;
use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use thiserror::Error;

const START_MARKER: &str = "# >>> HYPERLOCK-START";
const END_MARKER: &str = "# <<< HYPERLOCK-END";

#[derive(Debug, Error)]
pub enum HelperError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("invalid CLI arguments: {0}")]
    InvalidArgs(String),

    #[error("invalid domain '{0}'")]
    InvalidDomain(String),

    #[error("malformed Hyperlock marker block in hosts file (missing closing marker)")]
    MalformedMarkers,

    #[error("DNS cache flush failed: {0}")]
    DnsFlush(String),

    #[cfg(target_os = "windows")]
    #[error("Windows service error: {0}")]
    Service(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CliCommand {
    Apply { domains: Vec<String> },
    Restore,
    Status,
    Service,
    InstallService,
    UninstallService,
    Help,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("hyperlock-helper error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), HelperError> {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let cmd = parse_cli_args(&args)?;
    let hosts_path = default_hosts_path();

    match cmd {
        CliCommand::Help => {
            println!(
                "Usage:\n  hyperlock-helper apply --domains <domain1,domain2,...>\n  hyperlock-helper restore\n  hyperlock-helper status\n  hyperlock-helper --service\n  hyperlock-helper --install-service\n  hyperlock-helper --uninstall-service"
            );
            Ok(())
        }
        CliCommand::Apply { domains } => {
            apply_to_file(&hosts_path, &domains)?;
            flush_dns_cache()?;
            Ok(())
        }
        CliCommand::Restore => {
            restore_file(&hosts_path)?;
            flush_dns_cache()?;
            Ok(())
        }
        CliCommand::Status => {
            let hosts_active = fs::read_to_string(&hosts_path)
                .map(|c| c.contains(START_MARKER))
                .unwrap_or(false);
            #[cfg(target_os = "windows")]
            let svc_state = match service::query_service_running() {
                Some(true) => "running",
                Some(false) => "stopped",
                None => "not_installed",
            };
            #[cfg(not(target_os = "windows"))]
            let svc_state = "unsupported";
            println!(
                "{{\"version\":\"{}\",\"service\":\"{}\",\"hosts_active\":{}}}",
                env!("CARGO_PKG_VERSION"),
                svc_state,
                hosts_active
            );
            Ok(())
        }
        CliCommand::Service => {
            #[cfg(target_os = "windows")]
            {
                service::run_service_dispatcher()
            }
            #[cfg(not(target_os = "windows"))]
            {
                Err(HelperError::InvalidArgs(
                    "'--service' is only supported on Windows".to_string(),
                ))
            }
        }
        CliCommand::InstallService => {
            #[cfg(target_os = "windows")]
            {
                service::install_and_start_service()
            }
            #[cfg(not(target_os = "windows"))]
            {
                Err(HelperError::InvalidArgs(
                    "'--install-service' is only supported on Windows".to_string(),
                ))
            }
        }
        CliCommand::UninstallService => {
            #[cfg(target_os = "windows")]
            {
                service::uninstall_service()
            }
            #[cfg(not(target_os = "windows"))]
            {
                Err(HelperError::InvalidArgs(
                    "'--uninstall-service' is only supported on Windows".to_string(),
                ))
            }
        }
    }
}

fn parse_cli_args(args: &[OsString]) -> Result<CliCommand, HelperError> {
    if args.is_empty() {
        return Err(HelperError::InvalidArgs(
            "expected subcommand 'apply', 'restore', 'status', or service flag".to_string(),
        ));
    }

    let sub = args[0]
        .to_str()
        .ok_or_else(|| HelperError::InvalidArgs("non-UTF-8 subcommand".to_string()))?;

    match sub {
        "-h" | "--help" | "help" => Ok(CliCommand::Help),
        "--service" => Ok(CliCommand::Service),
        "--install-service" => Ok(CliCommand::InstallService),
        "--uninstall-service" => Ok(CliCommand::UninstallService),
        "status" => {
            if args.len() > 1 {
                return Err(HelperError::InvalidArgs(
                    "'status' does not accept extra arguments".to_string(),
                ));
            }
            Ok(CliCommand::Status)
        }
        "restore" => {
            if args.len() > 1 {
                return Err(HelperError::InvalidArgs(
                    "'restore' does not accept extra arguments".to_string(),
                ));
            }
            Ok(CliCommand::Restore)
        }
        "apply" => {
            let mut domains_raw: Option<String> = None;
            let mut idx = 1;
            while idx < args.len() {
                let arg = args[idx]
                    .to_str()
                    .ok_or_else(|| HelperError::InvalidArgs("non-UTF-8 argument".to_string()))?;
                if arg == "--domains" {
                    idx += 1;
                    let value = args.get(idx).and_then(|v| v.to_str()).ok_or_else(|| {
                        HelperError::InvalidArgs("missing value for '--domains'".to_string())
                    })?;
                    domains_raw = Some(value.to_string());
                } else if let Some(value) = arg.strip_prefix("--domains=") {
                    domains_raw = Some(value.to_string());
                } else {
                    return Err(HelperError::InvalidArgs(format!(
                        "unexpected argument '{arg}'"
                    )));
                }
                idx += 1;
            }

            let raw = domains_raw.ok_or_else(|| {
                HelperError::InvalidArgs("'apply' requires '--domains <d1,d2,...>'".to_string())
            })?;
            let domains = parse_domains_csv(&raw)?;
            Ok(CliCommand::Apply { domains })
        }
        other => Err(HelperError::InvalidArgs(format!(
            "unknown subcommand '{other}'"
        ))),
    }
}

fn parse_domains_csv(raw: &str) -> Result<Vec<String>, HelperError> {
    let mut domains = Vec::new();
    for part in raw.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        domains.push(sanitize_domain(trimmed)?);
    }
    Ok(domains)
}

pub fn sanitize_domain(raw: &str) -> Result<String, HelperError> {
    if raw
        .chars()
        .any(|c| c.is_whitespace() || c == '#' || c.is_control())
    {
        return Err(HelperError::InvalidDomain(raw.to_string()));
    }
    let mut value = raw.trim().to_ascii_lowercase();
    if let Some(stripped) = value.strip_prefix("https://") {
        value = stripped.to_string();
    } else if let Some(stripped) = value.strip_prefix("http://") {
        value = stripped.to_string();
    }
    if let Some((host, _)) = value.split_once('/') {
        value = host.to_string();
    }
    if let Some((host, _)) = value.split_once(':') {
        value = host.to_string();
    }

    let cleaned = value.trim_start_matches("www.").trim_end_matches('.');
    if cleaned.is_empty()
        || cleaned.len() > 253
        || !cleaned.contains('.')
        || cleaned.starts_with('.')
        || cleaned.starts_with('-')
        || cleaned.ends_with('-')
        || cleaned.contains("..")
        || !cleaned
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err(HelperError::InvalidDomain(raw.to_string()));
    }
    Ok(cleaned.to_string())
}

pub fn default_hosts_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let system_root =
            env::var_os("SystemRoot").unwrap_or_else(|| OsString::from(r"C:\Windows"));
        PathBuf::from(system_root)
            .join("System32")
            .join("drivers")
            .join("etc")
            .join("hosts")
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from("/etc/hosts")
    }
}

pub fn apply_to_file(hosts_path: &Path, domains: &[String]) -> Result<(), HelperError> {
    let existing = match fs::read_to_string(hosts_path) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(HelperError::Io(err)),
    };

    let updated = apply_block_to_content(&existing, domains)?;
    atomic_write_preserving_permissions(hosts_path, updated.as_bytes())
}

pub fn restore_file(hosts_path: &Path) -> Result<(), HelperError> {
    cleanup_stale_tmp_files(hosts_path);
    let existing = match fs::read_to_string(hosts_path) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(HelperError::Io(err)),
    };

    let restored = restore_content(&existing)?;
    if restored == existing {
        return Ok(());
    }
    atomic_write_preserving_permissions(hosts_path, restored.as_bytes())
}

fn cleanup_stale_tmp_files(hosts_path: &Path) {
    let parent = match hosts_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => return,
    };
    let file_stem = hosts_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("hosts");
    let prefix = format!(".{file_stem}.hyperlock.");
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with(&prefix) && name_str.ends_with(".tmp") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

pub fn apply_block_to_content(existing: &str, domains: &[String]) -> Result<String, HelperError> {
    let line_ending = detect_line_ending(existing);
    let base = restore_content(existing)?;

    let mut host_entries = BTreeSet::new();
    for raw in domains {
        let domain = sanitize_domain(raw)?;
        host_entries.insert(domain.clone());
        host_entries.insert(format!("www.{domain}"));
    }

    if host_entries.is_empty() {
        return Ok(base);
    }

    let entries_bytes: usize = host_entries
        .iter()
        .map(|h| 8 + h.len() + line_ending.len())
        .sum();
    let needs_sep = !base.is_empty() && !base.ends_with('\n');
    let extra = usize::from(needs_sep) * line_ending.len()
        + START_MARKER.len()
        + END_MARKER.len()
        + line_ending.len() * 2
        + entries_bytes;
    let mut out = String::with_capacity(base.len().saturating_add(extra));
    out.push_str(&base);
    if needs_sep {
        out.push_str(line_ending);
    }

    out.push_str(START_MARKER);
    out.push_str(line_ending);
    for host in host_entries {
        out.push_str("0.0.0.0 ");
        out.push_str(&host);
        out.push_str(line_ending);
    }
    out.push_str(END_MARKER);
    out.push_str(line_ending);

    Ok(out)
}

pub fn restore_content(existing: &str) -> Result<String, HelperError> {
    let line_ending = detect_line_ending(existing);
    let had_trailing_newline = existing.ends_with('\n');
    let mut kept_lines: Vec<&str> = Vec::new();
    let mut in_block = false;

    for raw_line in existing.lines() {
        let trimmed = raw_line.trim();
        if !in_block {
            if trimmed == START_MARKER {
                in_block = true;
            } else {
                kept_lines.push(raw_line);
            }
        } else if trimmed == END_MARKER {
            in_block = false;
        }
    }

    if in_block {
        return Err(HelperError::MalformedMarkers);
    }

    if kept_lines.is_empty() {
        return Ok(String::new());
    }

    let mut out = kept_lines.join(line_ending);
    if had_trailing_newline {
        out.push_str(line_ending);
    }
    Ok(out)
}

fn detect_line_ending(content: &str) -> &'static str {
    if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

fn atomic_write_preserving_permissions(path: &Path, bytes: &[u8]) -> Result<(), HelperError> {
    let existing_perms = fs::metadata(path).ok().map(|m| m.permissions());

    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    if !parent.exists() {
        fs::create_dir_all(parent)?;
    }

    let file_stem = path.file_name().and_then(|n| n.to_str()).unwrap_or("hosts");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path = parent.join(format!(
        ".{file_stem}.hyperlock.{}.{nanos}.tmp",
        std::process::id()
    ));

    let write_res = (|| -> Result<(), HelperError> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        if let Some(perms) = existing_perms {
            fs::set_permissions(&tmp_path, perms)?;
        }

        let mut last_err = None;
        for attempt in 0..5 {
            match fs::rename(&tmp_path, path) {
                Ok(()) => {
                    last_err = None;
                    break;
                }
                Err(err) if attempt < 4 => {
                    last_err = Some(err);
                    std::thread::sleep(std::time::Duration::from_millis(40));
                }
                Err(err) => {
                    last_err = Some(err);
                    break;
                }
            }
        }
        if let Some(err) = last_err {
            return Err(HelperError::Io(err));
        }
        Ok(())
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    write_res
}

fn flush_dns_cache() -> Result<(), HelperError> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let status = Command::new("ipconfig")
            .arg("/flushdns")
            .creation_flags(CREATE_NO_WINDOW)
            .status()?;
        if !status.success() {
            return Err(HelperError::DnsFlush(format!(
                "ipconfig /flushdns exited with {status}"
            )));
        }
    }

    #[cfg(target_os = "macos")]
    {
        let status = Command::new("dscacheutil").arg("-flushcache").status()?;
        if !status.success() {
            return Err(HelperError::DnsFlush(format!(
                "dscacheutil -flushcache exited with {status}"
            )));
        }
        let _ = Command::new("killall")
            .args(["-HUP", "mDNSResponder"])
            .status();
    }

    #[cfg(target_os = "linux")]
    {
        // Ignore errors if systemd-resolved is not active on this distribution.
        let _ = Command::new("resolvectl").arg("flush-caches").status();
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_hosts(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "hyperlock_hosts_{label}_{}_{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn cli_parses_apply_and_restore_safely() {
        let apply = parse_cli_args(&[
            OsString::from("apply"),
            OsString::from("--domains"),
            OsString::from("youtube.com,x.com,reddit.com"),
        ])
        .expect("parse apply");
        assert_eq!(
            apply,
            CliCommand::Apply {
                domains: vec![
                    "youtube.com".to_string(),
                    "x.com".to_string(),
                    "reddit.com".to_string(),
                ]
            }
        );

        let apply_eq = parse_cli_args(&[
            OsString::from("apply"),
            OsString::from("--domains=https://www.youtube.com/feed"),
        ])
        .expect("parse apply=");
        assert_eq!(
            apply_eq,
            CliCommand::Apply {
                domains: vec!["youtube.com".to_string()]
            }
        );

        let restore = parse_cli_args(&[OsString::from("restore")]).expect("parse restore");
        assert_eq!(restore, CliCommand::Restore);

        assert!(parse_cli_args(&[]).is_err());
        assert!(parse_cli_args(&[OsString::from("apply")]).is_err());
        assert!(parse_cli_args(&[
            OsString::from("apply"),
            OsString::from("--domains"),
            OsString::from("bad host\n0.0.0.0"),
        ])
        .is_err());
    }

    #[test]
    fn multiple_apply_and_restore_cycles_preserve_user_entries_exactly() {
        let dir = unique_temp_hosts("cycles");
        fs::create_dir_all(&dir).expect("create temp dir");
        let hosts_path = dir.join("hosts");

        let original = "127.0.0.1 localhost\n::1 localhost\n10.0.0.5 dev.internal\n";
        fs::write(&hosts_path, original).expect("write original hosts");

        // Cycle 1: apply youtube.com & x.com
        apply_to_file(
            &hosts_path,
            &["youtube.com".to_string(), "x.com".to_string()],
        )
        .expect("apply cycle 1");
        let after_c1 = fs::read_to_string(&hosts_path).expect("read after c1");
        assert!(after_c1.starts_with(original));
        assert!(after_c1.contains(START_MARKER));
        assert!(after_c1.contains("0.0.0.0 youtube.com\n"));
        assert!(after_c1.contains("0.0.0.0 www.youtube.com\n"));
        assert!(after_c1.contains("0.0.0.0 x.com\n"));
        assert!(after_c1.contains("0.0.0.0 www.x.com\n"));
        assert!(after_c1.contains(END_MARKER));

        // Cycle 2: overwrite active block with reddit.com (must not duplicate blocks or leave x.com)
        apply_to_file(&hosts_path, &["www.reddit.com".to_string()]).expect("apply cycle 2");
        let after_c2 = fs::read_to_string(&hosts_path).expect("read after c2");
        assert_eq!(after_c2.matches(START_MARKER).count(), 1);
        assert_eq!(after_c2.matches(END_MARKER).count(), 1);
        assert!(!after_c2.contains("youtube.com"));
        assert!(!after_c2.contains("x.com"));
        assert!(after_c2.contains("0.0.0.0 reddit.com\n"));
        assert!(after_c2.contains("0.0.0.0 www.reddit.com\n"));

        // Cycle 3: restore must reproduce original byte-for-byte
        restore_file(&hosts_path).expect("restore 1");
        let after_r1 = fs::read_to_string(&hosts_path).expect("read after r1");
        assert_eq!(after_r1, original);

        // Cycle 4: idempotent second restore
        restore_file(&hosts_path).expect("restore 2");
        let after_r2 = fs::read_to_string(&hosts_path).expect("read after r2");
        assert_eq!(after_r2, original);

        // Cycle 5: apply again and restore again
        apply_to_file(&hosts_path, &["news.ycombinator.com".to_string()]).expect("apply cycle 5");
        restore_file(&hosts_path).expect("restore 3");
        let after_r3 = fs::read_to_string(&hosts_path).expect("read after r3");
        assert_eq!(after_r3, original);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn preserves_crlf_and_handles_missing_trailing_newline_and_malformed_markers() {
        let crlf_original = "127.0.0.1 localhost\r\n::1 localhost\r\n";
        let applied =
            apply_block_to_content(crlf_original, &["x.com".to_string()]).expect("apply crlf");
        assert!(applied.contains("0.0.0.0 x.com\r\n"));
        let restored = restore_content(&applied).expect("restore crlf");
        assert_eq!(restored, crlf_original);

        let no_nl = "127.0.0.1 localhost";
        let applied_no_nl =
            apply_block_to_content(no_nl, &["x.com".to_string()]).expect("apply no trailing nl");
        assert!(applied_no_nl.starts_with("127.0.0.1 localhost\n# >>> HYPERLOCK-START\n"));
        let restored_no_nl = restore_content(&applied_no_nl).expect("restore no nl");
        assert_eq!(restored_no_nl, "127.0.0.1 localhost\n");

        let malformed = "127.0.0.1 localhost\n# >>> HYPERLOCK-START\n0.0.0.0 x.com\n";
        assert!(matches!(
            restore_content(malformed),
            Err(HelperError::MalformedMarkers)
        ));
    }

    #[test]
    fn stress_100_cycles_large_hosts_preserves_every_custom_entry_byte_for_byte() {
        let dir = unique_temp_hosts("stress100");
        fs::create_dir_all(&dir).expect("create temp dir");
        let hosts_path = dir.join("hosts");

        let mut original = String::from("# Custom corporate & dev entries — café UTF-8\r\n");
        for i in 0..500 {
            original.push_str(&format!(
                "10.10.{}.{}\tservice-{i}.internal\t# keep\r\n",
                i / 250,
                (i % 250) + 1
            ));
        }
        fs::write(&hosts_path, &original).expect("write large hosts");

        let domains = vec![
            "youtube.com".to_string(),
            "x.com".to_string(),
            "reddit.com".to_string(),
            "twitch.tv".to_string(),
        ];

        for cycle in 0..100 {
            let subset = &domains[..(cycle % domains.len()) + 1];
            apply_to_file(&hosts_path, subset).expect("stress apply");
            if cycle % 3 == 0 {
                restore_file(&hosts_path).expect("stress restore");
                let after = fs::read_to_string(&hosts_path).expect("read restored");
                assert_eq!(after, original);
            }
        }

        restore_file(&hosts_path).expect("final restore");
        assert_eq!(
            fs::read_to_string(&hosts_path).expect("final read"),
            original
        );

        let leftovers: Vec<_> = fs::read_dir(&dir)
            .expect("read dir")
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "expected zero stale .tmp files");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_file_cleans_stale_tmp_files_from_aborted_writes() {
        let dir = unique_temp_hosts("staletmp");
        fs::create_dir_all(&dir).expect("create temp dir");
        let hosts_path = dir.join("hosts");
        let stale_tmp = dir.join(".hosts.hyperlock.99999.123456.tmp");
        let unrelated = dir.join("hosts.bak");

        fs::write(
            &hosts_path,
            "127.0.0.1 localhost\n# >>> HYPERLOCK-START\n0.0.0.0 x.com\n# <<< HYPERLOCK-END\n",
        )
        .expect("write dirty hosts");
        fs::write(&stale_tmp, "partial write").expect("write stale tmp");
        fs::write(&unrelated, "user backup").expect("write unrelated");

        restore_file(&hosts_path).expect("restore");

        assert_eq!(
            fs::read_to_string(&hosts_path).expect("read hosts"),
            "127.0.0.1 localhost\n"
        );
        assert!(!stale_tmp.exists(), "stale hyperlock tmp must be cleaned");
        assert!(unrelated.exists(), "unrelated user files must remain");

        let _ = fs::remove_dir_all(&dir);
    }
}
