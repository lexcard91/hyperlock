use std::ffi::c_void;
use std::mem::{size_of, transmute};
use std::sync::Mutex;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, RRF_RT_REG_DWORD,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, SendMessageTimeoutW, ShowWindow, SystemParametersInfoW, HWND_BROADCAST,
    SMTO_ABORTIFHUNG, SPI_GETWORKAREA, SW_MINIMIZE, WM_SETTINGCHANGE,
};

use crate::dnd::{
    default_dnd_state_path, recover_pending_with, remove_recovery_file, toast_fallback_default,
    toast_restore_action, wnf_restore_target, DndLayer, DndSnapshot, ToastRestoreAction,
};
use crate::{lookup_process_name, ActiveWindowInfo, PlatformProvider, WorkArea};

const PUSH_NOTIFICATIONS_SUBKEY: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\PushNotifications";
const TOAST_ENABLED_VALUE: &str = "ToastEnabled";

/// `WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED` state name (`0 = Off`, `1 = Priority`, `2 = Alarms`).
#[repr(C)]
#[derive(Clone, Copy)]
struct WnfStateName {
    data: [u32; 2],
}

const WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED: WnfStateName = WnfStateName {
    data: [0xA3BF_1C75, 0x0D83_063E],
};

type NtQueryWnfStateDataFn = unsafe extern "system" fn(
    state_name: *const WnfStateName,
    type_id: *const c_void,
    explicit_scope: *const c_void,
    change_stamp: *mut u32,
    buffer: *mut c_void,
    buffer_size: *mut u32,
) -> i32;

