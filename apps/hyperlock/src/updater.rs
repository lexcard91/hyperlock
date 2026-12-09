use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;

pub const REPO_SLUG: &str = "lexcard91/hyperlock";
pub const REPO_RELEASES_URL: &str = "https://github.com/lexcard91/hyperlock/releases";
const LATEST_RELEASE_API: &str = "https://api.github.com/repos/lexcard91/hyperlock/releases/latest";
const RELEASES_LIST_API: &str =
    "https://api.github.com/repos/lexcard91/hyperlock/releases?per_page=5";

pub fn release_tag_url_for_version(version: &str) -> String {
    let clean = version.trim().trim_start_matches(['v', 'V']);
    format!("{REPO_RELEASES_URL}/tag/v{clean}")
}

pub fn current_release_tag_url() -> String {
    release_tag_url_for_version(env!("CARGO_PKG_VERSION"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    pub html_url: String,
    pub asset_name: Option<String>,
    pub asset_download_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Unavailable,
    Downloading(ReleaseInfo),
    Downloaded {
        release: ReleaseInfo,
        saved_path: PathBuf,
    },
}

#[derive(Debug, Deserialize)]
struct GitHubReleasePayload {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubAssetPayload>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubAssetPayload {
    pub name: String,
    pub browser_download_url: String,
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

fn arch_matches(lower: &str, target_arch: &str) -> bool {
    match target_arch {
        "aarch64" | "arm64" => lower.contains("aarch64") || lower.contains("arm64"),
        "x86_64" | "amd64" | "x64" => {
            lower.contains("x86_64") || lower.contains("amd64") || lower.contains("x64")
        }
        other => lower.contains(&other.to_lowercase()),
    }
}

pub fn select_asset_for_target<'a>(
    assets: &'a [GitHubAssetPayload],
    target_os: &str,
    target_arch: &str,
) -> Option<&'a GitHubAssetPayload> {
    let score = |name: &str| -> u8 {
        let lower = name.to_lowercase();
        match target_os {
            "windows" => {
                if lower.ends_with("-setup.exe")
                    || (lower.contains("setup") && lower.ends_with(".exe"))
                {
                    6
                } else if lower.ends_with(".exe") {
                    5
                } else if lower.ends_with(".msi") {
                    4
                } else if lower.ends_with(".zip")
                    && lower.contains("windows")
                    && arch_matches(&lower, target_arch)
                {
                    3
                } else if lower.ends_with(".zip") && lower.contains("win") {
                    2
                } else {
                    0
                }
            }
            "macos" => {
                if lower.ends_with(".dmg") && arch_matches(&lower, target_arch) {
                    6
                } else if lower.ends_with(".dmg")
                    && !lower.contains("aarch64")
                    && !lower.contains("arm64")
                    && !lower.contains("x86_64")
                {
                    4
                } else if lower.ends_with(".dmg") {
                    3
                } else if lower.ends_with(".pkg") {
                    2
                } else if (lower.ends_with(".tar.gz") || lower.ends_with(".zip"))
                    && (lower.contains("mac") || lower.contains("darwin"))
                {
                    1
                } else {
                    0
                }
            }
            _ => {
                if lower.ends_with(".deb") && arch_matches(&lower, target_arch) {
                    6
                } else if lower.ends_with(".deb") {
                    5
                } else if lower.ends_with(".appimage") {
                    4
                } else if lower.ends_with(".tar.gz")
                    && lower.contains("linux")
                    && arch_matches(&lower, target_arch)
                {
                    3
                } else if lower.ends_with(".tar.gz") && lower.contains("linux") {
                    2
                } else {
                    0
                }
            }
        }
    };

    assets
        .iter()
        .filter_map(|a| {
            let s = score(&a.name);
            if s > 0 {
                Some((s, a))
            } else {
                None
            }
        })
        .max_by_key(|(s, _)| *s)
        .map(|(_, a)| a)
}

#[allow(dead_code)]
pub fn select_asset_for_os<'a>(
    assets: &'a [GitHubAssetPayload],
    target_os: &str,
) -> Option<&'a GitHubAssetPayload> {
    select_asset_for_target(assets, target_os, std::env::consts::ARCH)
}

