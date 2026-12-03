use std::collections::HashSet;
use std::process::Command;
use std::sync::Mutex;

use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSScreen};
use objc2_foundation::MainThreadMarker;
use raw_window_handle::HasWindowHandle;

use crate::chime::{cached_chime_wav_path, ChimeKind};
use crate::{
    lookup_process_name, ActiveWindowInfo, MonitorWorkArea, OpenAppInfo, PlatformProvider,
    ServiceStatus, WorkArea,
};

pub struct MacOsPlatform {
    alert_volume_prev: Mutex<Option<u8>>,
}

impl MacOsPlatform {
    pub fn new() -> Self {
        Self {
            alert_volume_prev: Mutex::new(None),
        }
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

    fn idle_duration_ms(&self) -> Option<u64> {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGEventSourceSecondsSinceLastEventType(state_id: i32, event_type: u32) -> f64;
        }
        const K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE: i32 = 0;
        const K_CG_ANY_INPUT_EVENT_TYPE: u32 = u32::MAX;

        // SAFETY: `CGEventSourceSecondsSinceLastEventType` takes plain integer constants and returns elapsed seconds.
        let secs = unsafe {
            CGEventSourceSecondsSinceLastEventType(
                K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE,
                K_CG_ANY_INPUT_EVENT_TYPE,
            )
        };
        if secs.is_finite() && secs >= 0.0 {
            Some((secs * 1000.0).round() as u64)
        } else {
            None
        }
    }

    fn is_session_locked(&self) -> Option<bool> {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGSessionCopyCurrentDictionary() -> *const std::ffi::c_void;
        }
        #[link(name = "CoreFoundation", kind = "framework")]
        extern "C" {
            fn CFStringCreateWithCString(
                alloc: *const std::ffi::c_void,
                c_str: *const std::ffi::c_char,
                encoding: u32,
            ) -> *const std::ffi::c_void;
            fn CFDictionaryGetValueIfPresent(
                dict: *const std::ffi::c_void,
                key: *const std::ffi::c_void,
                value: *mut *const std::ffi::c_void,
            ) -> bool;
            fn CFGetTypeID(cf: *const std::ffi::c_void) -> usize;
            fn CFBooleanGetTypeID() -> usize;
            fn CFBooleanGetValue(boolean: *const std::ffi::c_void) -> bool;
            fn CFRelease(cf: *const std::ffi::c_void);
        }
        const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
        const LOCK_KEY: &[u8] = b"CGSSessionScreenIsLocked\0";

        // SAFETY: `CGSessionCopyCurrentDictionary` returns an owned CFDictionaryRef or null.
        let dict = unsafe { CGSessionCopyCurrentDictionary() };
        if dict.is_null() {
            return None;
        }
        // SAFETY: `LOCK_KEY` is NUL-terminated UTF-8.
        let key = unsafe {
            CFStringCreateWithCString(
                std::ptr::null(),
                LOCK_KEY.as_ptr().cast(),
                K_CF_STRING_ENCODING_UTF8,
            )
        };
        if key.is_null() {
            // SAFETY: `dict` is non-null owned CF object.
            unsafe { CFRelease(dict) };
            return None;
        }

        let mut val: *const std::ffi::c_void = std::ptr::null();
        // SAFETY: `dict` and `key` are valid non-null CF objects.
        let found = unsafe { CFDictionaryGetValueIfPresent(dict, key, &raw mut val) };
        let result = if found && !val.is_null() {
            // SAFETY: validate type ID before reading `CFBooleanGetValue`.
            if unsafe { CFGetTypeID(val) == CFBooleanGetTypeID() } {
                // SAFETY: verified `val` is a CFBoolean.
                Some(unsafe { CFBooleanGetValue(val) })
            } else {
                Some(false)
            }
        } else {
            Some(false)
        };

