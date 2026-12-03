#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod diagnostics;
mod rules_io;
mod subscriptions;
mod theme;
mod ui;
mod updater;
mod views;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;
use hyperlock_config::AppConfig;
use hyperlock_platform::default_platform_provider;
use tray_icon::menu::{Menu, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::app::HyperlockApp;
use crate::subscriptions::{
    TRAY_ID_BRAIN_DUMP, TRAY_ID_OPEN_CONFIGURATOR, TRAY_ID_QUIT, TRAY_ID_TOGGLE_BUBBLE,
};
use crate::theme::{FONT_UI, JETBRAINS_MONO_BYTES};

fn main() -> iced::Result {
    diagnostics::install_panic_hook();

    // Configure resident accessory policy before starting tray/daemon (hides Dock icon on macOS).
    let _ = default_platform_provider().configure_resident_app();
    let _tray_icon = init_tray_icon();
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
    .run_with(move || HyperlockApp::initialize(hotkey_manager, registered_hotkey))
}

fn init_tray_icon() -> Option<TrayIcon> {
    let menu = Menu::new();
    let item_bubble = MenuItem::with_id(
        TRAY_ID_TOGGLE_BUBBLE,
        "Mostrar / Minimizar Focus Bubble",
        true,
        None,
    );
    let item_configurator = MenuItem::with_id(
        TRAY_ID_OPEN_CONFIGURATOR,
        "Configurar Hyperlock...",
        true,
        None,
    );
    let item_braindump = MenuItem::with_id(
        TRAY_ID_BRAIN_DUMP,
        "Captura Rápida (Brain Dump)",
        true,
        None,
    );
    let item_quit = MenuItem::with_id(TRAY_ID_QUIT, "Salir y Restaurar Bloqueos", true, None);

    let _ = menu.append_items(&[
        &item_bubble,
        &item_configurator,
        &item_braindump,
        &item_quit,
    ]);

    let icon = load_tray_icon()?;
    match TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Hyperlock")
        .with_icon(icon)
        .build()
    {
        Ok(tray) => Some(tray),
        Err(err) => {
            eprintln!("hyperlock: tray icon unavailable: {err}");
            diagnostics::log_diagnostic("tray", &format!("tray icon unavailable: {err}"));
            None
        }
    }
}

fn init_global_hotkey() -> (Option<GlobalHotKeyManager>, Option<HotKey>) {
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
    let rgba = include_bytes!(concat!(env!("OUT_DIR"), "/tray_icon_32.rgba")).to_vec();
    Icon::from_rgba(rgba, 32, 32).ok()
}