fn evaluate_release_payload(
    payload: GitHubReleasePayload,
    current_version: &str,
    target_os: &str,
    target_arch: &str,
) -> UpdateStatus {
    if payload.draft || payload.prerelease {
        return UpdateStatus::UpToDate;
    }

    if !is_newer_version(current_version, &payload.tag_name) {
        return UpdateStatus::UpToDate;
    }

    let chosen = select_asset_for_target(&payload.assets, target_os, target_arch);
    let version = payload
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();

    UpdateStatus::Available(ReleaseInfo {
        tag: payload.tag_name,
        version,
        html_url: payload.html_url,
        asset_name: chosen.map(|a| a.name.clone()),
        asset_download_url: chosen.map(|a| a.browser_download_url.clone()),
    })
}

pub fn parse_release_payload_for(
    json_body: &str,
    current_version: &str,
    target_os: &str,
    target_arch: &str,
) -> UpdateStatus {
    let Ok(payload) = serde_json::from_str::<GitHubReleasePayload>(json_body) else {
        return UpdateStatus::Unavailable;
    };
    evaluate_release_payload(payload, current_version, target_os, target_arch)
}

#[allow(dead_code)]
pub fn parse_release_payload(
    json_body: &str,
    current_version: &str,
    target_os: &str,
) -> UpdateStatus {
    parse_release_payload_for(
        json_body,
        current_version,
        target_os,
        std::env::consts::ARCH,
    )
}

pub fn parse_releases_list_payload_for(
    json_body: &str,
    current_version: &str,
    target_os: &str,
    target_arch: &str,
) -> UpdateStatus {
    let Ok(list) = serde_json::from_str::<Vec<GitHubReleasePayload>>(json_body) else {
        return UpdateStatus::Unavailable;
    };
    if let Some(stable) = list.into_iter().find(|r| !r.draft && !r.prerelease) {
        evaluate_release_payload(stable, current_version, target_os, target_arch)
    } else {
        UpdateStatus::UpToDate
    }
}

#[allow(dead_code)]
pub fn parse_releases_list_payload(
    json_body: &str,
    current_version: &str,
    target_os: &str,
) -> UpdateStatus {
    parse_releases_list_payload_for(
        json_body,
        current_version,
        target_os,
        std::env::consts::ARCH,
    )
}

fn build_http_agent(connect_secs: u64, read_secs: u64) -> Result<ureq::Agent, String> {
    let connector = ureq::native_tls::TlsConnector::new()
        .map_err(|e| format!("No se pudo inicializar TLS nativo: {e}"))?;
    Ok(ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(connect_secs))
        .timeout_read(Duration::from_secs(read_secs))
        .tls_connector(Arc::new(connector))
        .build())
}

pub fn parse_expanded_assets_html(html: &str, tag: &str) -> Vec<GitHubAssetPayload> {
    let prefix = format!("/{REPO_SLUG}/releases/download/{tag}/");
    let mut assets = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut rest = html;

    while let Some(pos) = rest.find(&prefix) {
        let after = &rest[pos + prefix.len()..];
        let end = after
            .find(['"', '\'', '?', '#', '<', ' ', '\n', '\r'])
            .unwrap_or(after.len());
        let name = &after[..end];
        if !name.is_empty() && !name.contains('/') && seen.insert(name.to_string()) {
            assets.push(GitHubAssetPayload {
                name: name.to_string(),
                browser_download_url: format!("https://github.com{prefix}{name}"),
            });
        }
        rest = &after[end..];
    }

    assets
}

