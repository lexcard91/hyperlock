use std::collections::HashSet;
use std::mem::size_of;
use std::path::Path;
use std::sync::Mutex;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::core::{Interface, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegGetValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, REG_SZ,
    RRF_RT_REG_DWORD,
};
use windows_sys::Win32::System::RemoteDesktop::{
    WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW,
    WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK, WTS_SESSIONSTATE_UNLOCK,
};
use windows_sys::Win32::System::StationsAndDesktops::{CloseDesktop, OpenInputDesktop};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_LBUTTON,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, ShowWindow, SystemParametersInfoW, GWL_EXSTYLE,
    MONITORINFOF_PRIMARY, SPI_GETWORKAREA, SW_MINIMIZE, WS_EX_TOOLWINDOW,
};

use crate::chime::{chime_wav_bytes, ChimeKind};
use crate::dnd::{
    core_audio_restore_target, default_dnd_state_path, recover_pending_with, remove_recovery_file,
    DndSnapshot,
};
use crate::{
    lookup_process_name, ActiveWindowInfo, MonitorWorkArea, OpenAppInfo, PlatformProvider, WorkArea,
};

pub struct WindowsPlatform {
    dnd_snapshot: Mutex<Option<DndSnapshot>>,
}

impl WindowsPlatform {
    pub fn new() -> Self {
        Self {
            dnd_snapshot: Mutex::new(None),
        }
    }

    fn enable_dnd(&self) -> Result<(), String> {
        let mut guard = self
            .dnd_snapshot
            .lock()
            .map_err(|_| "Windows DND mutex poisoned".to_string())?;

        let existing_disk = default_dnd_state_path()
            .as_deref()
            .and_then(|p| DndSnapshot::load_from_path(p).ok().flatten());
        let prior = guard.clone().or(existing_disk);

        let snap = with_system_sounds_volume(|vol| {
            let prev_muted = match &prior {
                Some(s) => s.prev_muted,
                None => {
                    // SAFETY: `vol` is a valid Core Audio `ISimpleAudioVolume` COM pointer.
                    unsafe { vol.GetMute() }
                        .map_err(|e| format!("ISimpleAudioVolume::GetMute failed: {e}"))?
                        .as_bool()
                }
            };

            let snap = DndSnapshot { prev_muted };
            if prior.is_none() {
                persist_snapshot(&snap)?;
            }

            // SAFETY: `vol` is a valid Core Audio `ISimpleAudioVolume` COM pointer.
            if let Err(err) = unsafe { vol.SetMute(true, std::ptr::null()) } {
                if prior.is_none() {
                    if let Some(path) = default_dnd_state_path() {
                        remove_recovery_file(&path);
                    }
                }
                return Err(format!("ISimpleAudioVolume::SetMute(true) failed: {err}"));
            }
            Ok(snap)
        })?;

        *guard = Some(snap);
        Ok(())
    }

