use std::collections::{HashMap, HashSet};
use std::process::{Command, Stdio};
use std::sync::Mutex;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageData, ClientMessageEvent, ConnectionExt, EventMask, CLIENT_MESSAGE_EVENT,
};
use zbus::zvariant::Value;

use crate::chime::{cached_chime_wav_path, ChimeKind};
use crate::{
    lookup_process_name, ActiveWindowInfo, MonitorWorkArea, OpenAppInfo, PlatformProvider,
    ServiceStatus, WorkArea,
};

pub struct LinuxPlatform {
    dnd_cookie: Mutex<Option<u32>>,
}

impl LinuxPlatform {
    pub fn new() -> Self {
        Self {
            dnd_cookie: Mutex::new(None),
        }
    }

    fn get_active_window_wayland_dbus() -> Option<ActiveWindowInfo> {
        let output = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.gnome.Shell",
                "--object-path",
                "/org/gnome/Shell",
                "--method",
                "org.gnome.Shell.Eval",
                "global.display.focus_window ? (global.display.focus_window.get_wm_class() + '||' + global.display.focus_window.get_title() + '||' + global.display.focus_window.get_pid()) : ''",
            ])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let _marker = stdout.find("||")?;
        let trimmed = stdout
            .trim()
            .trim_start_matches("(true, '")
            .trim_end_matches("')")
            .trim_matches('"');
        let parts: Vec<&str> = trimmed.split("||").collect();
        if parts.len() < 2 {
            return None;
        }
        let pid = parts
            .get(2)
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        Some(ActiveWindowInfo {
            app_name: parts[0].trim().to_string(),
            window_title: parts[1].trim().to_string(),
            process_id: pid,
        })
    }

    fn list_open_windows_x11() -> Option<Vec<OpenAppInfo>> {
        let (conn, screen_num) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen_num)?.root;
        let client_list_atom = conn
            .intern_atom(false, b"_NET_CLIENT_LIST")
            .ok()?
            .reply()
            .ok()?
            .atom;
        let wm_name_atom = conn
            .intern_atom(false, b"_NET_WM_NAME")
            .ok()?
            .reply()
            .ok()?
            .atom;
        let utf8_atom = conn
            .intern_atom(false, b"UTF8_STRING")
            .ok()?
            .reply()
            .ok()?
            .atom;
        let wm_pid_atom = conn
            .intern_atom(false, b"_NET_WM_PID")
            .ok()?
            .reply()
            .ok()?
            .atom;

        let list_reply = conn
            .get_property(false, root, client_list_atom, AtomEnum::WINDOW, 0, 1024)
            .ok()?
            .reply()
            .ok()?;
        let win_ids = list_reply.value32()?;

        let current_pid = std::process::id();
        let mut seen = HashSet::new();
        let mut apps = Vec::new();

        for xwin in win_ids {
            let title = read_x11_string(&conn, xwin, wm_name_atom, utf8_atom)
                .or_else(|| {
                    read_x11_string(
                        &conn,
                        xwin,
                        u32::from(AtomEnum::WM_NAME),
                        u32::from(AtomEnum::STRING),
                    )
                })
                .unwrap_or_default();
            if title.trim().is_empty() {
                continue;
            }

            let pid = conn
                .get_property(false, xwin, wm_pid_atom, AtomEnum::CARDINAL, 0, 1)
                .ok()
                .and_then(|c| c.reply().ok())
                .and_then(|r| r.value32().and_then(|mut v| v.next()))
                .unwrap_or(0);
            if pid == current_pid {
                continue;
            }

            let wm_class = read_x11_string(
                &conn,
                xwin,
                u32::from(AtomEnum::WM_CLASS),
                u32::from(AtomEnum::STRING),
            )
            .and_then(|raw| {
                raw.split('\0')
                    .filter(|s| !s.trim().is_empty())
                    .next_back()
                    .map(|s| s.trim().to_string())
            });

            let proc_name = if pid > 0 {
                lookup_process_name(pid)
            } else {
                None
            };
            let app_name = proc_name.or(wm_class).unwrap_or_default();
            let app_lower = app_name.to_lowercase();
            if app_name.is_empty() || app_lower.contains("hyperlock") {
                continue;
            }
            if seen.insert(app_lower) {
                apps.push(OpenAppInfo {
                    app_name,
                    window_title: title.trim().to_string(),
                });
            }
        }
        Some(apps)
    }
}