fn check_latest_release_via_web(
    agent: &ureq::Agent,
    current_version: &str,
    ua: &str,
    target_os: &str,
    target_arch: &str,
) -> Option<UpdateStatus> {
    let latest_web = format!("{REPO_RELEASES_URL}/latest");
    let response = agent
        .get(&latest_web)
        .set("User-Agent", ua)
        .set("Accept", "text/html,application/xhtml+xml")
        .call()
        .ok()?;
    let final_url = response.get_url().to_string();
    let (_, raw_tag) = final_url.rsplit_once("/releases/tag/")?;
    let tag = raw_tag
        .split(['?', '#', '/'])
        .next()
        .unwrap_or(raw_tag)
        .trim();
    if tag.is_empty() {
        return None;
    }

    if !is_newer_version(current_version, tag) {
        return Some(UpdateStatus::UpToDate);
    }

    let expanded_url = format!("{REPO_RELEASES_URL}/expanded_assets/{tag}");
    let assets = agent
        .get(&expanded_url)
        .set("User-Agent", ua)
        .set("Accept", "text/html")
        .call()
        .ok()
        .and_then(|resp| resp.into_string().ok())
        .map(|html| parse_expanded_assets_html(&html, tag))
        .unwrap_or_default();

    let chosen = select_asset_for_target(&assets, target_os, target_arch);
    let version = tag.trim_start_matches(['v', 'V']).to_string();

    Some(UpdateStatus::Available(ReleaseInfo {
        tag: tag.to_string(),
        version,
        html_url: format!("{REPO_RELEASES_URL}/tag/{tag}"),
        asset_name: chosen.map(|a| a.name.clone()),
        asset_download_url: chosen.map(|a| a.browser_download_url.clone()),
    }))
}

pub fn check_latest_release(current_version: &str) -> UpdateStatus {
    let Ok(agent) = build_http_agent(4, 6) else {
        return UpdateStatus::Unavailable;
    };

    let ua = format!("hyperlock/{current_version}");
    if let Ok(response) = agent
        .get(LATEST_RELEASE_API)
        .set("User-Agent", &ua)
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        if response.status() == 200 {
            if let Ok(body) = response.into_string() {
                return parse_release_payload_for(
                    &body,
                    current_version,
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                );
            }
        }
    }

    if let Ok(response) = agent
        .get(RELEASES_LIST_API)
        .set("User-Agent", &ua)
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        if response.status() == 200 {
            if let Ok(body) = response.into_string() {
                return parse_releases_list_payload_for(
                    &body,
                    current_version,
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                );
            }
        }
    }

    if let Some(web_status) = check_latest_release_via_web(
        &agent,
        current_version,
        &ua,
        std::env::consts::OS,
        std::env::consts::ARCH,
    ) {
        return web_status;
    }

    UpdateStatus::Unavailable
}

pub fn download_release_asset(
    url: &str,
    filename: &str,
    current_version: &str,
) -> Result<PathBuf, String> {
    let target_dir = dirs::download_dir()
        .or_else(|| dirs::data_local_dir().map(|d| d.join("hyperlock").join("updates")))
        .ok_or_else(|| "No se encontró carpeta de descargas".to_string())?;
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("No se pudo preparar carpeta de descargas: {e}"))?;

    let safe_name = std::path::Path::new(filename)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("hyperlock-update.bin");
    let dest = target_dir.join(safe_name);

    let agent = build_http_agent(6, 60)?;

    let ua = format!("hyperlock/{current_version}");
    let response = agent
        .get(url)
        .set("User-Agent", &ua)
        .call()
        .map_err(|e| format!("Error descargando actualización: {e}"))?;

    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(256 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Error leyendo archivo descargado: {e}"))?;

    fs::write(&dest, &bytes).map_err(|e| format!("No se pudo guardar actualización: {e}"))?;
    Ok(dest)
}

