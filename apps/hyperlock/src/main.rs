mod app;
mod audio;
mod subscriptions;
mod theme;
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

struct SystemIntegrations {
    _tray_icon: Option<TrayIcon>,
    _hotkey_manager: Option<GlobalHotKeyManager>,
}

fn main() -> iced::Result {
    // Configure resident accessory policy before starting tray/daemon (hides Dock icon on macOS).
    let _ = default_platform_provider().configure_resident_app();
    let _integrations = init_system_integrations();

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
    .run_with(HyperlockApp::initialize)
}

fn init_system_integrations() -> SystemIntegrations {
    let tray = init_tray_icon();
    let hotkey = init_global_hotkey();
    SystemIntegrations {
        _tray_icon: tray,
        _hotkey_manager: hotkey,
    }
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

    let icon = build_procedural_tray_icon()?;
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
            None
        }
    }
}

fn init_global_hotkey() -> Option<GlobalHotKeyManager> {
    let manager = match GlobalHotKeyManager::new() {
        Ok(mgr) => mgr,
        Err(err) => {
            eprintln!("hyperlock: global hotkey manager unavailable: {err}");
            return None;
        }
    };

    let hotkey = AppConfig::load_or_init()
        .ok()
        .and_then(|cfg| cfg.brain_dump_hotkey.parse::<HotKey>().ok())
        .unwrap_or_else(|| HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Space));

    if let Err(err) = manager.register(hotkey) {
        eprintln!("hyperlock: unable to register brain dump hotkey: {err}");
        return None;
    }
    Some(manager)
}

fn build_procedural_tray_icon() -> Option<Icon> {
    // 16x16 minimal dark rounded badge with phosphor amber core (#F59E0B).
    let size = 16usize;
    let mut rgba = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= 3.6 {
                rgba.extend_from_slice(&[245, 158, 11, 255]);
            } else if dist <= 7.0 {
                rgba.extend_from_slice(&[18, 21, 27, 255]);
            } else {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    Icon::from_rgba(rgba, size as u32, size as u32).ok()
}
