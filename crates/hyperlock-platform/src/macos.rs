use std::process::Command;

use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSScreen};
use objc2_foundation::MainThreadMarker;
use raw_window_handle::HasWindowHandle;

use crate::{lookup_process_name, ActiveWindowInfo, PlatformProvider, WorkArea};

pub struct MacOsPlatform;

impl MacOsPlatform {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MacOsPlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformProvider for MacOsPlatform {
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
        let status = Command::new("osascript")
            .args([
                "-e",
                "tell application \"System Events\" to set visible of first application process whose frontmost is true to false",
            ])
            .status()
            .map_err(|e| format!("failed to run osascript: {e}"))?;

        if status.success() {
            Ok(())
        } else {
            Err(format!("osascript hide frontmost app exited with {status}"))
        }
    }

    fn set_do_not_disturb(&self, enabled: bool) -> Result<(), String> {
        let shortcut_name = if enabled {
            "Turn On Focus"
        } else {
            "Turn Off Focus"
        };
        if let Ok(status) = Command::new("shortcuts")
            .args(["run", shortcut_name])
            .status()
        {
            if status.success() {
                return Ok(());
            }
        }

        let val = if enabled { "true" } else { "false" };
        let status = Command::new("defaults")
            .args([
                "-currentHost",
                "write",
                "com.apple.notificationcenterui",
                "doNotDisturb",
                "-boolean",
                val,
            ])
            .status()
            .map_err(|e| format!("failed to toggle macOS Focus Mode: {e}"))?;

        if status.success() {
            let _ = Command::new("killall").arg("NotificationCenter").status();
            Ok(())
        } else {
            Err(format!("defaults write doNotDisturb exited with {status}"))
        }
    }

    fn configure_resident_app(&self) -> Result<(), String> {
        let Some(mtm) = MainThreadMarker::new() else {
            return Err("configure_resident_app must run on the main thread".to_string());
        };
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        Ok(())
    }

    fn apply_skip_taskbar(&self, _window: &dyn HasWindowHandle) -> Result<(), String> {
        self.configure_resident_app()
    }

    fn apply_rounded_corners(&self, _window: &dyn HasWindowHandle) -> Result<(), String> {
        Ok(())
    }

    fn primary_work_area(&self) -> Option<WorkArea> {
        let mtm = MainThreadMarker::new()?;
        let screen = NSScreen::mainScreen(mtm)?;
        let full = screen.frame();
        let visible = screen.visibleFrame();
        let y_top_left = full.size.height - (visible.origin.y + visible.size.height);
        Some(WorkArea {
            x: visible.origin.x as f32,
            y: y_top_left as f32,
            width: visible.size.width as f32,
            height: visible.size.height as f32,
        })
    }
}
