pub mod chime;
pub mod dnd;
pub mod guard;
mod pipe_client;
pub mod presence;
pub mod snap;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use std::path::PathBuf;
use std::process::Command;

use raw_window_handle::HasWindowHandle;

pub use chime::ChimeKind;
pub use guard::{
    has_orphaned_hosts_block, read_applied_hosts_domains_in, recover_orphaned_hosts_if_present,
    ActiveLockGuard, HostsApplier,
};
pub use presence::{classify_presence, UserPresence};
pub use snap::{
    anchor_point_in_monitor, resolve_bubble_placement, resolve_startup_position,
    select_target_monitor, SnapResolution,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveWindowInfo {
    pub app_name: String,
    pub window_title: String,
    pub process_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenAppInfo {
    pub app_name: String,
    pub window_title: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkArea {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorWorkArea {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub is_primary: bool,
}

impl From<WorkArea> for MonitorWorkArea {
    fn from(w: WorkArea) -> Self {
        Self {
            x: w.x,
            y: w.y,
            width: w.width,
            height: w.height,
            is_primary: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ServiceStatus {
    Active,
    InstalledStopped,
    #[default]
    NotInstalled,
}

pub trait PlatformProvider: Send + Sync {
    fn get_active_window(&self) -> Option<ActiveWindowInfo>;
    fn idle_duration_ms(&self) -> Option<u64>;
    fn is_session_locked(&self) -> Option<bool> {
        None
    }
    fn active_foreground_app(&self) -> Option<String> {
        None
    }
    fn list_open_windows(&self) -> Vec<OpenAppInfo>;
    fn minimize_active_window(&self) -> Result<(), String>;
    fn set_do_not_disturb(&self, enabled: bool) -> Result<(), String>;
    fn recover_pending_dnd(&self) -> Result<(), String> {
        Ok(())
    }
    fn play_completion_chime(&self, kind: ChimeKind) -> Result<(), String>;
    fn send_completion_notification(&self, title: &str, body: &str) -> Result<(), String>;
    fn configure_resident_app(&self) -> Result<(), String>;
    fn apply_skip_taskbar(&self, window: &dyn HasWindowHandle) -> Result<(), String>;
    fn apply_rounded_corners(&self, window: &dyn HasWindowHandle) -> Result<(), String>;
    fn primary_work_area(&self) -> Option<WorkArea>;
    fn list_monitor_work_areas(&self) -> Vec<MonitorWorkArea> {
        self.primary_work_area()
            .map(|w| vec![MonitorWorkArea::from(w)])
            .unwrap_or_default()
    }
    fn is_primary_mouse_button_down(&self) -> Option<bool> {
        None
    }
    fn system_accent_color(&self) -> Option<(u8, u8, u8)>;
    fn supports_global_hotkeys(&self) -> bool {
        true
    }
    fn web_blocker_service_status(&self) -> ServiceStatus {
        ServiceStatus::NotInstalled
    }
    fn install_web_blocker_service(&self) -> Result<(), String> {
        Err("web blocker service is only supported on Windows".to_string())
    }
    fn uninstall_web_blocker_service(&self) -> Result<(), String> {
        Err("web blocker service is only supported on Windows".to_string())
    }
}

pub fn open_path_in_os(path: &std::path::Path) -> Result<(), String> {
    let target = path.to_string_lossy().into_owned();
    #[cfg(target_os = "windows")]
    {
        if path.is_dir() {
            Command::new("explorer.exe")
                .arg(&target)
                .spawn()
                .map_err(|e| format!("failed to launch explorer: {e}"))?;
        } else {
            Command::new("rundll32.exe")
                .args(["url.dll,FileProtocolHandler", &target])
                .spawn()
                .map_err(|e| format!("failed to open file in Windows shell: {e}"))?;
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("failed to launch open: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("failed to launch xdg-open: {e}"))?;
        Ok(())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = target;
        Err("platform not supported".to_string())
    }
}

pub fn open_url_in_os(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
            .map_err(|e| format!("failed to open URL: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("failed to open URL: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("failed to open URL: {e}"))?;
        Ok(())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = url;
        Err("platform not supported".to_string())
    }
}

pub fn default_platform_provider() -> Box<dyn PlatformProvider> {
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsPlatform::new())
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacOsPlatform::new())
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(linux::LinuxPlatform::new())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        Box::new(UnsupportedPlatform)
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
struct UnsupportedPlatform;

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
impl PlatformProvider for UnsupportedPlatform {
    fn get_active_window(&self) -> Option<ActiveWindowInfo> {
        None
    }

    fn idle_duration_ms(&self) -> Option<u64> {
        None
    }

    fn list_open_windows(&self) -> Vec<OpenAppInfo> {
        Vec::new()
    }

    fn minimize_active_window(&self) -> Result<(), String> {
        Err("platform not supported".to_string())
    }

    fn set_do_not_disturb(&self, _enabled: bool) -> Result<(), String> {
        Err("platform not supported".to_string())
    }

    fn play_completion_chime(&self, _kind: ChimeKind) -> Result<(), String> {
        Ok(())
    }

    fn send_completion_notification(&self, _title: &str, _body: &str) -> Result<(), String> {
        Ok(())
    }

    fn configure_resident_app(&self) -> Result<(), String> {
        Ok(())
    }

    fn apply_skip_taskbar(&self, _window: &dyn HasWindowHandle) -> Result<(), String> {
        Ok(())
    }

    fn apply_rounded_corners(&self, _window: &dyn HasWindowHandle) -> Result<(), String> {
        Ok(())
    }

    fn primary_work_area(&self) -> Option<WorkArea> {
        None
    }

    fn system_accent_color(&self) -> Option<(u8, u8, u8)> {
        Some((0, 120, 212))
    }
}

/// Resolves the `hyperlock-helper` binary sibling to the current executable or on `PATH`.
pub fn resolve_helper_binary() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            #[cfg(target_os = "windows")]
            let candidate = dir.join("hyperlock-helper.exe");
            #[cfg(not(target_os = "windows"))]
            let candidate = dir.join("hyperlock-helper");
            if candidate.exists() {
                return candidate;
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        PathBuf::from("hyperlock-helper.exe")
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from("hyperlock-helper")
    }
}

/// Runs `hyperlock-helper` with OS privilege elevation (`pkexec`, `osascript`, or UAC `RunAs`).
pub fn invoke_helper_elevated(args: &[&str]) -> Result<(), String> {
    let helper = resolve_helper_binary();
    let helper_str = helper.to_string_lossy();

    #[cfg(target_os = "linux")]
    {
        let status = Command::new("pkexec")
            .arg(helper.as_os_str())
            .args(args)
            .status()
            .map_err(|e| format!("failed to launch pkexec for {helper_str}: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("pkexec hyperlock-helper exited with {status}"))
        }
    }

    #[cfg(target_os = "macos")]
    {
        let escaped_args = args
            .iter()
            .map(|a| format!("'{}'", a.replace('\'', "'\\''")))
            .collect::<Vec<_>>()
            .join(" ");
        let shell_cmd = format!("'{}' {escaped_args}", helper_str.replace('\'', "'\\''"));
        let apple_script = format!(
            "do shell script \"{}\" with administrator privileges",
            shell_cmd.replace('\\', "\\\\").replace('"', "\\\"")
        );
        let status = Command::new("osascript")
            .args(["-e", &apple_script])
            .status()
            .map_err(|e| format!("failed to launch osascript: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("osascript hyperlock-helper exited with {status}"))
        }
    }

    #[cfg(target_os = "windows")]
    {
        let _ = &helper_str;
        crate::pipe_client::win_pipe::run_elevated_shell_execute(&helper, args)
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = (helper, helper_str, args);
        Err("platform not supported".to_string())
    }
}

/// Shared helper to resolve a cleaner process name via `sysinfo` when available.
pub(crate) fn lookup_process_name(pid: u32) -> Option<String> {
    use sysinfo::{Pid, ProcessesToUpdate, System};
    let mut sys = System::new();
    let target = Pid::from_u32(pid);
    sys.refresh_processes(ProcessesToUpdate::Some(&[target]), false);
    sys.process(target)
        .map(|proc_info| proc_info.name().to_string_lossy().into_owned())
}

/// Detects the user's preferred OS interface language code (`"es"` or `"en"`).
pub fn detect_system_language_code() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        // SAFETY: `GetUserDefaultUILanguage` takes no arguments and returns a Win32 LANGID.
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        let primary_lang = lang_id & 0x03FF;
        if primary_lang == 0x0A {
            "es"
        } else {
            "en"
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(var) {
                let lower = val.trim().to_ascii_lowercase();
                if lower.starts_with("es") {
                    return "es";
                }
                if !lower.is_empty() && lower != "c" && lower != "posix" {
                    return "en";
                }
            }
        }

        #[cfg(target_os = "macos")]
        if let Ok(out) = Command::new("defaults")
            .args(["read", "-g", "AppleLanguages"])
            .output()
        {
            if out.status.success() {
                let stdout = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
                if stdout.contains("\"es") || stdout.contains(" es-") {
                    return "es";
                }
            }
        }

        "en"
    }
}