    fn disable_dnd(&self) -> Result<(), String> {
        let mut guard = self
            .dnd_snapshot
            .lock()
            .map_err(|_| "Windows DND mutex poisoned".to_string())?;

        let disk_snap = match default_dnd_state_path() {
            Some(path) => match DndSnapshot::load_from_path(&path) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("hyperlock: unreadable dnd-state.json during restore: {err}");
                    None
                }
            },
            None => None,
        };

        let snapshot = guard.take().or(disk_snap);
        let target_muted = core_audio_restore_target(snapshot.as_ref());
        let res = restore_system_sounds_mute(target_muted);
        if let Err(ref err) = res {
            eprintln!("hyperlock: Windows Core Audio restore error: {err}");
            *guard = snapshot;
        } else if let Some(path) = default_dnd_state_path() {
            remove_recovery_file(&path);
        }
        res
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

    fn idle_duration_ms(&self) -> Option<u64> {
        let mut lii = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: `lii.cbSize` is initialized to `size_of::<LASTINPUTINFO>()` as required by Win32.
        let ok = unsafe { GetLastInputInfo(&raw mut lii) };
        if ok == 0 {
            return None;
        }
        // SAFETY: `GetTickCount` returns the 32-bit ms counter matching `LASTINPUTINFO::dwTime`.
        let now_ticks = unsafe { GetTickCount() };
        Some(u64::from(now_ticks.wrapping_sub(lii.dwTime)))
    }

    fn is_session_locked(&self) -> Option<bool> {
        let mut buffer: windows_sys::core::PWSTR = std::ptr::null_mut();
        let mut bytes_returned: u32 = 0;
        // SAFETY: `WTSQuerySessionInformationW` writes an allocated buffer pointer to `buffer` when returning non-zero.
        let ok = unsafe {
            WTSQuerySessionInformationW(
                WTS_CURRENT_SERVER_HANDLE,
                WTS_CURRENT_SESSION,
                WTSSessionInfoEx,
                &raw mut buffer,
                &raw mut bytes_returned,
            )
        };
        if ok != 0 && !buffer.is_null() {
            let mut resolved: Option<bool> = None;
            if usize::try_from(bytes_returned).unwrap_or(0) >= size_of::<WTSINFOEXW>() {
                // SAFETY: `buffer` is aligned and at least `size_of::<WTSINFOEXW>()` bytes returned by WTS.
                let info = unsafe { *(buffer as *const WTSINFOEXW) };
                if info.Level == 1 {
                    // SAFETY: `WTSInfoExLevel1` is valid when `info.Level == 1`.
                    let flags = unsafe { info.Data.WTSInfoExLevel1.SessionFlags } as u32;
                    if flags == WTS_SESSIONSTATE_LOCK {
                        resolved = Some(true);
                    } else if flags == WTS_SESSIONSTATE_UNLOCK {
                        resolved = Some(false);
                    }
                }
            }
            // SAFETY: `buffer` was allocated by `WTSQuerySessionInformationW` and is non-null.
            unsafe { WTSFreeMemory(buffer.cast()) };
            if resolved.is_some() {
                return resolved;
            }
        }

        // Safe fallback when WTS reports unknown state: check whether interactive desktop switch access succeeds.
        // SAFETY: `OpenInputDesktop` and `CloseDesktop` are standard user32 calls.
        let hdesk = unsafe { OpenInputDesktop(0, 0, 0x0100) };
        if hdesk.is_null() {
            Some(true)
        } else {
            // SAFETY: `hdesk` is a valid non-null handle returned by `OpenInputDesktop`.
            unsafe {
                let _ = CloseDesktop(hdesk);
            }
            Some(false)
        }
    }

    fn active_foreground_app(&self) -> Option<String> {
        // SAFETY: `GetForegroundWindow` returns null or the current foreground HWND.
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        // SAFETY: `hwnd` is non-null and `pid` is a valid stack local.
        unsafe {
            let _ = GetWindowThreadProcessId(hwnd, &raw mut pid);
        }
        if pid == 0 {
            return None;
        }
        // SAFETY: `OpenProcess` with limited query rights is safe for querying process image name.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if !handle.is_null() {
            let mut buf = [0u16; 1024];
            let mut len = u32::try_from(buf.len()).unwrap_or(1024);
            // SAFETY: `buf` is mutable with capacity `len` for `QueryFullProcessImageNameW`.
            let ok =
                unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &raw mut len) };
            // SAFETY: `handle` is non-null and no longer used after close.
            unsafe {
                let _ = CloseHandle(handle);
            }
            if ok != 0 && len > 0 {
                let path_str = String::from_utf16_lossy(&buf[..len as usize]);
                if let Some(base) = Path::new(&path_str).file_name() {
                    let clean = base.to_string_lossy().trim().to_ascii_lowercase();
                    if !clean.is_empty() {
                        return Some(clean);
                    }
                }
            }
        }
        lookup_process_name(pid).map(|name| name.trim().to_ascii_lowercase())
    }

    fn list_open_windows(&self) -> Vec<OpenAppInfo> {
        let mut state = EnumWindowsState {
            current_pid: std::process::id(),
            seen_apps: HashSet::new(),
            apps: Vec::new(),
        };

        // SAFETY: `enum_windows_proc` expects a valid pointer to `EnumWindowsState` as `LPARAM`.
        unsafe {
            let _ = EnumWindows(Some(enum_windows_proc), (&raw mut state) as isize);
        }

        state
            .apps
            .sort_by(|a, b| a.app_name.to_lowercase().cmp(&b.app_name.to_lowercase()));
        state.apps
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
        if enabled {
            self.enable_dnd()
        } else {
            self.disable_dnd()
        }
    }

    fn recover_pending_dnd(&self) -> Result<(), String> {
        let Some(path) = default_dnd_state_path() else {
            return Ok(());
        };
        let mut guard = self
            .dnd_snapshot
            .lock()
            .map_err(|_| "Windows DND mutex poisoned".to_string())?;
        let res = match DndSnapshot::load_from_path(&path) {
            Ok(_) => {
                recover_pending_with(&path, |snap| restore_system_sounds_mute(snap.prev_muted))
            }
            Err(err) => {
                // Clean up incompatible legacy recovery files (e.g. old WNF/Registry format) safely.
                eprintln!("hyperlock: clearing unrecognized dnd-state.json ({err})");
                remove_recovery_file(&path);
                Ok(false)
            }
        };
        match res {
            Ok(_) => {
                *guard = None;
                Ok(())
            }
            Err(err) => {
                eprintln!("hyperlock: failed to recover previous Core Audio mute state: {err}");
                Err(err)
            }
        }
    }

    fn play_completion_chime(&self, kind: ChimeKind) -> Result<(), String> {
        let wav_bytes = chime_wav_bytes(kind);
        // SAFETY: `wav_bytes` has `'static` lifetime via `OnceLock<Vec<u8>>`, so the pointer
        // remains valid for async playback; omitting `SND_SYSTEM` routes playback through
        // `hyperlock.exe`'s own Core Audio session even while System Sounds are muted.
        let ok = unsafe {
            PlaySoundW(
                wav_bytes.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            )
        };
        if ok == 0 {
            Err("PlaySoundW failed to start chime playback".to_string())
        } else {
            Ok(())
        }
    }

    fn send_completion_notification(&self, title: &str, body: &str) -> Result<(), String> {
        let _com = ComGuard::init_mta()?;
        ensure_aumid_registered();

        let title_xml = escape_xml(title);
        let body_xml = escape_xml(body);
        let xml_str = format!(
            "<toast><visual><binding template=\"ToastGeneric\"><text>{title_xml}</text><text>{body_xml}</text></binding></visual><audio silent=\"true\"/></toast>"
        );

        let doc = XmlDocument::new().map_err(|e| format!("XmlDocument::new failed: {e}"))?;
        doc.LoadXml(&HSTRING::from(xml_str))
            .map_err(|e| format!("XmlDocument::LoadXml failed: {e}"))?;
        let toast = ToastNotification::CreateToastNotification(&doc)
            .map_err(|e| format!("ToastNotification::CreateToastNotification failed: {e}"))?;
        let notifier =
            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from("Hyperlock"))
                .map_err(|e| format!("CreateToastNotifierWithId failed: {e}"))?;
        notifier
            .Show(&toast)
            .map_err(|e| format!("ToastNotifier::Show failed: {e}"))?;
        Ok(())
    }

    fn configure_resident_app(&self) -> Result<(), String> {
        Ok(())
    }

    fn apply_skip_taskbar(&self, _window: &dyn HasWindowHandle) -> Result<(), String> {
        // Handled natively at window creation via `PlatformSpecific::skip_taskbar = true`.
        Ok(())
    }

    fn apply_rounded_corners(&self, window: &dyn HasWindowHandle) -> Result<(), String> {
        let Ok(handle) = window.window_handle() else {
            return Ok(());
        };
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = win32.hwnd.get() as HWND;
            let preference = DWMWCP_ROUND;
            // SAFETY: `hwnd` is a valid Win32 window handle from `RawWindowHandle::Win32`
            // and `preference` is a stack-allocated 4-byte `DWM_WINDOW_CORNER_PREFERENCE` (`2`).
            let hr = unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    (&raw const preference).cast(),
                    size_of::<i32>() as u32,
                )
            };
            if hr != 0 {
                return Err(format!(
                    "DwmSetWindowAttribute corner round returned {hr:#x}"
                ));
            }
        }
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

    fn list_monitor_work_areas(&self) -> Vec<MonitorWorkArea> {
        unsafe extern "system" fn enum_monitors_proc(
            hmonitor: HMONITOR,
            _hdc: HDC,
            _lprect: *mut RECT,
            lparam: LPARAM,
        ) -> BOOL {
            if lparam == 0 {
                return 0;
            }
            // SAFETY: `MONITORINFO` is POD and `cbSize` is initialized before `GetMonitorInfoW`.
            let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            // SAFETY: `hmonitor` is provided by `EnumDisplayMonitors` and `info` points to initialized memory.
            if unsafe { GetMonitorInfoW(hmonitor, &raw mut info) } != 0 {
                let rc = info.rcWork;
                if rc.right > rc.left && rc.bottom > rc.top {
                    let mut dpi_x: u32 = 96;
                    let mut dpi_y: u32 = 96;
                    // SAFETY: `dpi_x` and `dpi_y` are valid stack locals for `GetDpiForMonitor`.
                    let hr = unsafe {
                        GetDpiForMonitor(
                            hmonitor,
                            MDT_EFFECTIVE_DPI,
                            &raw mut dpi_x,
                            &raw mut dpi_y,
                        )
                    };
                    let scale = if hr == 0 && dpi_x > 0 {
                        (dpi_x as f32) / 96.0
                    } else {
                        1.0
                    };
                    let safe_scale = if scale.is_finite() && scale > 0.0 {
                        scale
                    } else {
                        1.0
                    };
                    // SAFETY: `lparam` is a non-null pointer to `Vec<MonitorWorkArea>` valid for the duration of `EnumDisplayMonitors`.
                    let areas = unsafe { &mut *(lparam as *mut Vec<MonitorWorkArea>) };
                    areas.push(MonitorWorkArea {
                        x: (rc.left as f32) / safe_scale,
                        y: (rc.top as f32) / safe_scale,
                        width: ((rc.right - rc.left) as f32) / safe_scale,
                        height: ((rc.bottom - rc.top) as f32) / safe_scale,
                        is_primary: (info.dwFlags & MONITORINFOF_PRIMARY) != 0,
                    });
                }
            }
            1
        }

        let mut areas: Vec<MonitorWorkArea> = Vec::new();
        let lparam = (&raw mut areas) as LPARAM;
        // SAFETY: `enum_monitors_proc` matches `MONITORENUMPROC` and `areas` lives until `EnumDisplayMonitors` returns.
        unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                Some(enum_monitors_proc),
                lparam,
            );
        }
        if areas.is_empty() {
            if let Some(primary) = self.primary_work_area() {
                areas.push(MonitorWorkArea::from(primary));
            }
        }
        areas
    }

    fn is_primary_mouse_button_down(&self) -> Option<bool> {
        // SAFETY: `GetAsyncKeyState` accepts a virtual key code (`VK_LBUTTON`).
        let state = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON)) } as u16;
        Some((state & 0x8000) != 0)
    }

    fn system_accent_color(&self) -> Option<(u8, u8, u8)> {
        let subkey = to_utf16_nul(r"Software\Microsoft\Windows\DWM");
        let value_name = to_utf16_nul("AccentColor");

        let mut dword: u32 = 0;
        let mut data_size: u32 = size_of::<u32>() as u32;
        // SAFETY: `subkey` and `value_name` are NUL-terminated UTF-16 slices and
        // `dword` has `data_size = 4` bytes matching `RRF_RT_REG_DWORD`.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                value_name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&raw mut dword).cast(),
                &raw mut data_size,
            )
        };

        if status == 0 && data_size == size_of::<u32>() as u32 {
            // Windows DWM AccentColor is stored as 0xAABBGGRR.
            let r = (dword & 0xFF) as u8;
            let g = ((dword >> 8) & 0xFF) as u8;
            let b = ((dword >> 16) & 0xFF) as u8;
            Some((r, g, b))
        } else {
            Some((0, 120, 212))
        }
    }

    fn web_blocker_service_status(&self) -> crate::ServiceStatus {
        crate::pipe_client::win_pipe::query_web_blocker_service_status()
    }

    fn install_web_blocker_service(&self) -> Result<(), String> {
        let helper_exe = crate::pipe_client::win_pipe::locate_sibling_helper_exe()?;
        crate::pipe_client::win_pipe::run_elevated_shell_execute(
            &helper_exe,
            &["--install-service"],
        )
    }

    fn uninstall_web_blocker_service(&self) -> Result<(), String> {
        let helper_exe = crate::pipe_client::win_pipe::locate_sibling_helper_exe()?;
        crate::pipe_client::win_pipe::run_elevated_shell_execute(
            &helper_exe,
            &["--uninstall-service"],
        )
    }
}