fn read_x11_string<C: Connection>(conn: &C, win: u32, prop: u32, prop_type: u32) -> Option<String> {
    let reply = conn
        .get_property(false, win, prop, prop_type, 0, 1024)
        .ok()?
        .reply()
        .ok()?;
    if reply.value.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(&reply.value).into_owned())
}

impl Default for LinuxPlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformProvider for LinuxPlatform {
    fn get_active_window(&self) -> Option<ActiveWindowInfo> {
        if let Ok(win) = active_win_pos_rs::get_active_window() {
            let pid = u32::try_from(win.process_id).unwrap_or(0);
            let app_name = if win.app_name.trim().is_empty() && pid > 0 {
                lookup_process_name(pid).unwrap_or_default()
            } else {
                win.app_name
            };
            return Some(ActiveWindowInfo {
                app_name,
                window_title: win.title,
                process_id: pid,
            });
        }

        Self::get_active_window_wayland_dbus()
    }

    fn idle_duration_ms(&self) -> Option<u64> {
        let (conn, screen_num) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen_num)?.root;
        let reply = x11rb::protocol::screensaver::query_info(&conn, root)
            .ok()?
            .reply()
            .ok()?;
        Some(u64::from(reply.ms_since_user_input))
    }

    fn is_session_locked(&self) -> Option<bool> {
        let conn = zbus::blocking::Connection::session().ok()?;
        for (dest, path, iface) in [
            (
                "org.freedesktop.ScreenSaver",
                "/org/freedesktop/ScreenSaver",
                "org.freedesktop.ScreenSaver",
            ),
            (
                "org.gnome.ScreenSaver",
                "/org/gnome/ScreenSaver",
                "org.gnome.ScreenSaver",
            ),
        ] {
            if let Ok(proxy) = zbus::blocking::Proxy::new(&conn, dest, path, iface) {
                if let Ok(active) = proxy.call::<_, _, bool>("GetActive", &()) {
                    return Some(active);
                }
            }
        }
        None
    }

    fn active_foreground_app(&self) -> Option<String> {
        let raw_name = if let Ok(win) = active_win_pos_rs::get_active_window() {
            let pid = u32::try_from(win.process_id).unwrap_or(0);
            if pid > 0 {
                lookup_process_name(pid).unwrap_or(win.app_name)
            } else {
                win.app_name
            }
        } else {
            Self::get_active_window_wayland_dbus()?.app_name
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
        let mut apps = Self::list_open_windows_x11().unwrap_or_default();
        if apps.is_empty() {
            if let Some(active) = self.get_active_window() {
                if !active.app_name.trim().is_empty()
                    && !active.app_name.to_lowercase().contains("hyperlock")
                {
                    apps.push(OpenAppInfo {
                        app_name: active.app_name,
                        window_title: active.window_title,
                    });
                }
            }
        }
        apps.sort_by(|a, b| a.app_name.to_lowercase().cmp(&b.app_name.to_lowercase()));
        apps
    }

    fn minimize_active_window(&self) -> Result<(), String> {
        if let Ok(status) = Command::new("xdotool")
            .args(["getactivewindow", "windowminimize"])
            .status()
        {
            if status.success() {
                return Ok(());
            }
        }

        if let Ok(status) = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.kde.KWin",
                "--object-path",
                "/KWin",
                "--method",
                "org.kde.KWin.showDesktop",
                "true",
            ])
            .status()
        {
            if status.success() {
                return Ok(());
            }
        }

        Err("unable to minimize active window (xdotool / KWin unavailable)".to_string())
    }

    fn set_do_not_disturb(&self, enabled: bool) -> Result<(), String> {
        let conn = zbus::blocking::Connection::session()
            .map_err(|e| format!("D-Bus session unavailable: {e}"))?;

        let proxy = zbus::blocking::Proxy::new(
            &conn,
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
        )
        .map_err(|e| format!("failed to create Notifications D-Bus proxy: {e}"))?;

        let mut guard = self
            .dnd_cookie
            .lock()
            .map_err(|_| "DND cookie mutex poisoned".to_string())?;

        if enabled {
            if guard.is_some() {
                return Ok(());
            }
            let hints: HashMap<&str, Value<'_>> = HashMap::new();
            let cookie: u32 = proxy
                .call("Inhibit", &("Hyperlock", "Focus session active", hints))
                .map_err(|e| format!("Notifications.Inhibit failed: {e}"))?;
            *guard = Some(cookie);
        } else if let Some(cookie) = guard.take() {
            proxy
                .call::<_, _, ()>("UnInhibit", &(cookie,))
                .map_err(|e| format!("Notifications.UnInhibit failed: {e}"))?;
        }

        Ok(())
    }

    fn play_completion_chime(&self, kind: ChimeKind) -> Result<(), String> {
        let path = cached_chime_wav_path(kind)?;
        for player in ["pw-play", "paplay", "aplay"] {
            if Command::new(player)
                .arg(&path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok()
            {
                return Ok(());
            }
        }
        Ok(())
    }

    fn send_completion_notification(&self, title: &str, body: &str) -> Result<(), String> {
        let conn = zbus::blocking::Connection::session()
            .map_err(|e| format!("D-Bus session unavailable: {e}"))?;
        let proxy = zbus::blocking::Proxy::new(
            &conn,
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
        )
        .map_err(|e| format!("failed to create Notifications D-Bus proxy: {e}"))?;

        let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
        hints.insert("suppress-sound", Value::Bool(true));
        let actions: Vec<&str> = Vec::new();
        let _: u32 = proxy
            .call(
                "Notify",
                &("Hyperlock", 0u32, "", title, body, actions, hints, 4000i32),
            )
            .map_err(|e| format!("Notifications.Notify failed: {e}"))?;
        Ok(())
    }

    fn configure_resident_app(&self) -> Result<(), String> {
        Ok(())
    }

    fn apply_skip_taskbar(&self, window: &dyn HasWindowHandle) -> Result<(), String> {
        let Ok(handle) = window.window_handle() else {
            return Ok(());
        };
        let xwin_id: u32 = match handle.as_raw() {
            RawWindowHandle::Xlib(h) => u32::try_from(h.window).map_err(|_| "invalid X11 id")?,
            RawWindowHandle::Xcb(h) => h.window.get(),
            _ => return Ok(()),
        };

        let (conn, screen_num) =
            x11rb::connect(None).map_err(|e| format!("X11 connect failed: {e}"))?;
        let root = conn.setup().roots[screen_num].root;

        let wm_state = conn
            .intern_atom(false, b"_NET_WM_STATE")
            .map_err(|e| format!("intern _NET_WM_STATE failed: {e}"))?
            .reply()
            .map_err(|e| format!("reply _NET_WM_STATE failed: {e}"))?
            .atom;
        let skip_taskbar = conn
            .intern_atom(false, b"_NET_WM_STATE_SKIP_TASKBAR")
            .map_err(|e| format!("intern SKIP_TASKBAR failed: {e}"))?
            .reply()
            .map_err(|e| format!("reply SKIP_TASKBAR failed: {e}"))?
            .atom;
        let skip_pager = conn
            .intern_atom(false, b"_NET_WM_STATE_SKIP_PAGER")
            .map_err(|e| format!("intern SKIP_PAGER failed: {e}"))?
            .reply()
            .map_err(|e| format!("reply SKIP_PAGER failed: {e}"))?
            .atom;

        // Also update the property directly in case the window is not yet mapped.
        let atoms = [skip_taskbar, skip_pager];
        let mut atom_bytes = Vec::with_capacity(atoms.len() * 4);
        for a in atoms {
            atom_bytes.extend_from_slice(&a.to_ne_bytes());
        }
        let _ = conn.change_property(
            x11rb::protocol::xproto::PropMode::APPEND,
            xwin_id,
            wm_state,
            AtomEnum::ATOM,
            32,
            u32::try_from(atoms.len()).unwrap_or(2),
            &atom_bytes,
        );

        let event = ClientMessageEvent {
            response_type: CLIENT_MESSAGE_EVENT,
            format: 32,
            sequence: 0,
            window: xwin_id,
            type_: wm_state,
            data: ClientMessageData::from([1u32, skip_taskbar, skip_pager, 1, 0]),
        };
        let _ = conn.send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            event,
        );
        let _ = conn.flush();

        Ok(())
    }

    fn apply_rounded_corners(&self, _window: &dyn HasWindowHandle) -> Result<(), String> {
        Ok(())
    }

    fn primary_work_area(&self) -> Option<WorkArea> {
        let (conn, screen_num) = x11rb::connect(None).ok()?;
        let screen = conn.setup().roots.get(screen_num)?;
        let workarea_atom = conn
            .intern_atom(false, b"_NET_WORKAREA")
            .ok()?
            .reply()
            .ok()?
            .atom;

        let reply = conn
            .get_property(false, screen.root, workarea_atom, AtomEnum::CARDINAL, 0, 4)
            .ok()?
            .reply()
            .ok()?;

        let mut vals = reply.value32()?;
        let x = vals.next()? as f32;
        let y = vals.next()? as f32;
        let w = vals.next()? as f32;
        let h = vals.next()? as f32;
        if w > 0.0 && h > 0.0 {
            Some(WorkArea {
                x,
                y,
                width: w,
                height: h,
            })
        } else {
            Some(WorkArea {
                x: 0.0,
                y: 0.0,
                width: f32::from(screen.width_in_pixels),
                height: f32::from(screen.height_in_pixels),
            })
        }
    }

    fn list_monitor_work_areas(&self) -> Vec<MonitorWorkArea> {
        let Ok((conn, screen_num)) = x11rb::connect(None) else {
            return Vec::new();
        };
        let Some(screen) = conn.setup().roots.get(screen_num) else {
            return Vec::new();
        };

        let mut scale = 1.0_f32;
        if let Ok(rm_cookie) = conn.intern_atom(false, b"RESOURCE_MANAGER") {
            if let Ok(rm_reply) = rm_cookie.reply() {
                if let Some(resources) =
                    read_x11_string(&conn, screen.root, rm_reply.atom, AtomEnum::STRING.into())
                {
                    for line in resources.lines() {
                        if let Some(raw_dpi) = line.strip_prefix("Xft.dpi:") {
                            if let Ok(dpi) = raw_dpi.trim().parse::<f32>() {
                                if dpi.is_finite() && dpi > 0.0 {
                                    scale = (dpi / 96.0).clamp(0.5, 4.0);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
        if (scale - 1.0).abs() < f32::EPSILON {
            if let Ok(gdk_scale) = std::env::var("GDK_SCALE") {
                if let Ok(parsed) = gdk_scale.trim().parse::<f32>() {
                    if parsed.is_finite() && parsed > 0.0 {
                        scale = parsed.clamp(0.5, 4.0);
                    }
                }
            }
        }

        let area = if let Some(workarea_atom) = conn
            .intern_atom(false, b"_NET_WORKAREA")
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| r.atom)
        {
            conn.get_property(false, screen.root, workarea_atom, AtomEnum::CARDINAL, 0, 4)
                .ok()
                .and_then(|c| c.reply().ok())
                .and_then(|reply| {
                    let mut vals = reply.value32()?;
                    let x = vals.next()? as f32;
                    let y = vals.next()? as f32;
                    let w = vals.next()? as f32;
                    let h = vals.next()? as f32;
                    (w > 0.0 && h > 0.0).then_some(WorkArea {
                        x,
                        y,
                        width: w,
                        height: h,
                    })
                })
        } else {
            None
        }
        .unwrap_or_else(|| WorkArea {
            x: 0.0,
            y: 0.0,
            width: f32::from(screen.width_in_pixels),
            height: f32::from(screen.height_in_pixels),
        });

        vec![MonitorWorkArea {
            x: area.x / scale,
            y: area.y / scale,
            width: area.width / scale,
            height: area.height / scale,
            is_primary: true,
        }]
    }

    fn system_accent_color(&self) -> Option<(u8, u8, u8)> {
        if let Ok(conn) = zbus::blocking::Connection::session() {
            if let Ok(proxy) = zbus::blocking::Proxy::new(
                &conn,
                "org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.Settings",
            ) {
                if let Ok(val) = proxy.call::<_, _, zbus::zvariant::OwnedValue>(
                    "Read",
                    &("org.freedesktop.appearance", "accent-color"),
                ) {
                    if let Ok((r, g, b)) = <(f64, f64, f64)>::try_from(val) {
                        let to_u8 = |c: f64| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
                        return Some((to_u8(r), to_u8(g), to_u8(b)));
                    }
                }
            }
        }
        Some((0, 120, 212))
    }

    fn supports_global_hotkeys(&self) -> bool {
        std::env::var_os("DISPLAY").is_some() && x11rb::connect(None).is_ok()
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