        // SAFETY: release owned CF key and dictionary references.
        unsafe {
            CFRelease(key);
            CFRelease(dict);
        }
        result
    }

    fn active_foreground_app(&self) -> Option<String> {
        let win = active_win_pos_rs::get_active_window().ok()?;
        let pid = u32::try_from(win.process_id).unwrap_or(0);
        let raw_name = if pid > 0 {
            lookup_process_name(pid).unwrap_or(win.app_name)
        } else {
            win.app_name
        };
        let base = raw_name
            .trim()
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&raw_name)
            .trim()
            .to_ascii_lowercase();
        (!base.is_empty()).then_some(base)
    }

    fn list_open_windows(&self) -> Vec<OpenAppInfo> {
        let script = r#"var se = Application("System Events"); se.processes.whose({backgroundOnly: false})().map(function(p){ var t=""; try{ if(p.windows.length>0) t=p.windows[0].name(); }catch(e){} return p.name()+"||"+t; }).join("\n")"#;
        let Ok(out) = Command::new("osascript")
            .args(["-l", "JavaScript", "-e", script])
            .output()
        else {
            return Vec::new();
        };
        if !out.status.success() {
            return Vec::new();
        }

        let mut seen = HashSet::new();
        let mut apps = Vec::new();
        let raw = String::from_utf8_lossy(&out.stdout);
        for line in raw.lines() {
            let Some((raw_app, raw_title)) = line.split_once("||") else {
                continue;
            };
            let app_name = raw_app.trim().to_string();
            let window_title = raw_title.trim().to_string();
            let app_lower = app_name.to_lowercase();
            if app_name.is_empty() || app_lower.contains("hyperlock") {
                continue;
            }
            if seen.insert(app_lower) {
                let resolved_title = if window_title.is_empty() {
                    app_name.clone()
                } else {
                    window_title
                };
                apps.push(OpenAppInfo {
                    app_name,
                    window_title: resolved_title,
                });
            }
        }
        apps.sort_by(|a, b| a.app_name.to_lowercase().cmp(&b.app_name.to_lowercase()));
        apps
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
        let mut guard = self
            .alert_volume_prev
            .lock()
            .map_err(|_| "macOS alert volume mutex poisoned".to_string())?;

        if enabled {
            if guard.is_none() {
                let output = Command::new("osascript")
                    .args(["-e", "alert volume of (get volume settings)"])
                    .output()
                    .map_err(|e| format!("failed to query macOS alert volume: {e}"))?;
                if !output.status.success() {
                    return Err(format!(
                        "osascript query alert volume exited with {}",
                        output.status
                    ));
                }
                let prev = String::from_utf8_lossy(&output.stdout)
                    .trim()
                    .parse::<u8>()
                    .unwrap_or(100)
                    .min(100);
                *guard = Some(prev);
            }

            let status = Command::new("osascript")
                .args(["-e", "set volume alert volume 0"])
                .status()
                .map_err(|e| format!("failed to mute macOS alert volume: {e}"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("osascript mute alert volume exited with {status}"))
            }
        } else {
            let target = guard.take().unwrap_or(100).min(100);
            let cmd = format!("set volume alert volume {target}");
            let status = Command::new("osascript")
                .args(["-e", &cmd])
                .status()
                .map_err(|e| format!("failed to restore macOS alert volume: {e}"))?;
            if status.success() {
                Ok(())
            } else {
                *guard = Some(target);
                Err(format!(
                    "osascript restore alert volume exited with {status}"
                ))
            }
        }
    }

    fn play_completion_chime(&self, kind: ChimeKind) -> Result<(), String> {
        let path = cached_chime_wav_path(kind)?;
        Command::new("afplay")
            .arg(&path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to launch afplay: {e}"))?;
        Ok(())
    }

    fn send_completion_notification(&self, title: &str, body: &str) -> Result<(), String> {
        let escape = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "display notification \"{}\" with title \"{}\"",
            escape(body),
            escape(title)
        );
        Command::new("osascript")
            .args(["-e", &script])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to launch osascript notification: {e}"))?;
        Ok(())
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

    fn list_monitor_work_areas(&self) -> Vec<MonitorWorkArea> {
        let Some(mtm) = MainThreadMarker::new() else {
            return Vec::new();
        };
        let screens = NSScreen::screens(mtm);
        let Some(primary_screen) = screens.firstObject() else {
            return self
                .primary_work_area()
                .map(MonitorWorkArea::from)
                .into_iter()
                .collect();
        };
        // AppKit global coordinates put (0, 0) at the bottom-left of the primary screen.
        let primary_height = primary_screen.frame().size.height;
        screens
            .iter()
            .enumerate()
            .filter_map(|(idx, screen)| {
                let visible = screen.visibleFrame();
                if visible.size.width <= 0.0 || visible.size.height <= 0.0 {
                    return None;
                }
                let y_top_left = primary_height - (visible.origin.y + visible.size.height);
                Some(MonitorWorkArea {
                    x: visible.origin.x as f32,
                    y: y_top_left as f32,
                    width: visible.size.width as f32,
                    height: visible.size.height as f32,
                    is_primary: idx == 0,
                })
            })
            .collect()
    }

    fn is_primary_mouse_button_down(&self) -> Option<bool> {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGEventSourceButtonState(state_id: i32, button: u32) -> bool;
        }
        const K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE: i32 = 0;
        const K_CG_MOUSE_BUTTON_LEFT: u32 = 0;
        // SAFETY: `CGEventSourceButtonState` takes plain integer constants and returns left button state.
        Some(unsafe {
            CGEventSourceButtonState(
                K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE,
                K_CG_MOUSE_BUTTON_LEFT,
            )
        })
    }

    fn system_accent_color(&self) -> Option<(u8, u8, u8)> {
        let output = Command::new("defaults")
            .args(["read", "-g", "AppleAccentColor"])
            .output()
            .ok();
        if let Some(out) = output {
            if out.status.success() {
                let code = String::from_utf8_lossy(&out.stdout)
                    .trim()
                    .parse::<i32>()
                    .ok();
                return match code {
                    Some(-1) => Some((142, 142, 147)), // Graphite
                    Some(0) => Some((255, 59, 48)),    // Red
                    Some(1) => Some((255, 149, 0)),    // Orange
                    Some(2) => Some((255, 204, 0)),    // Yellow
                    Some(3) => Some((52, 199, 89)),    // Green
                    Some(5) => Some((175, 82, 222)),   // Purple
                    Some(6) => Some((255, 45, 85)),    // Pink
                    _ => Some((0, 122, 255)),          // Blue
                };
            }
        }
        Some((0, 122, 255))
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