pub fn launch_update_installer(path: &std::path::Path) -> Result<bool, String> {
    if !path.exists() {
        return Err(format!("No se encontró el instalador: {}", path.display()));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    #[cfg(target_os = "windows")]
    {
        if ext == "exe" {
            std::process::Command::new(path)
                .spawn()
                .map_err(|e| format!("No se pudo ejecutar el instalador: {e}"))?;
            return Ok(true);
        }
        if ext == "msi" {
            std::process::Command::new("msiexec")
                .arg("/i")
                .arg(path)
                .spawn()
                .map_err(|e| format!("No se pudo ejecutar msiexec: {e}"))?;
            return Ok(true);
        }
        let target = path.parent().unwrap_or(path);
        std::process::Command::new("explorer")
            .arg(target)
            .spawn()
            .map_err(|e| format!("No se pudo abrir la carpeta de descarga: {e}"))?;
        return Ok(false);
    }

    #[cfg(target_os = "macos")]
    {
        let _ = ext;
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("No se pudo abrir el paquete: {e}"))?;
        Ok(false)
    }

    #[cfg(target_os = "linux")]
    {
        let _ = ext;
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("No se pudo abrir el instalador: {e}"))?;
        Ok(false)
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = ext;
        Err("Instalación automática no soportada en este sistema".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(is_newer_version("0.1.2", "0.2.0"));
        assert!(!is_newer_version("0.1.2", "v0.1.2"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(!is_newer_version("0.1.0", "invalid"));
    }

    #[test]
    fn parses_release_and_picks_os_installer_asset() {
        let json = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/lexcard91/hyperlock/releases/tag/v0.2.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "Hyperlock-0.2.0-windows-x64-portable.zip",
                    "browser_download_url": "https://example.com/portable.zip"
                },
                {
                    "name": "Hyperlock-0.2.0-windows-x64-setup.exe",
                    "browser_download_url": "https://example.com/setup.exe"
                },
                {
                    "name": "Hyperlock-0.2.0.dmg",
                    "browser_download_url": "https://example.com/hyperlock.dmg"
                }
            ]
        }"#;

        match parse_release_payload(json, "0.1.0", "windows") {
            UpdateStatus::Available(info) => {
                assert_eq!(info.tag, "v0.2.0");
                assert_eq!(
                    info.asset_name.as_deref(),
                    Some("Hyperlock-0.2.0-windows-x64-setup.exe")
                );
            }
            other => panic!("expected Available, got {other:?}"),
        }

        match parse_release_payload(json, "0.2.0", "windows") {
            UpdateStatus::UpToDate => {}
            other => panic!("expected UpToDate, got {other:?}"),
        }

        match parse_release_payload("not-json", "0.1.0", "windows") {
            UpdateStatus::Unavailable => {}
            other => panic!("expected Unavailable, got {other:?}"),
        }
    }

    #[test]
    fn parses_releases_list_fallback_skips_prerelease_and_draft() {
        let json = r#"[
            {
                "tag_name": "v0.3.0-beta.1",
                "html_url": "https://example.com/beta",
                "draft": false,
                "prerelease": true,
                "assets": []
            },
            {
                "tag_name": "v0.2.1",
                "html_url": "https://example.com/v0.2.1",
                "draft": false,
                "prerelease": false,
                "assets": [
                    {
                        "name": "Hyperlock-0.2.1-windows-x64-setup.exe",
                        "browser_download_url": "https://example.com/setup-0.2.1.exe"
                    }
                ]
            }
        ]"#;

        match parse_releases_list_payload(json, "0.1.2", "windows") {
            UpdateStatus::Available(info) => {
                assert_eq!(info.tag, "v0.2.1");
                assert_eq!(
                    info.asset_name.as_deref(),
                    Some("Hyperlock-0.2.1-windows-x64-setup.exe")
                );
            }
            other => panic!("expected Available, got {other:?}"),
        }
    }

    #[test]
    fn picks_standard_ci_artifacts_by_os_and_arch() {
        let json = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/lexcard91/hyperlock/releases/tag/v0.2.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "Hyperlock-0.2.0-windows-x64-setup.exe",
                    "browser_download_url": "https://example.com/Hyperlock-0.2.0-windows-x64-setup.exe"
                },
                {
                    "name": "hyperlock-v0.2.0-windows-x86_64.zip",
                    "browser_download_url": "https://example.com/hyperlock-v0.2.0-windows-x86_64.zip"
                },
                {
                    "name": "hyperlock-v0.2.0-linux-x86_64.tar.gz",
                    "browser_download_url": "https://example.com/hyperlock-v0.2.0-linux-x86_64.tar.gz"
                },
                {
                    "name": "hyperlock_0.2.0_amd64.deb",
                    "browser_download_url": "https://example.com/hyperlock_0.2.0_amd64.deb"
                },
                {
                    "name": "hyperlock-v0.2.0-macos-aarch64.dmg",
                    "browser_download_url": "https://example.com/hyperlock-v0.2.0-macos-aarch64.dmg"
                },
                {
                    "name": "hyperlock-v0.2.0-macos-x86_64.dmg",
                    "browser_download_url": "https://example.com/hyperlock-v0.2.0-macos-x86_64.dmg"
                },
                {
                    "name": "SHA256SUMS.txt",
                    "browser_download_url": "https://example.com/SHA256SUMS.txt"
                }
            ]
        }"#;

        match parse_release_payload_for(json, "0.1.3", "windows", "x86_64") {
            UpdateStatus::Available(info) => assert_eq!(
                info.asset_name.as_deref(),
                Some("Hyperlock-0.2.0-windows-x64-setup.exe")
            ),
            other => panic!("expected Available for windows setup, got {other:?}"),
        }

        let win_zip_only = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/lexcard91/hyperlock/releases/tag/v0.2.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "hyperlock-v0.2.0-windows-x86_64.zip",
                    "browser_download_url": "https://example.com/hyperlock-v0.2.0-windows-x86_64.zip"
                }
            ]
        }"#;
        match parse_release_payload_for(win_zip_only, "0.1.3", "windows", "x86_64") {
            UpdateStatus::Available(info) => assert_eq!(
                info.asset_name.as_deref(),
                Some("hyperlock-v0.2.0-windows-x86_64.zip")
            ),
            other => panic!("expected Available for windows zip fallback, got {other:?}"),
        }

        match parse_release_payload_for(json, "0.1.3", "linux", "x86_64") {
            UpdateStatus::Available(info) => {
                assert_eq!(
                    info.asset_name.as_deref(),
                    Some("hyperlock_0.2.0_amd64.deb")
                )
            }
            other => panic!("expected Available for linux, got {other:?}"),
        }

        match parse_release_payload_for(json, "0.1.3", "macos", "aarch64") {
            UpdateStatus::Available(info) => assert_eq!(
                info.asset_name.as_deref(),
                Some("hyperlock-v0.2.0-macos-aarch64.dmg")
            ),
            other => panic!("expected Available for macos aarch64, got {other:?}"),
        }

        match parse_release_payload_for(json, "0.1.3", "macos", "x86_64") {
            UpdateStatus::Available(info) => assert_eq!(
                info.asset_name.as_deref(),
                Some("hyperlock-v0.2.0-macos-x86_64.dmg")
            ),
            other => panic!("expected Available for macos x86_64, got {other:?}"),
        }
    }

    #[test]
    fn parses_web_expanded_assets_fallback() {
        let html = r#"
            <li><a href="/lexcard91/hyperlock/releases/download/v0.2.1/Hyperlock-0.2.1-windows-x64-setup.exe">setup</a></li>
            <li><a href="/lexcard91/hyperlock/releases/download/v0.2.1/Hyperlock-0.2.1-windows-x64-setup.exe">duplicate</a></li>
            <li><a href="/lexcard91/hyperlock/releases/download/v0.2.1/hyperlock_0.2.1_amd64.deb">deb</a></li>
            <li><a href="/lexcard91/hyperlock/releases/download/v0.2.1/hyperlock-v0.2.1-macos-aarch64.dmg">dmg</a></li>
        "#;
        let assets = parse_expanded_assets_html(html, "v0.2.1");
        assert_eq!(assets.len(), 3);
        assert_eq!(
            select_asset_for_target(&assets, "windows", "x86_64").map(|a| a.name.as_str()),
            Some("Hyperlock-0.2.1-windows-x64-setup.exe")
        );
        assert_eq!(
            select_asset_for_target(&assets, "macos", "aarch64").map(|a| a.name.as_str()),
            Some("hyperlock-v0.2.1-macos-aarch64.dmg")
        );
    }

    #[test]
    fn release_tag_url_builds_exact_version_tag_link() {
        assert_eq!(
            release_tag_url_for_version("0.5.0"),
            "https://github.com/lexcard91/hyperlock/releases/tag/v0.5.0"
        );
        assert_eq!(
            release_tag_url_for_version("v0.4.1"),
            "https://github.com/lexcard91/hyperlock/releases/tag/v0.4.1"
        );
        assert_eq!(
            current_release_tag_url(),
            format!(
                "https://github.com/lexcard91/hyperlock/releases/tag/v{}",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    #[ignore = "live network smoke test against GitHub Releases"]
    fn live_github_update_check_smoke() {
        let status = check_latest_release("0.1.3");
        match status {
            UpdateStatus::Available(info) => {
                assert!(!info.tag.is_empty());
                assert!(info.asset_download_url.is_some());
            }
            other => panic!("expected live Available status, got {other:?}"),
        }
    }
}
