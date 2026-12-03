#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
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
use tray_icon::menu::{Menu, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::app::HyperlockApp;
use crate::i18n::{strings, Lang};
use crate::subscriptions::{
    TRAY_ID_BRAIN_DUMP, TRAY_ID_OPEN_CONFIGURATOR, TRAY_ID_QUIT, TRAY_ID_TOGGLE_BUBBLE,
};
use crate::theme::{FONT_UI, JETBRAINS_MONO_BYTES};

#[cfg(not(target_os = "linux"))]
#[derive(Clone)]
pub struct TrayMenuHandles {
    pub bubble: MenuItem,
    pub configurator: MenuItem,
    pub braindump: MenuItem,
    pub quit: MenuItem,
}

#[cfg(not(target_os = "linux"))]
impl TrayMenuHandles {
    pub fn apply_lang(&self, lang: Lang) {
        let s = strings(lang);
        self.bubble.set_text(s.tray_toggle_bubble);
        self.configurator.set_text(s.tray_configurator);
        self.braindump.set_text(s.tray_braindump);
        self.quit.set_text(s.tray_quit);
    }
}

#[cfg(target_os = "linux")]
enum TrayThreadCommand {
    ApplyLang(Lang),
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
    let initial_lang = AppConfig::load_or_init()
        .map(|cfg| Lang::resolve(cfg.language))
        .unwrap_or_else(|_| Lang::resolve(Default::default()));
    let (_tray_icon, tray_handles) = init_tray_icon(initial_lang);
    let (hotkey_manager, registered_hotkey) = init_global_hotkey();

    iced::daemon(
        HyperlockApp::title,
        HyperlockApp::update,
        HyperlockApp::view,
    )
    .font(JETBRAINS_MONO_BYTES)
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
    let item_braindump = MenuItem::with_id(TRAY_ID_BRAIN_DUMP, s.tray_braindump, true, None);
    let item_quit = MenuItem::with_id(TRAY_ID_QUIT, s.tray_quit, true, None);

    let _ = menu.append_items(&[
        &item_bubble,
        &item_configurator,
        &item_braindump,
        &item_quit,
    ]);

    let handles = TrayMenuHandles {
        bubble: item_bubble,
        configurator: item_configurator,
        braindump: item_braindump,
        quit: item_quit,
    };

    let tray = build_tray_icon(menu);
    (tray, Some(handles))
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

            let s = strings(lang);
            let menu = Menu::new();
            let item_bubble =
                MenuItem::with_id(TRAY_ID_TOGGLE_BUBBLE, s.tray_toggle_bubble, true, None);
            let item_configurator =
                MenuItem::with_id(TRAY_ID_OPEN_CONFIGURATOR, s.tray_configurator, true, None);
            let item_braindump =
                MenuItem::with_id(TRAY_ID_BRAIN_DUMP, s.tray_braindump, true, None);
            let item_quit = MenuItem::with_id(TRAY_ID_QUIT, s.tray_quit, true, None);

            let _ = menu.append_items(&[
                &item_bubble,
                &item_configurator,
                &item_braindump,
                &item_quit,
            ]);

            let tray = build_tray_icon(menu);
            if tray.is_none() {
                let _ = ready_tx.send(None);
                return;
            }

            let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<TrayThreadCommand>();
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(200), move || loop {
                match cmd_rx.try_recv() {
                    Ok(TrayThreadCommand::ApplyLang(next_lang)) => {
                        let next_s = strings(next_lang);
                        item_bubble.set_text(next_s.tray_toggle_bubble);
                        item_configurator.set_text(next_s.tray_configurator);
                        item_braindump.set_text(next_s.tray_braindump);
                        item_quit.set_text(next_s.tray_quit);
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        return gtk::glib::ControlFlow::Continue;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        gtk::main_quit();
                        return gtk::glib::ControlFlow::Break;
                    }
                }
            });

            let _ = ready_tx.send(Some(TrayMenuHandles { tx: cmd_tx }));
            // Keep `_tray` alive on the GTK thread while running its event loop.
            let _keep_tray = tray;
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

fn init_global_hotkey() -> (Option<GlobalHotKeyManager>, Option<HotKey>) {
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

    let hotkey = AppConfig::load_or_init()
        .ok()
        .and_then(|cfg| cfg.brain_dump_hotkey.parse::<HotKey>().ok())
        .unwrap_or_else(|| HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Space));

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
