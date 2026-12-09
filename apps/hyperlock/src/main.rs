#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod blocking_ui;
mod diagnostics;
mod i18n;
mod mqtt;
mod rules_io;
mod subscriptions;
mod theme;
mod ui;
mod updater;
mod views;
mod webhooks;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;
use hyperlock_config::AppConfig;
use hyperlock_platform::default_platform_provider;
use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::app::HyperlockApp;
use crate::blocking_ui::{format_pass_countdown_mm_ss, TrayQuotaPassItem};
use crate::i18n::{fmt_tray_end_pass, fmt_tray_start_pass, strings, Lang};
use crate::subscriptions::{
    TRAY_ID_BRAIN_DUMP, TRAY_ID_OPEN_CONFIGURATOR, TRAY_ID_QUIT, TRAY_ID_TOGGLE_BUBBLE,
    TRAY_ID_WHATS_NEW, TRAY_PREFIX_END_PASS, TRAY_PREFIX_START_PASS,
};
use crate::theme::{
    FONT_UI, JETBRAINS_MONO_BYTES, JETBRAINS_MONO_SEMIBOLD_BYTES, MANROPE_MEDIUM_BYTES,
    MANROPE_REGULAR_BYTES, MANROPE_SEMIBOLD_BYTES,
};

fn format_tray_quota_item_parts(lang: Lang, item: &TrayQuotaPassItem) -> (String, String, bool) {
    if let Some(rem_secs) = item.active_pass_remaining_secs {
        let id = format!("{TRAY_PREFIX_END_PASS}{}", item.rule_id);
        let label = fmt_tray_end_pass(
            lang,
            &item.rule_name,
            &format_pass_countdown_mm_ss(rem_secs),
        );
        (id, label, item.enabled_in_tray)
    } else {
        let id = format!("{TRAY_PREFIX_START_PASS}{}", item.rule_id);
        let label = fmt_tray_start_pass(
            lang,
            &item.rule_name,
            item.available_mins,
            item.pass_duration_mins,
        );
        (id, label, item.enabled_in_tray)
    }
}

#[cfg(not(target_os = "linux"))]
#[derive(Clone)]
pub struct TrayMenuHandles {
    pub menu: Menu,
    pub bubble: MenuItem,
    pub configurator: MenuItem,
    pub whats_new: MenuItem,
    pub braindump: MenuItem,
    pub quit: MenuItem,
    dynamic_sep: std::sync::Arc<std::sync::Mutex<Option<PredefinedMenuItem>>>,
    dynamic_quota_items: std::sync::Arc<std::sync::Mutex<Vec<MenuItem>>>,
}

#[cfg(not(target_os = "linux"))]
impl TrayMenuHandles {
    pub fn apply_lang(&self, lang: Lang) {
        let s = strings(lang);
        self.bubble.set_text(s.tray_toggle_bubble);
        self.configurator.set_text(s.tray_configurator);
        self.whats_new.set_text(s.tray_whats_new);
        self.braindump.set_text(s.tray_braindump);
        self.quit.set_text(s.tray_quit);
    }

    pub fn sync_quota_passes(&self, lang: Lang, items: &[TrayQuotaPassItem]) {
        if let Ok(mut guard) = self.dynamic_quota_items.lock() {
            for old_item in guard.drain(..) {
                let _ = self.menu.remove(&old_item);
            }
            if let Ok(mut sep_guard) = self.dynamic_sep.lock() {
                if let Some(old_sep) = sep_guard.take() {
                    let _ = self.menu.remove(&old_sep);
                }
                if !items.is_empty() {
                    let sep = PredefinedMenuItem::separator();
                    let _ = self.menu.insert(&sep, 4);
                    *sep_guard = Some(sep);
                    for (idx, item) in items.iter().enumerate() {
                        let (id, label, enabled) = format_tray_quota_item_parts(lang, item);
                        let menu_item = MenuItem::with_id(id, label, enabled, None);
                        let _ = self.menu.insert(&menu_item, 5 + idx);
                        guard.push(menu_item);
                    }
                }
            }
        }
    }
}

#[cfg(target_os = "linux")]
enum TrayThreadCommand {
    ApplyLang(Lang),
    SyncQuotaPasses(Lang, Vec<TrayQuotaPassItem>),
}

#[cfg(target_os = "linux")]
#[derive(Clone)]
pub struct TrayMenuHandles {
    tx: std::sync::mpsc::Sender<TrayThreadCommand>,
}

#[cfg(target_os = "linux")]
impl TrayMenuHandles {
    pub fn apply_lang(&self, lang: Lang) {
        let _ = self.tx.send(TrayThreadCommand::ApplyLang(lang));
    }