struct EnumWindowsState {
    current_pid: u32,
    seen_apps: HashSet<String>,
    apps: Vec<OpenAppInfo>,
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if lparam == 0 || unsafe { IsWindowVisible(hwnd) } == 0 {
        return 1;
    }

    let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    if (ex_style & WS_EX_TOOLWINDOW) != 0 {
        return 1;
    }

    let title_len = unsafe { GetWindowTextLengthW(hwnd) };
    if title_len <= 0 {
        return 1;
    }
    let cap = usize::try_from(title_len).unwrap_or(0).saturating_add(1);
    let mut title_buf = vec![0u16; cap];
    let copied = unsafe { GetWindowTextW(hwnd, title_buf.as_mut_ptr(), cap as i32) };
    if copied <= 0 {
        return 1;
    }
    let window_title = String::from_utf16_lossy(&title_buf[..copied as usize])
        .trim()
        .to_string();
    if window_title.is_empty() {
        return 1;
    }

    let mut pid: u32 = 0;
    unsafe {
        let _ = GetWindowThreadProcessId(hwnd, &raw mut pid);
    }
    // SAFETY: `lparam` was passed from `&raw mut EnumWindowsState` inside `list_open_windows`.
    let state = unsafe { &mut *(lparam as *mut EnumWindowsState) };
    if pid == 0 || pid == state.current_pid {
        return 1;
    }