type NtUpdateWnfStateDataFn = unsafe extern "system" fn(
    state_name: *const WnfStateName,
    buffer: *const c_void,
    length: u32,
    type_id: *const c_void,
    explicit_scope: *const c_void,
    matching_change_stamp: u32,
    check_stamp: u32,
) -> i32;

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

        // Capa 1: Toggle nativo Windows 10/11 vía WNF (`ntdll.dll`).
        let wnf_err = match try_enable_wnf(prior.as_ref()) {
            Ok(snap) => {
                *guard = Some(snap);
                return Ok(());
            }
            Err(err) => {
                eprintln!("hyperlock: Windows DND WNF layer unavailable ({err}), trying ToastEnabled fallback");
                err
            }
        };

        // Capa 2: Respaldo determinista vía PushNotifications\ToastEnabled + WM_SETTINGCHANGE.
        match try_enable_toast_fallback(prior.as_ref()) {
            Ok(snap) => {
                *guard = Some(snap);
                Ok(())
            }
            Err(reg_err) => {
                if prior.is_none() {
                    if let Some(path) = default_dnd_state_path() {
                        remove_recovery_file(&path);
                    }
                }
                let combined = format!(
                    "Windows DND activation failed: WNF=[{wnf_err}]; PushNotifications\\ToastEnabled=[{reg_err}]"
                );
                eprintln!("hyperlock: {combined}");
                Err(combined)
            }
        }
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
        let res = restore_from_snapshot_opt(snapshot.as_ref());
        if let Err(ref err) = res {
            eprintln!("hyperlock: Windows DND restore error: {err}");
            // Keep snapshot in memory if restore failed so a retry still knows the prior value.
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
        let res = recover_pending_with(&path, |snap| restore_from_snapshot_opt(Some(snap)));
        match res {
            Ok(_) => {
                *guard = None;
                Ok(())
            }
            Err(err) => {
                eprintln!("hyperlock: failed to recover previous DND state: {err}");
                Err(err)
            }
        }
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

fn load_wnf_apis() -> Result<(NtQueryWnfStateDataFn, NtUpdateWnfStateDataFn), String> {
    let ntdll_w = to_utf16_nul("ntdll.dll");
    // SAFETY: `ntdll_w` is NUL-terminated UTF-16; `ntdll.dll` is loaded in all user processes.
    let module = unsafe { GetModuleHandleW(ntdll_w.as_ptr()) };
    if module.is_null() {
        return Err("GetModuleHandleW(ntdll.dll) returned null".to_string());
    }

    // SAFETY: `module` is valid and symbol names are ASCII NUL-terminated strings.
    let query_proc = unsafe { GetProcAddress(module, b"NtQueryWnfStateData\0".as_ptr()) };
    let update_proc = unsafe { GetProcAddress(module, b"NtUpdateWnfStateData\0".as_ptr()) };

    let (Some(q_raw), Some(u_raw)) = (query_proc, update_proc) else {
        return Err(
            "NtQueryWnfStateData / NtUpdateWnfStateData not exported by ntdll.dll".to_string(),
        );
    };

    // SAFETY: Both pointers were resolved directly from `ntdll.dll` and match the Windows NT ABI.
    let query_fn: NtQueryWnfStateDataFn = unsafe { transmute(q_raw) };
    let update_fn: NtUpdateWnfStateDataFn = unsafe { transmute(u_raw) };
    Ok((query_fn, update_fn))
}

fn query_wnf_profile(query_fn: NtQueryWnfStateDataFn) -> Result<u32, String> {
    let mut change_stamp: u32 = 0;
    let mut profile: u32 = 0;
    let mut buffer_size: u32 = size_of::<u32>() as u32;

    // SAFETY: `StateName`, `change_stamp`, `profile`, and `buffer_size` point to stack locals of valid size.
    let status = unsafe {
        query_fn(
            &raw const WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED,
            std::ptr::null(),
            std::ptr::null(),
            &raw mut change_stamp,
            (&raw mut profile).cast(),
            &raw mut buffer_size,
        )
    };

    if status < 0 {
        return Err(format!(
            "NtQueryWnfStateData failed with NTSTATUS {:#010x}",
            status as u32
        ));
    }
    if buffer_size >= size_of::<u32>() as u32 {
        Ok(profile)
    } else {
        Ok(0)
    }
}

fn set_wnf_profile_verified(
    query_fn: NtQueryWnfStateDataFn,
    update_fn: NtUpdateWnfStateDataFn,
    target_profile: u32,
) -> Result<(), String> {
    // SAFETY: `StateName` and `target_profile` point to valid initialized stack data of length 4.
    let status = unsafe {
        update_fn(
            &raw const WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED,
            (&raw const target_profile).cast(),
            size_of::<u32>() as u32,
            std::ptr::null(),
            std::ptr::null(),
            0,
            0,
        )
    };

    if status < 0 {
        return Err(format!(
            "NtUpdateWnfStateData({target_profile}) failed with NTSTATUS {:#010x}",
            status as u32
        ));
    }

    let observed = query_wnf_profile(query_fn)?;
    if observed != target_profile {
        return Err(format!(
            "WNF profile verification failed: requested {target_profile}, observed {observed}"
        ));
    }
    Ok(())
}

fn try_enable_wnf(prior: Option<&DndSnapshot>) -> Result<DndSnapshot, String> {
    let (query_fn, update_fn) = load_wnf_apis()?;
    let prev_profile = match prior.and_then(|s| s.wnf_prev_profile) {
        Some(p) => p,
        None => query_wnf_profile(query_fn)?,
    };

    let snap = DndSnapshot {
        layer: DndLayer::Wnf,
        wnf_prev_profile: Some(prev_profile),
        toast_prev_value: None,
    };
    persist_snapshot(&snap)?;

    // Try 2 (Alarms Only), then fallback to 1 (Priority Only / DND).
    match set_wnf_profile_verified(query_fn, update_fn, 2) {
        Ok(()) => Ok(snap),
        Err(err_alarms) => match set_wnf_profile_verified(query_fn, update_fn, 1) {
            Ok(()) => Ok(snap),
            Err(err_priority) => {
                if prior.is_none() {
                    if let Some(path) = default_dnd_state_path() {
                        remove_recovery_file(&path);
                    }
                }
                Err(format!(
                    "alarms(2): {err_alarms}; priority(1): {err_priority}"
                ))
            }
        },
    }
}

fn read_toast_enabled_reg() -> Result<Option<u32>, String> {
    let subkey = to_utf16_nul(PUSH_NOTIFICATIONS_SUBKEY);
    let value_name = to_utf16_nul(TOAST_ENABLED_VALUE);
    let mut dword: u32 = 0;
    let mut data_size: u32 = size_of::<u32>() as u32;

    // SAFETY: `subkey` and `value_name` are NUL-terminated UTF-16 slices.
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
        Ok(Some(dword))
    } else if status == 2 {
        // ERROR_FILE_NOT_FOUND: key or value did not exist prior to Hyperlock (default = 1).
        Ok(None)
    } else {
        Err(format!(
            "RegGetValueW(ToastEnabled) returned Win32 error {status}"
        ))
    }
}