    pub fn sync_quota_passes(&self, lang: Lang, items: &[TrayQuotaPassItem]) {
        let _ = self
            .tx
            .send(TrayThreadCommand::SyncQuotaPasses(lang, items.to_vec()));
    }
}

#[cfg(target_os = "linux")]
fn prefer_x11_windowing_on_linux() {
    if std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var_os("HYPERLOCK_USE_WAYLAND").is_none()
        && default_platform_provider().supports_global_hotkeys()
    {
        std::env::remove_var("WAYLAND_DISPLAY");
        std::env::remove_var("WAYLAND_SOCKET");
    }
}

fn main() -> iced::Result {
    diagnostics::install_panic_hook();

    #[cfg(target_os = "linux")]
    prefer_x11_windowing_on_linux();

    // Configure resident accessory policy before starting tray/daemon (hides Dock icon on macOS).
    let _ = default_platform_provider().configure_resident_app();
    let initial_cfg = AppConfig::load_existing_or_default_readonly();
    let initial_lang = Lang::resolve(initial_cfg.language);
    let (_tray_icon, tray_handles) = init_tray_icon(initial_lang);
    let (hotkey_manager, registered_hotkey) = init_global_hotkey(&initial_cfg);

    iced::daemon(
        HyperlockApp::title,
        HyperlockApp::update,
        HyperlockApp::view,
    )
    .font(MANROPE_REGULAR_BYTES)
    .font(MANROPE_MEDIUM_BYTES)
    .font(MANROPE_SEMIBOLD_BYTES)
    .font(JETBRAINS_MONO_BYTES)
    .font(JETBRAINS_MONO_SEMIBOLD_BYTES)
    .default_font(FONT_UI)
    .subscription(HyperlockApp::subscription)
    .style(HyperlockApp::style)
    .antialiasing(true)
    .run_with(move || HyperlockApp::initialize(hotkey_manager, registered_hotkey, tray_handles))
}