    let Some(app_name) = resolve_process_stem(pid) else {
        return 1;
    };
    let app_lower = app_name.to_lowercase();
    if app_lower.contains("hyperlock")
        || app_lower == "textinputhost"
        || app_lower == "applicationframehost"
    {
        return 1;
    }

    if state.seen_apps.insert(app_lower) {
        state.apps.push(OpenAppInfo {
            app_name,
            window_title,
        });
    }
    1
}

fn resolve_process_stem(pid: u32) -> Option<String> {
    // SAFETY: `OpenProcess` with `PROCESS_QUERY_LIMITED_INFORMATION` only reads image path and handle is closed cleanly.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if !handle.is_null() {
        let mut buf = vec![0u16; 512];
        let mut len = u32::try_from(buf.len()).unwrap_or(512);
        let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &raw mut len) };
        unsafe {
            let _ = CloseHandle(handle);
        }
        if ok != 0 && len > 0 {
            let path_str = String::from_utf16_lossy(&buf[..len as usize]);
            if let Some(stem) = Path::new(&path_str).file_stem().and_then(|s| s.to_str()) {
                let clean = stem.trim();
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }

    lookup_process_name(pid).map(|raw| {
        Path::new(&raw)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&raw)
            .to_string()
    })
}

struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn init_mta() -> Result<Self, String> {
        // SAFETY: `CoInitializeEx` initializes COM for this thread cleanly.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr == S_OK || hr == S_FALSE {
            Ok(Self {
                should_uninit: true,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self {
                should_uninit: false,
            })
        } else {
            Err(format!(
                "CoInitializeEx(COINIT_MULTITHREADED) failed with HRESULT {:#010x}",
                hr.0 as u32
            ))
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: Paired with `CoInitializeEx` returning `S_OK` or `S_FALSE` on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

fn with_system_sounds_volume<T, F>(op: F) -> Result<T, String>
where
    F: FnOnce(&ISimpleAudioVolume) -> Result<T, String>,
{
    let _com = ComGuard::init_mta()?;

    // SAFETY: Standard Windows Core Audio COM activation on the default multimedia render endpoint.
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(|e| format!("CoCreateInstance(MMDeviceEnumerator) failed: {e}"))?;

    let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) }
        .map_err(|e| format!("GetDefaultAudioEndpoint(eRender, eMultimedia) failed: {e}"))?;

    let manager: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_ALL, None) }
        .map_err(|e| format!("IMMDevice::Activate(IAudioSessionManager2) failed: {e}"))?;

    let session_enum = unsafe { manager.GetSessionEnumerator() }
        .map_err(|e| format!("IAudioSessionManager2::GetSessionEnumerator failed: {e}"))?;

    let count = unsafe { session_enum.GetCount() }
        .map_err(|e| format!("IAudioSessionEnumerator::GetCount failed: {e}"))?;

    for idx in 0..count {
        let ctrl = match unsafe { session_enum.GetSession(idx) } {
            Ok(c) => c,
            Err(_) => continue,
        };
        let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
            continue;
        };
        if unsafe { ctrl2.IsSystemSoundsSession() } == S_OK {
            let vol: ISimpleAudioVolume = ctrl.cast().map_err(|e| {
                format!("cast SystemSoundsSession to ISimpleAudioVolume failed: {e}")
            })?;
            return op(&vol);
        }
    }

    Err("Core Audio SystemSoundsSession not found on default render endpoint".to_string())
}