fn write_toast_enabled_reg(value: u32) -> Result<(), String> {
    let subkey = to_utf16_nul(PUSH_NOTIFICATIONS_SUBKEY);
    let value_name = to_utf16_nul(TOAST_ENABLED_VALUE);
    let mut hkey: HKEY = std::ptr::null_mut();

    // SAFETY: `subkey` and `hkey` are valid stack pointers for registry key creation/open.
    let open_rc = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            std::ptr::null(),
            &raw mut hkey,
            std::ptr::null_mut(),
        )
    };
    if open_rc != 0 {
        return Err(format!(
            "RegCreateKeyExW(PushNotifications) failed with Win32 error {open_rc}"
        ));
    }

    // SAFETY: `hkey` was just opened successfully; `value` is a 4-byte initialized `u32`.
    let set_rc = unsafe {
        RegSetValueExW(
            hkey,
            value_name.as_ptr(),
            0,
            REG_DWORD,
            (&raw const value).cast(),
            size_of::<u32>() as u32,
        )
    };
    // SAFETY: `hkey` is non-null and owned locally.
    unsafe {
        let _ = RegCloseKey(hkey);
    }

    if set_rc != 0 {
        return Err(format!(
            "RegSetValueExW(ToastEnabled={value}) failed with Win32 error {set_rc}"
        ));
    }

    broadcast_push_notifications_change(&subkey);
    Ok(())
}

fn delete_toast_enabled_reg() -> Result<(), String> {
    let subkey = to_utf16_nul(PUSH_NOTIFICATIONS_SUBKEY);
    let value_name = to_utf16_nul(TOAST_ENABLED_VALUE);
    let mut hkey: HKEY = std::ptr::null_mut();

    // SAFETY: `subkey` and `hkey` are valid stack pointers for opening HKCU subkey.
    let open_rc = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &raw mut hkey,
        )
    };
    if open_rc == 2 {
        broadcast_push_notifications_change(&subkey);
        return Ok(());
    }
    if open_rc != 0 {
        return Err(format!(
            "RegOpenKeyExW(PushNotifications) failed with Win32 error {open_rc}"
        ));
    }

    // SAFETY: `hkey` is open with `KEY_SET_VALUE` and `value_name` is NUL-terminated UTF-16.
    let del_rc = unsafe { RegDeleteValueW(hkey, value_name.as_ptr()) };
    unsafe {
        let _ = RegCloseKey(hkey);
    }

    if del_rc != 0 && del_rc != 2 {
        // Fallback to writing default enabled (`1`) if deleting returned an unexpected Win32 error.
        write_toast_enabled_reg(toast_fallback_default()).map_err(|write_err| {
            format!("RegDeleteValueW failed ({del_rc}) and fallback write failed ({write_err})")
        })?;
        return Ok(());
    }

    broadcast_push_notifications_change(&subkey);
    Ok(())
}

fn broadcast_push_notifications_change(subkey_utf16: &[u16]) {
    let mut result: usize = 0;
    // SAFETY: `subkey_utf16` is NUL-terminated UTF-16 valid for the duration of `SendMessageTimeoutW`.
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            subkey_utf16.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            500,
            &raw mut result,
        );
    }
}

fn try_enable_toast_fallback(prior: Option<&DndSnapshot>) -> Result<DndSnapshot, String> {
    let prev_toast = match prior.and_then(|s| s.toast_prev_value) {
        Some(prev) => prev,
        None => read_toast_enabled_reg()?,
    };

    let snap = DndSnapshot {
        layer: DndLayer::ToastEnabled,
        wnf_prev_profile: None,
        toast_prev_value: Some(prev_toast),
    };
    persist_snapshot(&snap)?;

    write_toast_enabled_reg(0)?;
    Ok(snap)
}

fn restore_from_snapshot_opt(snapshot: Option<&DndSnapshot>) -> Result<(), String> {
    match snapshot {
        Some(s) if s.layer == DndLayer::ToastEnabled => {
            let prev = s.toast_prev_value.flatten();
            match toast_restore_action(prev) {
                ToastRestoreAction::Write(v) => write_toast_enabled_reg(v),
                ToastRestoreAction::Delete => delete_toast_enabled_reg(),
            }
        }
        Some(s) => {
            let target = wnf_restore_target(Some(s));
            let (query_fn, update_fn) = load_wnf_apis()?;
            set_wnf_profile_verified(query_fn, update_fn, target)
        }
        None => {
            let target = wnf_restore_target(None);
            let (query_fn, update_fn) = load_wnf_apis()?;
            set_wnf_profile_verified(query_fn, update_fn, target)
        }
    }
}
