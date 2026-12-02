use std::process::Command;

use raw_window_handle::HasWindowHandle;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, ShowWindow, SystemParametersInfoW, SPI_GETWORKAREA, SW_MINIMIZE,
};

use crate::{lookup_process_name, ActiveWindowInfo, PlatformProvider, WorkArea};

pub struct WindowsPlatform;

impl WindowsPlatform {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WindowsPlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformProvider for WindowsPlatform {
    fn get_active_window(&self) -> Option<ActiveWindowInfo> {
        let win = active_win_pos_rs::get_active_window().ok()?;
        let pid = u32::try_from(win.process_id).unwrap_or(0);
        let app_name = if win.app_name.trim().is_empty() && pid > 0 {
            lookup_process_name(pid).unwrap_or_default()
        } else {
            win.app_name
        };
        Some(ActiveWindowInfo {
            app_name,
            window_title: win.title,
            process_id: pid,
        })
    }

    fn minimize_active_window(&self) -> Result<(), String> {
        // SAFETY: `GetForegroundWindow` and `ShowWindow` are standard Win32 calls;
        // `hwnd.is_null()` is checked before invoking `ShowWindow`.
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return Err("no active foreground window".to_string());
            }
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        }
        Ok(())
    }

    fn set_do_not_disturb(&self, enabled: bool) -> Result<(), String> {
        let toast_value = if enabled { "0" } else { "1" };
        let status = Command::new("reg")
            .args([
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings",
                "/v",
                "NOC_GLOBAL_SETTING_TOASTS_ENABLED",
                "/t",
                "REG_DWORD",
                "/d",
                toast_value,
                "/f",
            ])
            .status()
            .map_err(|e| format!("failed to update Windows toast setting: {e}"))?;

        if status.success() {
            Ok(())
        } else {
            Err(format!("reg add exited with {status}"))
        }
    }

    fn configure_resident_app(&self) -> Result<(), String> {
        Ok(())
    }

    fn apply_skip_taskbar(&self, _window: &dyn HasWindowHandle) -> Result<(), String> {
        // Handled natively at window creation via `PlatformSpecific::skip_taskbar = true`.
        Ok(())
    }

    fn primary_work_area(&self) -> Option<WorkArea> {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: `rect` is a valid stack-allocated `RECT` passed to `SystemParametersInfoW`.
        let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut rect).cast(), 0) };
        if ok != 0 && rect.right > rect.left && rect.bottom > rect.top {
            Some(WorkArea {
                x: rect.left as f32,
                y: rect.top as f32,
                width: (rect.right - rect.left) as f32,
                height: (rect.bottom - rect.top) as f32,
            })
        } else {
            None
        }
    }
}