fn restore_system_sounds_mute(muted: bool) -> Result<(), String> {
    with_system_sounds_volume(|vol| {
        // SAFETY: `vol` is a valid Core Audio `ISimpleAudioVolume` COM pointer.
        unsafe { vol.SetMute(muted, std::ptr::null()) }
            .map_err(|e| format!("ISimpleAudioVolume::SetMute({muted}) failed: {e}"))
    })
}

fn to_utf16_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn persist_snapshot(snap: &DndSnapshot) -> Result<(), String> {
    if let Some(path) = default_dnd_state_path() {
        snap.save_to_path(&path)?;
    }
    Ok(())
}

fn ensure_aumid_registered() {
    let subkey = to_utf16_nul(r"Software\Classes\AppUserModelId\Hyperlock");
    let value_name = to_utf16_nul("DisplayName");
    let display_name = to_utf16_nul("Hyperlock");
    let mut hkey: HKEY = std::ptr::null_mut();
    // SAFETY: NUL-terminated UTF-16 buffers and valid stack out-handle `hkey` closed immediately.
    unsafe {
        if RegCreateKeyW(HKEY_CURRENT_USER, subkey.as_ptr(), &raw mut hkey) == 0 && !hkey.is_null()
        {
            let byte_len = (display_name.len() * size_of::<u16>()) as u32;
            let _ = RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                display_name.as_ptr().cast(),
                byte_len,
            );
            let _ = RegCloseKey(hkey);
        }
    }
}

fn escape_xml(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}