fn build_tray_icon(menu: Menu) -> Option<TrayIcon> {
    let icon = load_tray_icon()?;
    match TrayIconBuilder::new()
        .with_id("hyperlock.tray.v2")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Hyperlock")
        .with_icon(icon)
        .build()
    {
        Ok(tray) => {
            // Re-send icon update so shells flush any cached icon from older builds.
            if let Some(fresh_icon) = load_tray_icon() {
                let _ = tray.set_icon(Some(fresh_icon));
            }
            Some(tray)
        }
        Err(err) => {
            eprintln!("hyperlock: tray icon unavailable: {err}");
            diagnostics::log_diagnostic("tray", &format!("tray icon unavailable: {err}"));
            None
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn init_tray_icon(lang: Lang) -> (Option<TrayIcon>, Option<TrayMenuHandles>) {
    let s = strings(lang);
    let menu = Menu::new();
    let item_bubble = MenuItem::with_id(TRAY_ID_TOGGLE_BUBBLE, s.tray_toggle_bubble, true, None);
    let item_configurator =
        MenuItem::with_id(TRAY_ID_OPEN_CONFIGURATOR, s.tray_configurator, true, None);
    let item_whats_new = MenuItem::with_id(TRAY_ID_WHATS_NEW, s.tray_whats_new, true, None);
    let item_braindump = MenuItem::with_id(TRAY_ID_BRAIN_DUMP, s.tray_braindump, true, None);
    let item_quit = MenuItem::with_id(TRAY_ID_QUIT, s.tray_quit, true, None);

    let _ = menu.append_items(&[
        &item_bubble,
        &item_configurator,
        &item_whats_new,
        &item_braindump,
        &item_quit,
    ]);

    let handles = TrayMenuHandles {
        menu: menu.clone(),
        bubble: item_bubble,
        configurator: item_configurator,
        whats_new: item_whats_new,
        braindump: item_braindump,
        quit: item_quit,
        dynamic_sep: std::sync::Arc::new(std::sync::Mutex::new(None)),
        dynamic_quota_items: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
    };

    let tray = build_tray_icon(menu);
    (tray, Some(handles))
}

#[cfg(target_os = "linux")]
fn build_linux_tray_menu(lang: Lang, quota_items: &[TrayQuotaPassItem]) -> Menu {
    let s = strings(lang);
    let menu = Menu::new();
    let item_bubble = MenuItem::with_id(TRAY_ID_TOGGLE_BUBBLE, s.tray_toggle_bubble, true, None);
    let item_configurator =
        MenuItem::with_id(TRAY_ID_OPEN_CONFIGURATOR, s.tray_configurator, true, None);
    let item_whats_new = MenuItem::with_id(TRAY_ID_WHATS_NEW, s.tray_whats_new, true, None);
    let item_braindump = MenuItem::with_id(TRAY_ID_BRAIN_DUMP, s.tray_braindump, true, None);
    let item_quit = MenuItem::with_id(TRAY_ID_QUIT, s.tray_quit, true, None);

    let _ = menu.append(&item_bubble);
    let _ = menu.append(&item_configurator);
    let _ = menu.append(&item_whats_new);
    let _ = menu.append(&item_braindump);
    if !quota_items.is_empty() {
        let _ = menu.append(&PredefinedMenuItem::separator());
        for item in quota_items {
            let (id, label, enabled) = format_tray_quota_item_parts(lang, item);
            let quota_item = MenuItem::with_id(id, label, enabled, None);
            let _ = menu.append(&quota_item);
        }
    }
    let _ = menu.append(&item_quit);
    menu
}

#[cfg(target_os = "linux")]
fn init_tray_icon(lang: Lang) -> (Option<TrayIcon>, Option<TrayMenuHandles>) {
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Option<TrayMenuHandles>>();

    let spawned = std::thread::Builder::new()
        .name("hyperlock-gtk-tray".to_string())
        .spawn(move || {
            if let Err(err) = gtk::init() {
                eprintln!("hyperlock: gtk::init failed, tray disabled: {err}");
                diagnostics::log_diagnostic("tray", &format!("gtk::init failed: {err}"));
                let _ = ready_tx.send(None);
                return;
            }

            let mut current_lang = lang;
            let mut current_quota_items: Vec<TrayQuotaPassItem> = Vec::new();
            let menu = build_linux_tray_menu(current_lang, &current_quota_items);

            let Some(tray) = build_tray_icon(menu) else {
                let _ = ready_tx.send(None);
                return;
            };

            let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<TrayThreadCommand>();
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
                let mut needs_rebuild = false;
                loop {
                    match cmd_rx.try_recv() {
                        Ok(TrayThreadCommand::ApplyLang(next_lang)) => {
                            current_lang = next_lang;
                            needs_rebuild = true;
                        }
                        Ok(TrayThreadCommand::SyncQuotaPasses(next_lang, next_items)) => {
                            current_lang = next_lang;
                            current_quota_items = next_items;
                            needs_rebuild = true;
                        }
                        Err(std::sync::mpsc::TryRecvError::Empty) => {
                            if needs_rebuild {
                                let rebuilt =
                                    build_linux_tray_menu(current_lang, &current_quota_items);
                                tray.set_menu(Some(Box::new(rebuilt)));
                            }
                            return gtk::glib::ControlFlow::Continue;
                        }
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            let _keep = &tray;
                            gtk::main_quit();
                            return gtk::glib::ControlFlow::Break;
                        }
                    }
                }
            });

            let _ = ready_tx.send(Some(TrayMenuHandles { tx: cmd_tx }));
            gtk::main();
        });

    if let Err(err) = spawned {
        eprintln!("hyperlock: unable to spawn GTK tray thread: {err}");
        diagnostics::log_diagnostic("tray", &format!("tray thread failed: {err}"));
        return (None, None);
    }

    let handles = ready_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .ok()
        .flatten();
    (None, handles)
}

fn init_global_hotkey(initial_cfg: &AppConfig) -> (Option<GlobalHotKeyManager>, Option<HotKey>) {
    if !default_platform_provider().supports_global_hotkeys() {
        eprintln!("hyperlock: global hotkeys unavailable in current display session");
        diagnostics::log_diagnostic(
            "hotkey",
            "global hotkeys skipped: X11/XWayland DISPLAY unavailable",
        );
        return (None, None);
    }

    let manager = match GlobalHotKeyManager::new() {
        Ok(mgr) => mgr,
        Err(err) => {
            eprintln!("hyperlock: global hotkey manager unavailable: {err}");
            diagnostics::log_diagnostic("hotkey", &format!("manager unavailable: {err}"));
            return (None, None);
        }
    };

    let hotkey = initial_cfg
        .brain_dump_hotkey
        .parse::<HotKey>()
        .unwrap_or_else(|_| {
            let mods = if cfg!(target_os = "macos") {
                Modifiers::SUPER | Modifiers::SHIFT
            } else {
                Modifiers::CONTROL | Modifiers::SHIFT
            };
            HotKey::new(Some(mods), Code::Space)
        });

    if let Err(err) = manager.register(hotkey) {
        eprintln!("hyperlock: unable to register brain dump hotkey: {err}");
        diagnostics::log_diagnostic("hotkey", &format!("unable to register hotkey: {err}"));
        return (Some(manager), None);
    }
    (Some(manager), Some(hotkey))
}

fn load_tray_icon() -> Option<Icon> {
    let rgba = include_bytes!(concat!(env!("OUT_DIR"), "/tray_icon_64.rgba")).to_vec();
    Icon::from_rgba(rgba, 64, 64).ok()
}
