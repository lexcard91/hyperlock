use hyperlock_config::LanguagePreference;
use hyperlock_platform::detect_system_language_code;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Es,
    En,
}

impl Lang {
    pub fn resolve(pref: LanguagePreference) -> Self {
        match pref {
            LanguagePreference::Es => Self::Es,
            LanguagePreference::En => Self::En,
            LanguagePreference::System => {
                if detect_system_language_code() == "es" {
                    Self::Es
                } else {
                    Self::En
                }
            }
        }
    }
}

pub fn strings(lang: Lang) -> &'static Strings {
    match lang {
        Lang::Es => &STRINGS_ES,
        Lang::En => &STRINGS_EN,
    }
}

pub struct Strings {
    // Window titles
    pub title_bubble: &'static str,
    pub title_config: &'static str,
    pub title_friction: &'static str,
    pub title_braindump: &'static str,
    pub title_onboarding: &'static str,
    // Tray menu
    pub tray_toggle_bubble: &'static str,
    pub tray_configurator: &'static str,
    pub tray_whats_new: &'static str,
    pub tray_braindump: &'static str,
    pub tray_quit: &'static str,
    // Lock levels
    pub lock_l1_tip: &'static str,
    pub lock_l2_tip: &'static str,
    pub lock_l3_tip: &'static str,
    pub lock_l1_label: &'static str,
    pub lock_l2_label: &'static str,
    pub lock_l3_label: &'static str,
    // Bubble
    pub bubble_flow_infinity: &'static str,
    pub bubble_break_btn: &'static str,
    pub bubble_flow_btn: &'static str,
    pub bubble_start_tip: &'static str,
    pub bubble_extend_tip: &'static str,
    pub bubble_stop_tip: &'static str,
    pub bubble_skip_tip: &'static str,
    pub bubble_pin_tip: &'static str,
    pub bubble_unpin_tip: &'static str,
    pub bubble_settings_tip: &'static str,
    pub bubble_settings_update_tip: &'static str,
    pub bubble_settings_whats_new_tip: &'static str,
    pub bubble_strict_reset: &'static str,
    pub bubble_strict_reminder: &'static str,
    pub bubble_flow_nudge_short: &'static str,
    // Configurator shell & sidebar
    pub cfg_header_title: &'static str,
    pub tab_focus: &'static str,
    pub tab_blocks: &'static str,
    pub tab_appearance: &'static str,
    pub tab_integrations: &'static str,
    pub tab_about: &'static str,
    pub badge_new: &'static str,
    pub sidebar_update_available: &'static str,
    pub sidebar_update_btn: &'static str,
    pub sidebar_view_release: &'static str,
    pub sidebar_preparing: &'static str,
    pub sidebar_install_now: &'static str,
    pub footer_reset: &'static str,
    pub footer_autosaved: &'static str,
    // Configurator -> Focus
    pub sec_timeline: &'static str,
    pub sec_end_of_focus: &'static str,
    pub sec_breaks: &'static str,
    pub sec_alerts_clock: &'static str,
    pub sec_quick_capture: &'static str,
    pub preset_pomodoro: &'static str,
    pub seg_focus: &'static str,
    pub seg_short_break: &'static str,
    pub seg_long_break: &'static str,
    pub seg_max_flow: &'static str,
    pub lbl_end_of_focus: &'static str,
    pub end_ask: &'static str,
    pub end_break: &'static str,
    pub end_flow: &'static str,
    pub lbl_proportional_break: &'static str,
    pub desc_proportional_break: &'static str,
    pub lbl_flow_nudge: &'static str,
    pub desc_flow_nudge: &'static str,
    pub lbl_strict_break: &'static str,
    pub desc_strict_break: &'static str,
    pub lbl_strict_break_behavior: &'static str,
    pub strict_reset_opt: &'static str,
    pub strict_reminder_opt: &'static str,
    pub lbl_passive_reading: &'static str,
    pub desc_passive_reading: &'static str,
    pub lbl_completion_sound: &'static str,
    pub lbl_completion_notif: &'static str,
    pub lbl_show_seconds: &'static str,
    // Configurator -> Blocking
    pub sec_blocks_vault: &'static str,
    pub sec_blocks_service: &'static str,
    pub svc_title: &'static str,
    pub svc_non_windows: &'static str,
    pub svc_active: &'static str,
    pub svc_stopped: &'static str,
    pub svc_not_installed: &'static str,
    pub svc_processing: &'static str,
    pub svc_uninstall: &'static str,
    pub svc_enable: &'static str,
    pub btn_block: &'static str,
    pub open_apps_searching: &'static str,
    pub open_apps_in_list: &'static str,
    pub btn_import: &'static str,
    pub btn_export: &'static str,
    pub add_web: &'static str,
    pub add_app: &'static str,
    pub add_web_placeholder: &'static str,
    pub add_app_placeholder: &'static str,
    pub rules_empty: &'static str,
    pub kind_web_badge: &'static str,
    pub kind_app_badge: &'static str,
    pub blocks_title: &'static str,
    pub blocks_subtitle: &'static str,
    pub btn_new_rule: &'static str,
    pub rule_cards_empty: &'static str,
    pub allowlist_card_title: &'static str,
    pub allowlist_card_desc: &'static str,
    pub allowlist_conflict_tooltip: &'static str,
    pub mode_focus_label: &'static str,
    pub mode_always_label: &'static str,
    pub mode_detox_label: &'static str,
    pub mode_quota_label: &'static str,
    pub mode_focus_desc: &'static str,
    pub mode_always_desc: &'static str,
    pub lock_badge_l1: &'static str,
    pub lock_badge_l2: &'static str,
    pub lock_badge_l3: &'static str,
    pub quota_break_allowed: &'static str,
    pub quota_break_blocked: &'static str,
    pub btn_extend_detox_24h: &'static str,
    pub btn_cancel_l3_unlock: &'static str,
    pub detox_expired_badge: &'static str,
    pub rule_open_radar_btn: &'static str,
    pub editor_lbl_templates: &'static str,
    pub rule_categories_title: &'static str,
    pub rule_categories_empty: &'static str,
    pub rule_add_category_title: &'static str,
    pub rule_manual_targets_label: &'static str,
    pub rule_manual_targets_empty: &'static str,
    pub rule_exceptions_title: &'static str,
    pub rule_exceptions_helper: &'static str,
    pub rule_exceptions_empty: &'static str,
    pub rule_exception_placeholder: &'static str,
    pub target_already_in_rule: &'static str,
    pub target_added_notice: &'static str,
    pub target_restored_notice: &'static str,
    pub exception_already_excluded: &'static str,
    pub exception_is_manual: &'static str,
    pub rule_search_placeholder: &'static str,
    pub rule_show_all: &'static str,
    pub rule_show_less: &'static str,
    pub editor_title_new: &'static str,
    pub editor_title_edit: &'static str,
    pub editor_lbl_name: &'static str,
    pub editor_name_placeholder: &'static str,
    pub editor_lbl_mode: &'static str,
    pub editor_lbl_lock_level: &'static str,
    pub editor_lbl_detox_hours: &'static str,
    pub editor_detox_1d: &'static str,
    pub editor_detox_3d: &'static str,
    pub editor_detox_7d: &'static str,
    pub editor_detox_30d: &'static str,
    pub editor_lbl_quota_source: &'static str,
    pub editor_quota_daily: &'static str,
    pub editor_quota_earned: &'static str,
    pub editor_lbl_daily_mins: &'static str,
    pub editor_lbl_pomodoros: &'static str,
    pub editor_lbl_reward_mins: &'static str,
    pub editor_lbl_daily_cap: &'static str,
    pub editor_lbl_pass_mins: &'static str,
    pub editor_lbl_reset_hour: &'static str,
    pub editor_lbl_allow_breaks: &'static str,
    pub editor_lbl_focus_include_breaks: &'static str,
    pub editor_hint_focus_include_breaks: &'static str,
    pub mode_focus_breaks_desc: &'static str,
    pub editor_lbl_initial_domains: &'static str,
    pub editor_lbl_initial_apps: &'static str,
    pub editor_btn_save: &'static str,
    pub editor_btn_create: &'static str,
    pub editor_btn_cancel: &'static str,
    pub rule_err_empty_name: &'static str,
    pub rule_err_detox_hours: &'static str,
    pub rule_err_quota_daily: &'static str,
    pub rule_err_quota_pomodoros: &'static str,
    pub rule_err_quota_reward: &'static str,
    pub rule_err_quota_cap: &'static str,
    pub rule_err_quota_pass: &'static str,
    pub rule_err_quota_reset_hour: &'static str,
    pub ratchet_l1_title: &'static str,
    pub ratchet_l1_body: &'static str,
    pub ratchet_l1_confirm: &'static str,
    pub ratchet_l2_title: &'static str,
    pub ratchet_l2_phrase: &'static str,
    pub ratchet_l2_placeholder: &'static str,
    pub ratchet_l2_paste_blocked: &'static str,
    pub ratchet_l2_confirm: &'static str,
    pub ratchet_l3_title: &'static str,
    pub ratchet_l3_request_body: &'static str,
    pub ratchet_l3_request_btn: &'static str,
    pub ratchet_l3_cancel_btn: &'static str,
    // Configurator -> Appearance
    pub sec_lang_theme: &'static str,
    pub sec_window: &'static str,
    pub lbl_theme: &'static str,
    pub lbl_theme_mode: &'static str,
    pub theme_neutral: &'static str,
    pub theme_system: &'static str,
    pub theme_light: &'static str,
    pub theme_paper: &'static str,
    pub theme_nord: &'static str,
    pub theme_midnight: &'static str,
    pub theme_dark: &'static str,
    pub lbl_language: &'static str,
    pub lang_system: &'static str,
    pub lang_es: &'static str,
    pub lang_en: &'static str,
    pub lbl_always_on_top: &'static str,
    pub desc_always_on_top: &'static str,
    pub lbl_anchor_screen: &'static str,
    pub anchor_short_tl: &'static str,
    pub anchor_short_tc: &'static str,
    pub anchor_short_tr: &'static str,
    pub anchor_short_bl: &'static str,
    pub anchor_short_bc: &'static str,
    pub anchor_short_br: &'static str,
    pub anchor_full_tl: &'static str,
    pub anchor_full_tc: &'static str,
    pub anchor_full_tr: &'static str,
    pub anchor_full_bl: &'static str,
    pub anchor_full_bc: &'static str,
    pub anchor_full_br: &'static str,
    pub anchor_free_position: &'static str,
    pub lbl_magnetic_snap: &'static str,
    pub desc_magnetic_snap: &'static str,
    pub lbl_transition_animations: &'static str,
    pub desc_transition_animations: &'static str,
    pub lbl_hotkey: &'static str,
    pub hotkey_press: &'static str,
    pub hotkey_capture: &'static str,
    pub hotkey_hide: &'static str,
    pub hotkey_edit: &'static str,
    pub hotkey_apply: &'static str,
    pub lbl_state_colors: &'static str,
    pub pal_standard: &'static str,
    pub pal_standard_desc: &'static str,
    pub pal_heatmap: &'static str,
    pub pal_heatmap_desc: &'static str,
    pub pal_mono: &'static str,
    pub pal_mono_desc: &'static str,
    pub pal_custom: &'static str,
    pub pal_custom_desc: &'static str,
    pub slot_focus: &'static str,
    pub slot_short_break: &'static str,
    pub slot_long_break: &'static str,
    pub slot_flow: &'static str,
    // Configurator -> Integrations
    pub sec_integrations: &'static str,
    pub wh_title: &'static str,
    pub wh_desc: &'static str,
    pub wh_url_lbl: &'static str,
    pub wh_url_placeholder: &'static str,
    pub wh_url_invalid: &'static str,
    pub wh_token_lbl: &'static str,
    pub wh_token_placeholder: &'static str,
    pub wh_events_lbl: &'static str,
    pub wh_test_btn: &'static str,
    pub wh_testing_btn: &'static str,
    pub wh_test_ok: &'static str,
    pub wh_future_note: &'static str,
    pub ev_focus_started: &'static str,
    pub ev_flow_entered: &'static str,
    pub ev_break_started: &'static str,
    pub ev_strict_break_reset: &'static str,
    pub ev_session_completed: &'static str,
    pub ev_session_stopped: &'static str,
    pub ev_brain_dump_saved: &'static str,
    pub mqtt_title: &'static str,
    pub mqtt_desc: &'static str,
    pub mqtt_host_lbl: &'static str,
    pub mqtt_port_lbl: &'static str,
    pub mqtt_tls_lbl: &'static str,
    pub mqtt_user_lbl: &'static str,
    pub mqtt_pass_lbl: &'static str,
    pub mqtt_base_topic_lbl: &'static str,
    pub mqtt_discovery_lbl: &'static str,
    pub mqtt_device_id_lbl: &'static str,
    pub mqtt_state_connected: &'static str,
    pub mqtt_state_connecting: &'static str,
    pub mqtt_state_disconnected: &'static str,
    pub mqtt_test_btn: &'static str,
    pub mqtt_testing_btn: &'static str,
    pub mqtt_test_ok: &'static str,
    pub mqtt_host_invalid: &'static str,
    // Configurator -> About
    pub sec_about: &'static str,
    pub sec_about_updates: &'static str,
    pub sec_about_support: &'static str,
    pub about_subtitle: &'static str,
    pub upd_title: &'static str,
    pub upd_idle: &'static str,
    pub upd_checking: &'static str,
    pub upd_unavailable: &'static str,
    pub upd_auto_desc: &'static str,
    pub upd_checking_btn: &'static str,
    pub upd_downloading_btn: &'static str,
    pub upd_download_install: &'static str,
    pub upd_open_file: &'static str,
    pub upd_check_btn: &'static str,
    pub upd_downloads_dir: &'static str,
    pub fb_title: &'static str,
    pub fb_desc: &'static str,
    pub fb_report_btn: &'static str,
    pub fb_copy_btn: &'static str,
    pub paths_title: &'static str,
    pub path_config: &'static str,
    pub path_data: &'static str,
    pub path_logs: &'static str,
    // Friction Curtain
    pub fric_default_intent: &'static str,
    pub fric_l1_wait: &'static str,
    pub fric_l1_ready: &'static str,
    pub fric_l1_placeholder: &'static str,
    pub fric_l2_paste_blocked: &'static str,
    pub fric_l2_prompt: &'static str,
    pub fric_l2_ok: &'static str,
    pub fric_l2_placeholder: &'static str,
    pub fric_l3_vault: &'static str,
    pub fric_l3_wait: &'static str,
    pub fric_l3_ready: &'static str,
    pub fric_continue: &'static str,
    pub fric_back_to_focus: &'static str,
    // Brain Dump
    pub bd_placeholder: &'static str,
    pub bd_save: &'static str,
    // App banners & notifications
    pub banner_pomodoro_reset: &'static str,
    pub banner_defaults_reset: &'static str,
    pub banner_hotkey_saved: &'static str,
    pub banner_hotkey_invalid: &'static str,
    pub banner_copied_diag: &'static str,
    pub banner_orphaned_hosts: &'static str,
    pub banner_installer_opened: &'static str,
    pub banner_update_downloaded: &'static str,
    pub banner_update_download_err: &'static str,
    pub banner_svc_active: &'static str,
    pub banner_svc_removed: &'static str,
    pub banner_svc_uac_hint: &'static str,
    pub banner_brain_dump_saved: &'static str,
    pub banner_rules_exported: &'static str,
    pub banner_import_empty: &'static str,
    pub notif_focus_done_title: &'static str,
    pub notif_break_done_title: &'static str,
    pub notif_break_done_body: &'static str,
    pub notif_cb_title: &'static str,
    pub notif_cb_body: &'static str,
    pub friction_stop_target: &'static str,
    // What's New & Help / Guide
    pub wn_view_btn: &'static str,
    pub wn_dismiss_tip: &'static str,
    pub about_help_title: &'static str,
    pub about_help_desc: &'static str,
    pub about_whats_new_btn: &'static str,
    pub about_replay_guide_btn: &'static str,
    // Onboarding 4-step tour
    pub onb_header_title: &'static str,
    pub onb_skip: &'static str,
    pub onb_back: &'static str,
    pub onb_next: &'static str,
    pub onb_finish_first_run: &'static str,
    pub onb_finish_replay: &'static str,
    pub onb_s1_title: &'static str,
    pub onb_s1_subtitle: &'static str,
    pub onb_s1_pomodoro: &'static str,
    pub onb_s1_flow: &'static str,
    pub onb_s1_short_break: &'static str,
    pub onb_s1_long_break: &'static str,
    pub onb_s1_tag_pomodoro: &'static str,
    pub onb_s1_tag_flow: &'static str,
    pub onb_s1_tag_short_break: &'static str,
    pub onb_s1_tag_long_break: &'static str,
    pub onb_s1_desc_pomodoro: &'static str,
    pub onb_s1_desc_flow: &'static str,
    pub onb_s1_desc_short_break: &'static str,
    pub onb_s1_desc_long_break: &'static str,
    pub onb_s1_no_pause_note: &'static str,
    pub onb_s2_title: &'static str,
    pub onb_s2_subtitle: &'static str,
    pub onb_s2_c1_title: &'static str,
    pub onb_s2_c1_desc: &'static str,
    pub onb_s2_c2_title: &'static str,
    pub onb_s2_c2_desc: &'static str,
    pub onb_s2_c3_title: &'static str,
    pub onb_s2_c3_desc: &'static str,
    pub onb_s2_c4_title: &'static str,
    pub onb_s2_c4_prefix: &'static str,
    pub onb_s3_title: &'static str,
    pub onb_s3_subtitle: &'static str,
    pub onb_s3_lvl_soft: &'static str,
    pub onb_s3_lvl_soft_hint: &'static str,
    pub onb_s3_lvl_firm: &'static str,
    pub onb_s3_lvl_firm_hint: &'static str,
    pub onb_s3_lvl_vault: &'static str,
    pub onb_s3_lvl_vault_hint: &'static str,
    pub onb_s3_cat_social: &'static str,
    pub onb_s3_cat_social_sub: &'static str,
    pub onb_s3_cat_streaming: &'static str,
    pub onb_s3_cat_streaming_sub: &'static str,
    pub onb_s3_cat_gaming: &'static str,
    pub onb_s3_cat_gaming_sub: &'static str,
    pub onb_s3_cat_news: &'static str,
    pub onb_s3_cat_news_sub: &'static str,
    pub onb_s3_btn_timer_only: &'static str,
    pub onb_s3_hosts_notice: &'static str,
    pub onb_s4_title: &'static str,
    pub onb_s4_subtitle: &'static str,
    pub onb_s4_b1_title: &'static str,
    pub onb_s4_b1_desc: &'static str,
    pub onb_s4_b2_title: &'static str,
    pub onb_s4_b2_desc: &'static str,
    pub onb_s4_b3_title: &'static str,
    pub onb_s4_b3_desc: &'static str,
    pub onb_s4_replay_hint: &'static str,
}

static STRINGS_ES: Strings = Strings {
    title_bubble: "Hyperlock — Focus Bubble",
    title_config: "Hyperlock — Configuración",
    title_friction: "Hyperlock — Cortina de Fricción",
    title_braindump: "Hyperlock — Brain Dump",
    title_onboarding: "Hyperlock — Guía de uso",
    tray_toggle_bubble: "Mostrar / Minimizar Focus Bubble",
    tray_configurator: "Configurar Hyperlock...",
    tray_whats_new: "¿Qué hay de nuevo?",
    tray_braindump: "Captura Rápida (Brain Dump)",
    tray_quit: "Salir y Restaurar Bloqueos",
    lock_l1_tip: "Suave · 10s + motivo",
    lock_l2_tip: "Firme · Reto manual",
    lock_l3_tip: "Bóveda · Solo permitidos",
    lock_l1_label: "Nivel 1 (Suave)",
    lock_l2_label: "Nivel 2 (Firme)",
    lock_l3_label: "Nivel 3 (Bóveda)",
    bubble_flow_infinity: "∞ Flow",
    bubble_break_btn: "Descanso",
    bubble_flow_btn: "+ Flow",
    bubble_start_tip: "Iniciar enfoque",
    bubble_extend_tip: "Añadir 5 min",
    bubble_stop_tip: "Terminar",
    bubble_skip_tip: "Saltar",
    bubble_pin_tip: "Fijar",
    bubble_unpin_tip: "Desfijar",
    bubble_settings_tip: "Ajustes",
    bubble_settings_update_tip: "Ajustes · Actualización disponible",
    bubble_settings_whats_new_tip: "Ajustes · Novedades de esta versión",
    bubble_strict_reset: "Descanso reiniciado",
    bubble_strict_reminder: "En descanso",
    bubble_flow_nudge_short: "¿Descanso?",
    cfg_header_title: "Configuración",
    tab_focus: "Enfoque",
    tab_blocks: "Bloqueos",
    tab_appearance: "Apariencia",
    tab_integrations: "Integraciones",
    tab_about: "Acerca de",
    badge_new: "Nuevo",
    sidebar_update_available: "Actualización disponible",
    sidebar_update_btn: "Actualizar",
    sidebar_view_release: "Ver release",
    sidebar_preparing: "Preparando instalador...",
    sidebar_install_now: "Instalar ahora",
    footer_reset: "Restablecer",
    footer_autosaved: "Guardado automático",
    sec_timeline: "Línea de tiempo",
    sec_end_of_focus: "Fin del enfoque y Flow",
    sec_breaks: "Descansos",
    sec_alerts_clock: "Avisos y reloj",
    sec_quick_capture: "Captura rápida",
    preset_pomodoro: "Pomodoro (25/5/15)",
    seg_focus: "Enfoque",
    seg_short_break: "Descanso corto",
    seg_long_break: "Descanso largo",
    seg_max_flow: "Flow máx.",
    lbl_end_of_focus: "Al terminar enfoque",
    end_ask: "Preguntar",
    end_break: "Descanso",
    end_flow: "Flow",
    lbl_proportional_break: "Descanso proporcional (Flowtime)",
    desc_proportional_break: "Escala el descanso según el tiempo total en enfoque + Flow",
    lbl_flow_nudge: "Aviso suave en Flow largo",
    desc_flow_nudge: "Muestra un aviso discreto para descansar tras un Flow prolongado",
    lbl_strict_break: "Descanso estricto",
    desc_strict_break: "Actúa si usas el mouse o teclado tras 15 s de descanso",
    lbl_strict_break_behavior: "Al detectar actividad",
    strict_reset_opt: "Reiniciar reloj",
    strict_reminder_opt: "Recordatorio suave",
    lbl_passive_reading: "Lectura pasiva en Auto-Flow",
    desc_passive_reading: "Mantiene el Flow si estás leyendo sin mover el mouse; pausa si bloqueas el PC",
    lbl_completion_sound: "Sonido al finalizar",
    lbl_completion_notif: "Notificación al finalizar",
    lbl_show_seconds: "Mostrar segundos",
    sec_blocks_vault: "Excepciones de Bóveda L3",
    sec_blocks_service: "Servicio del sistema",
    svc_title: "Servicio de bloqueo web (sin UAC)",
    svc_non_windows: "Solo requerido en Windows (este sistema usa privilegios nativos).",
    svc_active: "Activo · Bloqueo web instantáneo sin ventanas de administrador",
    svc_stopped: "Inactivo · Servicio instalado pero detenido",
    svc_not_installed: "No instalado · Actívalo una vez para evitar avisos UAC",
    svc_processing: "Procesando...",
    svc_uninstall: "Desinstalar",
    svc_enable: "Activar servicio",
    btn_block: "+ Bloquear",
    open_apps_searching: "Buscando...",
    open_apps_in_list: "En lista",
    btn_import: "Importar (.txt/.csv)",
    btn_export: "Exportar (.csv)",
    add_web: "Web",
    add_app: "App",
    add_web_placeholder: "youtube.com, x.com...",
    add_app_placeholder: "discord, steam...",
    rules_empty: "Sin entradas en esta lista.",
    kind_web_badge: "web",
    kind_app_badge: "app",
    blocks_title: "Reglas de bloqueo",
    blocks_subtitle: "Los bloqueos activos se combinan en todo momento.",
    btn_new_rule: "Nueva regla",
    rule_cards_empty: "No hay reglas de bloqueo configuradas.",
    allowlist_card_title: "Permitidos en Bóveda L3",
    allowlist_card_desc: "Sitios y apps permitidos aun en nivel L3.",
    allowlist_conflict_tooltip: "Este ítem coincide con un bloqueo explícito activo. Los bloqueos explícitos siempre tienen prioridad sobre Permitidos en Bóveda L3.",
    mode_focus_label: "Enfoque",
    mode_always_label: "Permanente",
    mode_detox_label: "Detox",
    mode_quota_label: "Cupo",
    mode_focus_desc: "Activo durante Pomodoro y Flow.",
    mode_always_desc: "Bloqueado de forma continua 24/7.",
    lock_badge_l1: "L1",
    lock_badge_l2: "L2",
    lock_badge_l3: "L3",
    quota_break_allowed: "Pases en descanso",
    quota_break_blocked: "Solo en reposo",
    btn_extend_detox_24h: "+24h",
    btn_cancel_l3_unlock: "Cancelar solicitud",
    detox_expired_badge: "Finalizado",
    rule_open_radar_btn: "Apps abiertas",
    editor_lbl_templates: "Categorías sugeridas",
    rule_categories_title: "Categorías",
    rule_categories_empty: "Sin categorías vinculadas.",
    rule_add_category_title: "Añadir categoría",
    rule_manual_targets_label: "Dominios y apps manuales",
    rule_manual_targets_empty: "Sin dominios ni apps manuales.",
    rule_exceptions_title: "Excepciones",
    rule_exceptions_helper: "Excluye sitios o apps puntuales de las categorías de esta regla.",
    rule_exceptions_empty: "Sin excepciones activas.",
    rule_exception_placeholder: "youtube.com, discord...",
    target_already_in_rule: "Ya está en esta regla.",
    target_added_notice: "Añadido.",
    target_restored_notice: "Quitado de excepciones; vuelve a estar bloqueado.",
    exception_already_excluded: "Ya está en excepciones.",
    exception_is_manual: "Es una entrada manual; quítala de la lista manual para desbloquearla.",
    rule_search_placeholder: "Buscar en esta regla...",
    rule_show_all: "Mostrar todos",
    rule_show_less: "Mostrar menos",
    editor_title_new: "Nueva regla de bloqueo",
    editor_title_edit: "Editar regla",
    editor_lbl_name: "Nombre",
    editor_name_placeholder: "Redes sociales, Juegos, Noticias...",
    editor_lbl_mode: "Modo",
    editor_lbl_lock_level: "Nivel de trinquete",
    editor_lbl_detox_hours: "Duración (horas)",
    editor_detox_1d: "24h",
    editor_detox_3d: "3d",
    editor_detox_7d: "7d",
    editor_detox_30d: "30d",
    editor_lbl_quota_source: "Origen del cupo",
    editor_quota_daily: "Cupo diario fijo",
    editor_quota_earned: "Ganado por Enfoque",
    editor_lbl_daily_mins: "Minutos / día",
    editor_lbl_pomodoros: "Pomodoros / premio",
    editor_lbl_reward_mins: "Minutos / premio",
    editor_lbl_daily_cap: "Tope diario (min)",
    editor_lbl_pass_mins: "Duración del pase (min)",
    editor_lbl_reset_hour: "Hora de reinicio (0-23)",
    editor_lbl_allow_breaks: "Permitir pases durante descansos",
    editor_lbl_focus_include_breaks: "Mantener bloqueo en descansos",
    editor_hint_focus_include_breaks: "El bloqueo continúa en descansos cortos y largos hasta volver a Idle",
    mode_focus_breaks_desc: "Activo durante Focus, Flow y descansos",
    editor_lbl_initial_domains: "Dominios iniciales (opcional)",
    editor_lbl_initial_apps: "Apps iniciales (opcional)",
    editor_btn_save: "Guardar",
    editor_btn_create: "Crear regla",
    editor_btn_cancel: "Cancelar",
    rule_err_empty_name: "Ingresa un nombre para la regla.",
    rule_err_detox_hours: "Horas de Detox inválidas (1–8760).",
    rule_err_quota_daily: "Minutos diarios inválidos (0–1440).",
    rule_err_quota_pomodoros: "Pomodoros inválidos (1–48).",
    rule_err_quota_reward: "Minutos por premio inválidos (1–480).",
    rule_err_quota_cap: "Tope diario inválido (1–1440).",
    rule_err_quota_pass: "Duración del pase inválida (1–720).",
    rule_err_quota_reset_hour: "Hora de reinicio inválida (0–23).",
    ratchet_l1_title: "Confirmar relajación (L1)",
    ratchet_l1_body: "Vas a reducir o quitar una protección activa en esta regla.",
    ratchet_l1_confirm: "Confirmar",
    ratchet_l2_title: "Trinquete L2 — Fricción consciente",
    ratchet_l2_phrase: "confirmo relajar bloqueo",
    ratchet_l2_placeholder: "Escribe la frase exacta sin pegar...",
    ratchet_l2_paste_blocked: "Pegar está deshabilitado aquí.",
    ratchet_l2_confirm: "Aplicar cambio",
    ratchet_l3_title: "Bóveda L3 — Período de enfriamiento",
    ratchet_l3_request_body: "Esta regla está protegida por L3. Relajarla o eliminarla requiere un enfriamiento obligatorio de 24 horas.",
    ratchet_l3_request_btn: "Solicitar desbloqueo (24h)",
    ratchet_l3_cancel_btn: "Cerrar",
    sec_lang_theme: "Idioma y tema",
    sec_window: "Ventana y posición",
    lbl_theme: "Tema",
    lbl_theme_mode: "Modo",
    theme_neutral: "Neutro",
    theme_system: "Sistema",
    theme_light: "Claro",
    theme_paper: "Papel",
    theme_nord: "Nord",
    theme_midnight: "Medianoche",
    theme_dark: "Oscuro",
    lbl_language: "Idioma",
    lang_system: "Sistema",
    lang_es: "Español",
    lang_en: "English",
    lbl_always_on_top: "Mantener siempre visible al iniciar",
    desc_always_on_top: "Activa Always on Top en el Focus Bubble desde que arranca la app",
    lbl_anchor_screen: "Anclaje en pantalla",
    anchor_short_tl: "Sup. izq.",
    anchor_short_tc: "Sup. centro",
    anchor_short_tr: "Sup. der.",
    anchor_short_bl: "Inf. izq.",
    anchor_short_bc: "Inf. centro",
    anchor_short_br: "Inf. der.",
    anchor_full_tl: "Superior izquierda",
    anchor_full_tc: "Superior centro",
    anchor_full_tr: "Superior derecha",
    anchor_full_bl: "Inferior izquierda",
    anchor_full_bc: "Inferior centro",
    anchor_full_br: "Inferior derecha",
    anchor_free_position: "Posición libre",
    lbl_magnetic_snap: "Ajuste magnético en bordes",
    desc_magnetic_snap: "Alinea la píldora automáticamente al acercarla a esquinas o bordes",
    lbl_transition_animations: "Animaciones de transición",
    desc_transition_animations: "Destellos suaves en la píldora al cambiar de estado",
    lbl_hotkey: "Atajo Brain Dump",
    hotkey_press: "Presiona teclas...",
    hotkey_capture: "Capturar atajo",
    hotkey_hide: "Ocultar",
    hotkey_edit: "Editar",
    hotkey_apply: "Aplicar",
    lbl_state_colors: "Color de estados",
    pal_standard: "Estándar",
    pal_standard_desc: "Azul Enfoque · Esmeralda Descanso · Violeta Flow",
    pal_heatmap: "Heatmap",
    pal_heatmap_desc: "Rojo Focus · Naranja Corto · Amarillo Largo · Verde Hiperfoco",
    pal_mono: "Monocromático",
    pal_mono_desc: "Escala neutra Zinc sin estímulos de color",
    pal_custom: "Personalizado",
    pal_custom_desc: "Define tus propios colores por estado",
    slot_focus: "Enfoque",
    slot_short_break: "Descanso",
    slot_long_break: "Hiperfoco",
    slot_flow: "Pausa",
    sec_integrations: "Integraciones",
    wh_title: "Webhooks salientes (HTTP POST)",
    wh_desc: "Envía eventos JSON asíncronos a Home Assistant, n8n, Zapier o tu API (timeout 3 s).",
    wh_url_lbl: "URL del endpoint",
    wh_url_placeholder: "https://hooks.example.com/hyperlock",
    wh_url_invalid: "La URL debe empezar por http:// o https://",
    wh_token_lbl: "Bearer Token (opcional)",
    wh_token_placeholder: "Token secreto para Authorization: Bearer ...",
    wh_events_lbl: "Eventos a emitir",
    wh_test_btn: "Enviar evento de prueba",
    wh_testing_btn: "Enviando...",
    wh_test_ok: "Evento de prueba recibido correctamente (2xx).",
    wh_future_note: "Arquitectura de eventos desacoplada lista para futuros transportes (MQTT / API local).",
    ev_focus_started: "Inicio de enfoque",
    ev_flow_entered: "Entrada a Hiperfoco (Flow)",
    ev_break_started: "Inicio de descanso",
    ev_strict_break_reset: "Reinicio de descanso estricto",
    ev_session_completed: "Bloque / descanso completado",
    ev_session_stopped: "Sesión detenida",
    ev_brain_dump_saved: "Nota guardada (Brain Dump)",
    mqtt_title: "MQTT (Home Assistant / IoT)",
    mqtt_desc: "Publica eventos/estado y recibe comandos bidireccionales mediante Home Assistant Auto-Discovery.",
    mqtt_host_lbl: "Host del broker",
    mqtt_port_lbl: "Puerto",
    mqtt_tls_lbl: "Usar TLS",
    mqtt_user_lbl: "Usuario (opcional)",
    mqtt_pass_lbl: "Contraseña (opcional)",
    mqtt_base_topic_lbl: "Tópico base",
    mqtt_discovery_lbl: "Prefijo Auto-Discovery",
    mqtt_device_id_lbl: "ID del dispositivo",
    mqtt_state_connected: "Conectado",
    mqtt_state_connecting: "Conectando…",
    mqtt_state_disconnected: "Desconectado",
    mqtt_test_btn: "Probar conexión",
    mqtt_testing_btn: "Probando…",
    mqtt_test_ok: "Conexión MQTT verificada",
    mqtt_host_invalid: "Ingresa un host válido para el broker MQTT",
    sec_about: "Aplicación",
    sec_about_updates: "Guía y actualizaciones",
    sec_about_support: "Soporte y archivos",
    about_subtitle: "Rust nativo (Iced + wgpu) · Configurator & Tray residentes.",
    upd_title: "Actualizaciones",
    upd_idle: "Comprueba nuevos lanzamientos en GitHub Releases.",
    upd_checking: "Consultando GitHub Releases...",
    upd_unavailable: "Sin lanzamientos públicos accesibles en este momento.",
    upd_auto_desc: "Comprobación automática en GitHub Releases al iniciar y cada 4 h.",
    upd_checking_btn: "Verificando...",
    upd_downloading_btn: "Descargando...",
    upd_download_install: "Descargar e instalar",
    upd_open_file: "Abrir archivo",
    upd_check_btn: "Buscar actualizaciones",
    upd_downloads_dir: "Descargas",
    fb_title: "Feedback y diagnóstico",
    fb_desc: "Envía sugerencias o reporta un error con tu entorno y registro técnico (sin sitios bloqueados ni notas privadas).",
    fb_report_btn: "Reportar fallo / Feedback",
    fb_copy_btn: "Copiar diagnóstico",
    paths_title: "Archivos locales",
    path_config: "Configuración (config.toml)",
    path_data: "Datos (hyperlock.db)",
    path_logs: "Logs (hyperlock.log)",
    fric_default_intent: "Sesión de enfoque profundo",
    fric_l1_wait: "Pausa consciente · ",
    fric_l1_ready: "Tiempo cumplido. Escribe tu motivo concreto:",
    fric_l1_placeholder: "¿Para qué necesitas abrir esto?",
    fric_l2_paste_blocked: "Pegado bloqueado: escribe manualmente los 40 caracteres.",
    fric_l2_prompt: "Escribe exactamente la secuencia de 40 caracteres:",
    fric_l2_ok: "Secuencia correcta (40/40). Ya puedes continuar.",
    fric_l2_placeholder: "Escribe el reto aquí...",
    fric_l3_vault: "Modo Bóveda activo (Allowlist estricta).",
    fric_l3_wait: "Salida de emergencia disponible en ",
    fric_l3_ready: "Espera completada. Salida de emergencia habilitada.",
    fric_continue: "Continuar",
    fric_back_to_focus: "Volver al Enfoque",
    bd_placeholder: "Captura rápida → ~/Hyperlock/brain-dump.md",
    bd_save: "Guardar",
    banner_pomodoro_reset: "Tiempos restablecidos a Pomodoro (25/5/15)",
    banner_defaults_reset: "Valores por defecto restablecidos",
    banner_hotkey_saved: "Atajo actualizado",
    banner_hotkey_invalid: "Atajo inválido",
    banner_copied_diag: "Diagnóstico copiado al portapapeles",
    banner_orphaned_hosts: "Bloqueo web previo restaurado tras cierre inesperado",
    banner_installer_opened: "Instalador abierto",
    banner_update_downloaded: "Actualización descargada",
    banner_update_download_err: "No se pudo descargar la actualización",
    banner_svc_active: "Servicio web activado (sin UAC)",
    banner_svc_removed: "Servicio web desinstalado",
    banner_svc_uac_hint: "Activa el servicio web en Configuración → Bloqueos para evitar UAC",
    banner_brain_dump_saved: "Nota guardada en brain-dump.md",
    banner_rules_exported: "Lista exportada correctamente",
    banner_import_empty: "No se encontraron reglas válidas en el archivo",
    notif_focus_done_title: "Bloque de enfoque completado",
    notif_break_done_title: "Descanso terminado",
    notif_break_done_body: "Listo para tu siguiente bloque de enfoque.",
    notif_cb_title: "Límite de Flow alcanzado",
    notif_cb_body: "Circuit Breaker activado. Es momento de descansar.",
    friction_stop_target: "Detener sesión",
    wn_view_btn: "Ver novedades ↗",
    wn_dismiss_tip: "Descartar",
    about_help_title: "Guía y novedades",
    about_help_desc: "Consulta qué cambió en esta versión o repasa el funcionamiento de Hyperlock.",
    about_whats_new_btn: "¿Qué hay de nuevo?",
    about_replay_guide_btn: "Repetir guía de uso",
    onb_header_title: "Guía rápida",
    onb_skip: "Saltar",
    onb_back: "Atrás",
    onb_next: "Siguiente",
    onb_finish_first_run: "Ir a la píldora",
    onb_finish_replay: "Listo",
    onb_s1_title: "El ciclo de enfoque",
    onb_s1_subtitle: "Cuatro estados encadenados que protegen tu concentración sin cortar tu hiperfoco.",
    onb_s1_pomodoro: "Pomodoro",
    onb_s1_flow: "Flow",
    onb_s1_short_break: "Pausa corta",
    onb_s1_long_break: "Pausa larga",
    onb_s1_tag_pomodoro: "Sin pausa",
    onb_s1_tag_flow: "Sin cortes",
    onb_s1_tag_short_break: "Entre bloques",
    onb_s1_tag_long_break: "Tras 4 bloques",
    onb_s1_desc_pomodoro: "Bloque con cuenta regresiva. No incluye botón de pausa a propósito para evitar cortes impulsivos.",
    onb_s1_desc_flow: "Al terminar el Pomodoro no te interrumpe: extiende en Flow silenciosamente mientras sigas en hiperfoco.",
    onb_s1_desc_short_break: "Libera los bloqueos de enfoque por unos minutos para descansar la vista entre bloques.",
    onb_s1_desc_long_break: "Pausa extendida automática tras completar 4 bloques de enfoque para recargar energía.",
    onb_s1_no_pause_note: "Selecciona cualquier fase para ver cómo cambia el acento y el avance del ciclo.",
    onb_s2_title: "Anatomía de la píldora",
    onb_s2_subtitle: "Siempre 320 × 52 px, flotante junto a la bandeja y sin saltos de diseño.",
    onb_s2_c1_title: "Izquierda · Estado",
    onb_s2_c1_desc: "Elige Suave, Firme o Bóveda en reposo; en sesión muestra la fase activa.",
    onb_s2_c2_title: "Centro · Reloj",
    onb_s2_c2_desc: "Clic alterna MM:SS; rueda ajusta minutos. La barra inferior marca el avance.",
    onb_s2_c3_title: "Derecha · Sesión",
    onb_s2_c3_desc: "Inicia el bloque, extiende a Flow (+5m / + Flow) o detiene / salta descansos.",
    onb_s2_c4_title: "Accesos y Captura",
    onb_s2_c4_prefix: "Pin, Ajustes y bandeja. Captura:",
    onb_s3_title: "¿Qué te distrae al trabajar?",
    onb_s3_subtitle: "Opcional. Puedes usar Hyperlock solo como temporizador y activar bloqueos cuando quieras.",
    onb_s3_lvl_soft: "Suave",
    onb_s3_lvl_soft_hint: "10s + motivo",
    onb_s3_lvl_firm: "Firme",
    onb_s3_lvl_firm_hint: "reto manual",
    onb_s3_lvl_vault: "Bóveda",
    onb_s3_lvl_vault_hint: "solo permitidos",
    onb_s3_cat_social: "Redes",
    onb_s3_cat_social_sub: "X, Instagram, TikTok, Reddit",
    onb_s3_cat_streaming: "Video",
    onb_s3_cat_streaming_sub: "YouTube, Twitch, Netflix",
    onb_s3_cat_gaming: "Juegos",
    onb_s3_cat_gaming_sub: "Steam, Epic, Roblox, wikis",
    onb_s3_cat_news: "Noticias",
    onb_s3_cat_news_sub: "Prensa, agregadores, deportes",
    onb_s3_btn_timer_only: "Usar solo el temporizador",
    onb_s3_hosts_notice: "Las apps de escritorio se bloquean de inmediato. Para sitios web, activa el helper local desde Bloqueos cuando estés listo.",
    onb_s4_title: "Dónde encontrar todo",
    onb_s4_subtitle: "Ajusta todo lo demás desde Configuración, usando el engrane o la bandeja.",
    onb_s4_b1_title: "Enfoque y Audio",
    onb_s4_b1_desc: "Duraciones, fin de enfoque, sonido y atajo de captura rápida.",
    onb_s4_b2_title: "Bloqueos y Reglas",
    onb_s4_b2_desc: "Listas propias, niveles Suave / Firme / Bóveda y modos Siempre, Detox o Cupo.",
    onb_s4_b3_title: "Personalización y Avanzado",
    onb_s4_b3_desc: "Temas, posición de la píldora, Webhooks y MQTT (Home Assistant).",
    onb_s4_replay_hint: "Puedes repetir esta guía cuando quieras en Configuración → Acerca de.",
};

static STRINGS_EN: Strings = Strings {
    title_bubble: "Hyperlock — Focus Bubble",
    title_config: "Hyperlock — Settings",
    title_friction: "Hyperlock — Friction Curtain",
    title_braindump: "Hyperlock — Brain Dump",
    title_onboarding: "Hyperlock — Quick Guide",
    tray_toggle_bubble: "Show / Hide Focus Bubble",
    tray_configurator: "Configure Hyperlock...",
    tray_whats_new: "What's new?",
    tray_braindump: "Quick Capture (Brain Dump)",
    tray_quit: "Quit and Restore Blocks",
    lock_l1_tip: "Soft · 10s + reason",
    lock_l2_tip: "Firm · Manual challenge",
    lock_l3_tip: "Vault · Allowlist only",
    lock_l1_label: "Level 1 (Soft)",
    lock_l2_label: "Level 2 (Firm)",
    lock_l3_label: "Level 3 (Vault)",
    bubble_flow_infinity: "∞ Flow",
    bubble_break_btn: "Break",
    bubble_flow_btn: "+ Flow",
    bubble_start_tip: "Start focus",
    bubble_extend_tip: "Add 5 min",
    bubble_stop_tip: "End",
    bubble_skip_tip: "Skip",
    bubble_pin_tip: "Pin",
    bubble_unpin_tip: "Unpin",
    bubble_settings_tip: "Settings",
    bubble_settings_update_tip: "Settings · Update available",
    bubble_settings_whats_new_tip: "Settings · What's new in this version",
    bubble_strict_reset: "Break reset",
    bubble_strict_reminder: "On break",
    bubble_flow_nudge_short: "Break?",
    cfg_header_title: "Settings",
    tab_focus: "Focus",
    tab_blocks: "Blocking",
    tab_appearance: "Appearance",
    tab_integrations: "Integrations",
    tab_about: "About",
    badge_new: "New",
    sidebar_update_available: "Update available",
    sidebar_update_btn: "Update",
    sidebar_view_release: "View release",
    sidebar_preparing: "Preparing installer...",
    sidebar_install_now: "Install now",
    footer_reset: "Reset defaults",
    footer_autosaved: "Auto-saved",
    sec_timeline: "Timeline",
    sec_end_of_focus: "End of focus & Flow",
    sec_breaks: "Breaks",
    sec_alerts_clock: "Alerts & clock",
    sec_quick_capture: "Quick capture",
    preset_pomodoro: "Pomodoro (25/5/15)",
    seg_focus: "Focus",
    seg_short_break: "Short break",
    seg_long_break: "Long break",
    seg_max_flow: "Max Flow",
    lbl_end_of_focus: "When focus ends",
    end_ask: "Ask",
    end_break: "Break",
    end_flow: "Flow",
    lbl_proportional_break: "Proportional break (Flowtime)",
    desc_proportional_break: "Scales breaks proportionally to total Focus + Flow time",
    lbl_flow_nudge: "Soft nudge in extended Flow",
    desc_flow_nudge: "Shows a gentle inline break prompt after long Flow stretches",
    lbl_strict_break: "Strict break mode",
    desc_strict_break: "Handles mouse or keyboard activity past 15 s during break",
    lbl_strict_break_behavior: "When activity is detected",
    strict_reset_opt: "Reset timer",
    strict_reminder_opt: "Gentle reminder",
    lbl_passive_reading: "Passive reading in Auto-Flow",
    desc_passive_reading: "Keeps Flow running while reading without input; pauses when PC locks",
    lbl_completion_sound: "Completion sound",
    lbl_completion_notif: "Completion notification",
    lbl_show_seconds: "Show seconds",
    sec_blocks_vault: "L3 Vault exceptions",
    sec_blocks_service: "System service",
    svc_title: "Web blocking service (UAC-free)",
    svc_non_windows: "Only required on Windows (this OS uses native privilege elevation).",
    svc_active: "Active · Instant web blocking without admin prompts",
    svc_stopped: "Inactive · Service installed but stopped",
    svc_not_installed: "Not installed · Enable once to avoid UAC prompts",
    svc_processing: "Working...",
    svc_uninstall: "Uninstall",
    svc_enable: "Enable service",
    btn_block: "+ Block",
    open_apps_searching: "Scanning...",
    open_apps_in_list: "Listed",
    btn_import: "Import (.txt/.csv)",
    btn_export: "Export (.csv)",
    add_web: "Web",
    add_app: "App",
    add_web_placeholder: "youtube.com, x.com...",
    add_app_placeholder: "discord, steam...",
    rules_empty: "No entries in this list.",
    kind_web_badge: "web",
    kind_app_badge: "app",
    blocks_title: "Blocking rules",
    blocks_subtitle: "Active blocks are combined at all times.",
    btn_new_rule: "New rule",
    rule_cards_empty: "No blocking rules configured.",
    allowlist_card_title: "L3 Vault allowlist",
    allowlist_card_desc: "Sites & apps allowed even under L3 vault.",
    allowlist_conflict_tooltip: "This item matches an active explicit block. Explicit blocks always take precedence over L3 Vault Allowlist.",
    mode_focus_label: "Focus",
    mode_always_label: "Permanent",
    mode_detox_label: "Detox",
    mode_quota_label: "Quota",
    mode_focus_desc: "Active during Pomodoro and Flow.",
    mode_always_desc: "Blocked continuously 24/7.",
    lock_badge_l1: "L1",
    lock_badge_l2: "L2",
    lock_badge_l3: "L3",
    quota_break_allowed: "Passes in breaks",
    quota_break_blocked: "Idle only",
    btn_extend_detox_24h: "+24h",
    btn_cancel_l3_unlock: "Cancel request",
    detox_expired_badge: "Finished",
    rule_open_radar_btn: "Open apps",
    editor_lbl_templates: "Category templates",
    rule_categories_title: "Categories",
    rule_categories_empty: "No linked categories.",
    rule_add_category_title: "Add category",
    rule_manual_targets_label: "Manual domains & apps",
    rule_manual_targets_empty: "No manual domains or apps.",
    rule_exceptions_title: "Exceptions",
    rule_exceptions_helper: "Exclude specific sites or apps from this rule's categories.",
    rule_exceptions_empty: "No active exceptions.",
    rule_exception_placeholder: "youtube.com, discord...",
    target_already_in_rule: "Already in this rule.",
    target_added_notice: "Added.",
    target_restored_notice: "Removed from exceptions; blocked again.",
    exception_already_excluded: "Already in exceptions.",
    exception_is_manual: "This is a manual entry; remove it from the manual list to unblock it.",
    rule_search_placeholder: "Search in this rule...",
    rule_show_all: "Show all",
    rule_show_less: "Show less",
    editor_title_new: "New blocking rule",
    editor_title_edit: "Edit rule",
    editor_lbl_name: "Name",
    editor_name_placeholder: "Social media, Games, News...",
    editor_lbl_mode: "Mode",
    editor_lbl_lock_level: "Lock level",
    editor_lbl_detox_hours: "Duration (hours)",
    editor_detox_1d: "24h",
    editor_detox_3d: "3d",
    editor_detox_7d: "7d",
    editor_detox_30d: "30d",
    editor_lbl_quota_source: "Quota source",
    editor_quota_daily: "Daily fixed quota",
    editor_quota_earned: "Earned by Focus",
    editor_lbl_daily_mins: "Minutes / day",
    editor_lbl_pomodoros: "Pomodoros / reward",
    editor_lbl_reward_mins: "Minutes / reward",
    editor_lbl_daily_cap: "Daily cap (min)",
    editor_lbl_pass_mins: "Pass duration (min)",
    editor_lbl_reset_hour: "Reset hour (0-23)",
    editor_lbl_allow_breaks: "Allow passes during breaks",
    editor_lbl_focus_include_breaks: "Keep blocking during breaks",
    editor_hint_focus_include_breaks: "Blocking stays active during short and long breaks until returning to Idle",
    mode_focus_breaks_desc: "Active during Focus, Flow, and breaks",
    editor_lbl_initial_domains: "Initial domains (optional)",
    editor_lbl_initial_apps: "Initial apps (optional)",
    editor_btn_save: "Save",
    editor_btn_create: "Create rule",
    editor_btn_cancel: "Cancel",
    rule_err_empty_name: "Enter a rule name.",
    rule_err_detox_hours: "Invalid Detox hours (1–8760).",
    rule_err_quota_daily: "Invalid daily minutes (0–1440).",
    rule_err_quota_pomodoros: "Invalid pomodoros count (1–48).",
    rule_err_quota_reward: "Invalid reward minutes (1–480).",
    rule_err_quota_cap: "Invalid daily cap (1–1440).",
    rule_err_quota_pass: "Invalid pass duration (1–720).",
    rule_err_quota_reset_hour: "Invalid reset hour (0–23).",
    ratchet_l1_title: "Confirm weakening (L1)",
    ratchet_l1_body: "You are about to reduce or remove an active protection on this rule.",
    ratchet_l1_confirm: "Confirm",
    ratchet_l2_title: "L2 Ratchet — Conscious friction",
    ratchet_l2_phrase: "confirm weaken lock",
    ratchet_l2_placeholder: "Type the exact phrase without pasting...",
    ratchet_l2_paste_blocked: "Pasting is disabled here.",
    ratchet_l2_confirm: "Apply change",
    ratchet_l3_title: "L3 Vault — Cooldown period",
    ratchet_l3_request_body: "This rule is locked with L3. Weakening or deleting it requires a mandatory 24-hour cooldown.",
    ratchet_l3_request_btn: "Request unlock (24h)",
    ratchet_l3_cancel_btn: "Close",
    sec_lang_theme: "Language & theme",
    sec_window: "Window & position",
    lbl_theme: "Theme",
    lbl_theme_mode: "Mode",
    theme_neutral: "Neutral",
    theme_system: "System",
    theme_light: "Light",
    theme_paper: "Paper",
    theme_nord: "Nord",
    theme_midnight: "Midnight",
    theme_dark: "Dark",
    lbl_language: "Language",
    lang_system: "System",
    lang_es: "Español",
    lang_en: "English",
    lbl_always_on_top: "Always on top at startup",
    desc_always_on_top: "Keep the Focus Bubble pinned on top whenever the app launches",
    lbl_anchor_screen: "Screen anchor",
    anchor_short_tl: "Top left",
    anchor_short_tc: "Top center",
    anchor_short_tr: "Top right",
    anchor_short_bl: "Bottom left",
    anchor_short_bc: "Bot. center",
    anchor_short_br: "Bot. right",
    anchor_full_tl: "Top left",
    anchor_full_tc: "Top center",
    anchor_full_tr: "Top right",
    anchor_full_bl: "Bottom left",
    anchor_full_bc: "Bottom center",
    anchor_full_br: "Bottom right",
    anchor_free_position: "Free position",
    lbl_magnetic_snap: "Magnetic edge snap",
    desc_magnetic_snap: "Automatically snaps the pill near screen corners or edges",
    lbl_transition_animations: "Transition animations",
    desc_transition_animations: "Soft glow flashes on the pill when states change",
    lbl_hotkey: "Brain Dump shortcut",
    hotkey_press: "Press keys...",
    hotkey_capture: "Capture shortcut",
    hotkey_hide: "Hide",
    hotkey_edit: "Edit",
    hotkey_apply: "Apply",
    lbl_state_colors: "State colors",
    pal_standard: "Standard",
    pal_standard_desc: "Blue Focus · Emerald Break · Violet Flow",
    pal_heatmap: "Heatmap",
    pal_heatmap_desc: "Red Focus · Orange Short · Yellow Long · Green Hyperfocus",
    pal_mono: "Monochrome",
    pal_mono_desc: "Neutral Zinc scale without color distractions",
    pal_custom: "Custom",
    pal_custom_desc: "Define your own hex colors per state",
    slot_focus: "Focus",
    slot_short_break: "Break",
    slot_long_break: "Hyperfocus",
    slot_flow: "Paused",
    sec_integrations: "Integrations",
    wh_title: "Outgoing Webhooks (HTTP POST)",
    wh_desc: "Send async JSON event payloads to Home Assistant, n8n, Zapier, or your API (3s timeout).",
    wh_url_lbl: "Endpoint URL",
    wh_url_placeholder: "https://hooks.example.com/hyperlock",
    wh_url_invalid: "URL must start with http:// or https://",
    wh_token_lbl: "Bearer Token (optional)",
    wh_token_placeholder: "Secret token for Authorization: Bearer ...",
    wh_events_lbl: "Events to dispatch",
    wh_test_btn: "Send test event",
    wh_testing_btn: "Sending...",
    wh_test_ok: "Test event delivered successfully (2xx).",
    wh_future_note: "Decoupled event architecture ready for future transports (MQTT / Local API).",
    ev_focus_started: "Focus started",
    ev_flow_entered: "Flow entered",
    ev_break_started: "Break started",
    ev_strict_break_reset: "Strict break reset",
    ev_session_completed: "Focus / break completed",
    ev_session_stopped: "Session stopped",
    ev_brain_dump_saved: "Note saved (Brain Dump)",
    mqtt_title: "MQTT (Home Assistant / IoT)",
    mqtt_desc: "Publish events/state and receive bidirectional commands with Home Assistant Auto-Discovery.",
    mqtt_host_lbl: "Broker host",
    mqtt_port_lbl: "Port",
    mqtt_tls_lbl: "Use TLS",
    mqtt_user_lbl: "Username (optional)",
    mqtt_pass_lbl: "Password (optional)",
    mqtt_base_topic_lbl: "Base topic",
    mqtt_discovery_lbl: "Auto-Discovery prefix",
    mqtt_device_id_lbl: "Device ID",
    mqtt_state_connected: "Connected",
    mqtt_state_connecting: "Connecting…",
    mqtt_state_disconnected: "Disconnected",
    mqtt_test_btn: "Test connection",
    mqtt_testing_btn: "Testing…",
    mqtt_test_ok: "MQTT connection verified",
    mqtt_host_invalid: "Enter a valid MQTT broker host",
    sec_about: "Application",
    sec_about_updates: "Guide & updates",
    sec_about_support: "Support & files",
    about_subtitle: "Native Rust (Iced + wgpu) · Resident Configurator & Tray.",
    upd_title: "Updates",
    upd_idle: "Check for new releases on GitHub Releases.",
    upd_checking: "Checking GitHub Releases...",
    upd_unavailable: "No accessible public releases right now.",
    upd_auto_desc: "Automatic GitHub Releases check at startup and every 4 h.",
    upd_checking_btn: "Checking...",
    upd_downloading_btn: "Downloading...",
    upd_download_install: "Download & install",
    upd_open_file: "Open file",
    upd_check_btn: "Check for updates",
    upd_downloads_dir: "Downloads",
    fb_title: "Feedback & diagnostics",
    fb_desc: "Send suggestions or report a bug with your environment and recent log (never includes blocked sites or private notes).",
    fb_report_btn: "Report bug / Feedback",
    fb_copy_btn: "Copy diagnostics",
    paths_title: "Local files",
    path_config: "Config (config.toml)",
    path_data: "Data (hyperlock.db)",
    path_logs: "Logs (hyperlock.log)",
    fric_default_intent: "Deep focus session",
    fric_l1_wait: "Mindful pause · ",
    fric_l1_ready: "Wait complete. Enter your specific reason:",
    fric_l1_placeholder: "Why do you need to open this?",
    fric_l2_paste_blocked: "Paste blocked: type the 40 characters manually.",
    fric_l2_prompt: "Type the exact 40-character sequence:",
    fric_l2_ok: "Sequence matched (40/40). You may continue.",
    fric_l2_placeholder: "Type the challenge here...",
    fric_l3_vault: "Vault Mode active (strict Allowlist).",
    fric_l3_wait: "Emergency exit available in ",
    fric_l3_ready: "Wait complete. Emergency exit unlocked.",
    fric_continue: "Continue",
    fric_back_to_focus: "Back to Focus",
    bd_placeholder: "Quick capture → ~/Hyperlock/brain-dump.md",
    bd_save: "Save",
    banner_pomodoro_reset: "Durations reset to Pomodoro (25/5/15)",
    banner_defaults_reset: "Default settings restored",
    banner_hotkey_saved: "Shortcut updated",
    banner_hotkey_invalid: "Invalid shortcut",
    banner_copied_diag: "Diagnostics copied to clipboard",
    banner_orphaned_hosts: "Previous web block restored after unexpected shutdown",
    banner_installer_opened: "Installer opened",
    banner_update_downloaded: "Update downloaded",
    banner_update_download_err: "Failed to download update",
    banner_svc_active: "Web service enabled (UAC-free)",
    banner_svc_removed: "Web service uninstalled",
    banner_svc_uac_hint: "Enable the web service in Settings → Blocking to avoid UAC prompts",
    banner_brain_dump_saved: "Note saved to brain-dump.md",
    banner_rules_exported: "List exported successfully",
    banner_import_empty: "No valid rules found in file",
    notif_focus_done_title: "Focus block completed",
    notif_break_done_title: "Break finished",
    notif_break_done_body: "Ready for your next focus block.",
    notif_cb_title: "Flow limit reached",
    notif_cb_body: "Circuit Breaker triggered. Time to take a break.",
    friction_stop_target: "End session",
    wn_view_btn: "What's new ↗",
    wn_dismiss_tip: "Dismiss",
    about_help_title: "Guide & release notes",
    about_help_desc: "Check what changed in this release or replay the interactive Hyperlock tour.",
    about_whats_new_btn: "What's new?",
    about_replay_guide_btn: "Replay user guide",
    onb_header_title: "Quick guide",
    onb_skip: "Skip",
    onb_back: "Back",
    onb_next: "Next",
    onb_finish_first_run: "Go to pill",
    onb_finish_replay: "Done",
    onb_s1_title: "The focus cycle",
    onb_s1_subtitle: "Four chained states that protect your focus without cutting off hyperfocus.",
    onb_s1_pomodoro: "Pomodoro",
    onb_s1_flow: "Flow",
    onb_s1_short_break: "Short break",
    onb_s1_long_break: "Long break",
    onb_s1_tag_pomodoro: "No pause",
    onb_s1_tag_flow: "Uninterrupted",
    onb_s1_tag_short_break: "Between blocks",
    onb_s1_tag_long_break: "After 4 blocks",
    onb_s1_desc_pomodoro: "Timed deep-work block. Intentionally has no pause button to prevent impulsive exits.",
    onb_s1_desc_flow: "Never interrupts when Pomodoro ends: silently extend in Flow while you stay in hyperfocus.",
    onb_s1_desc_short_break: "Releases focus blocks for a few minutes so you can rest your eyes between blocks.",
    onb_s1_desc_long_break: "Automatic extended break after 4 focus blocks to recharge properly.",
    onb_s1_no_pause_note: "Select any phase to preview how the cycle accent and progress transition.",
    onb_s2_title: "Anatomy of the pill",
    onb_s2_subtitle: "Always 320 × 52 px, floating near the tray with zero layout jumps.",
    onb_s2_c1_title: "Left · Status",
    onb_s2_c1_desc: "Pick Soft, Firm, or Vault when idle; shows the active phase during focus.",
    onb_s2_c2_title: "Center · Timer",
    onb_s2_c2_desc: "Click toggles MM:SS; scroll adjusts minutes. The bottom bar tracks progress.",
    onb_s2_c3_title: "Right · Session",
    onb_s2_c3_desc: "Start a block, extend to Flow (+5m / + Flow), or stop / skip breaks.",
    onb_s2_c4_title: "Shortcuts & Capture",
    onb_s2_c4_prefix: "Pin, Settings & tray. Quick capture:",
    onb_s3_title: "What distracts you while working?",
    onb_s3_subtitle: "Optional. You can use Hyperlock just as a timer and enable blocking whenever you want.",
    onb_s3_lvl_soft: "Soft",
    onb_s3_lvl_soft_hint: "10s + reason",
    onb_s3_lvl_firm: "Firm",
    onb_s3_lvl_firm_hint: "manual typing",
    onb_s3_lvl_vault: "Vault",
    onb_s3_lvl_vault_hint: "allowlist only",
    onb_s3_cat_social: "Social",
    onb_s3_cat_social_sub: "X, Instagram, TikTok, Reddit",
    onb_s3_cat_streaming: "Video",
    onb_s3_cat_streaming_sub: "YouTube, Twitch, Netflix",
    onb_s3_cat_gaming: "Gaming",
    onb_s3_cat_gaming_sub: "Steam, Epic, Roblox, wikis",
    onb_s3_cat_news: "News",
    onb_s3_cat_news_sub: "Press, aggregators, sports",
    onb_s3_btn_timer_only: "Use timer only",
    onb_s3_hosts_notice: "Desktop apps block immediately. For websites, enable the local helper from Blocking whenever you're ready.",
    onb_s4_title: "Where to find everything",
    onb_s4_subtitle: "Fine-tune everything else in Settings via the gear icon or System Tray.",
    onb_s4_b1_title: "Focus & Audio",
    onb_s4_b1_desc: "Durations, end-of-focus behavior, sound, and quick capture shortcut.",
    onb_s4_b2_title: "Blocking & Rules",
    onb_s4_b2_desc: "Custom lists, Soft / Firm / Vault levels, and Always, Detox, or Quota modes.",
    onb_s4_b3_title: "Customization & Advanced",
    onb_s4_b3_desc: "Themes, pill placement, Webhooks, and MQTT (Home Assistant).",
    onb_s4_replay_hint: "You can replay this guide anytime in Settings → About.",
};

pub fn lock_level_label(lang: Lang, level: hyperlock_core::LockLevel) -> &'static str {
    let s = strings(lang);
    match level {
        hyperlock_core::LockLevel::Level1 => s.lock_l1_label,
        hyperlock_core::LockLevel::Level2 => s.lock_l2_label,
        hyperlock_core::LockLevel::Level3 => s.lock_l3_label,
    }
}

pub fn event_label(lang: Lang, ev: hyperlock_core::HyperlockEvent) -> &'static str {
    let s = strings(lang);
    match ev {
        hyperlock_core::HyperlockEvent::FocusStarted => s.ev_focus_started,
        hyperlock_core::HyperlockEvent::FlowEntered => s.ev_flow_entered,
        hyperlock_core::HyperlockEvent::BreakStarted => s.ev_break_started,
        hyperlock_core::HyperlockEvent::StrictBreakReset => s.ev_strict_break_reset,
        hyperlock_core::HyperlockEvent::SessionCompleted => s.ev_session_completed,
        hyperlock_core::HyperlockEvent::SessionStopped => s.ev_session_stopped,
        hyperlock_core::HyperlockEvent::BrainDumpSaved => s.ev_brain_dump_saved,
    }
}

pub fn fmt_proportional_preview(lang: Lang, focus_mins: u64, break_mins: u64) -> String {
    match lang {
        Lang::Es => format!("{focus_mins}m enfoque → {break_mins}m descanso"),
        Lang::En => format!("{focus_mins}m focus → {break_mins}m break"),
    }
}

pub fn fmt_fr_intercept(lang: Lang, target: &str) -> String {
    match lang {
        Lang::Es => format!("Intercepción: {target}"),
        Lang::En => format!("Intercepted: {target}"),
    }
}

pub fn fmt_fr_l2_mismatch(
    lang: Lang,
    typed_len: usize,
    pos: usize,
    expected: char,
    typed: char,
) -> String {
    match lang {
        Lang::Es => format!(
            "{typed_len}/40 · No coincide en #{}: esperado '{expected}', escribiste '{typed}'",
            pos + 1
        ),
        Lang::En => format!(
            "{typed_len}/40 · Mismatch at #{}: expected '{expected}', got '{typed}'",
            pos + 1
        ),
    }
}

pub fn fmt_about_up_to_date(lang: Lang, version: &str) -> String {
    match lang {
        Lang::Es => format!("Estás al día con la versión v{version}."),
        Lang::En => format!("You're up to date on v{version}."),
    }
}

pub fn fmt_about_available(lang: Lang, tag: &str) -> String {
    match lang {
        Lang::Es => format!("Nueva versión disponible: {tag}"),
        Lang::En => format!("New version available: {tag}"),
    }
}

pub fn fmt_sidebar_version(lang: Lang, tag: &str) -> String {
    match lang {
        Lang::Es => format!("Versión {tag}"),
        Lang::En => format!("Version {tag}"),
    }
}

pub fn fmt_sidebar_downloading(lang: Lang, tag: &str) -> String {
    match lang {
        Lang::Es => format!("Descargando {tag}"),
        Lang::En => format!("Downloading {tag}"),
    }
}

pub fn fmt_sidebar_ready(lang: Lang, tag: &str) -> String {
    match lang {
        Lang::Es => format!("{tag} lista"),
        Lang::En => format!("{tag} ready"),
    }
}

pub fn fmt_about_downloading(lang: Lang, tag: &str) -> String {
    match lang {
        Lang::Es => format!("Descargando {tag}..."),
        Lang::En => format!("Downloading {tag}..."),
    }
}

pub fn fmt_about_downloaded_in(lang: Lang, dir: &str) -> String {
    match lang {
        Lang::Es => format!("Descargado en {dir}"),
        Lang::En => format!("Downloaded to {dir}"),
    }
}

pub fn fmt_about_install_tag(lang: Lang, tag: &str) -> String {
    match lang {
        Lang::Es => format!("Instalar {tag}"),
        Lang::En => format!("Install {tag}"),
    }
}

pub fn fmt_focus_done_body(
    lang: Lang,
    action: hyperlock_config::EndOfFocusAction,
    mins: u64,
) -> String {
    match lang {
        Lang::Es => match action {
            hyperlock_config::EndOfFocusAction::AskInPill => {
                format!("Elige en la píldora: descanso de {mins} min o continuar en Flow.")
            }
            hyperlock_config::EndOfFocusAction::AutoBreak => {
                format!("Iniciando descanso de {mins} min. Bloqueos liberados.")
            }
            hyperlock_config::EndOfFocusAction::AutoFlow => {
                "Extensión automática a Hiperfoco (Flow) iniciada.".to_string()
            }
        },
        Lang::En => match action {
            hyperlock_config::EndOfFocusAction::AskInPill => {
                format!("Choose in the pill: {mins} min break or continue in Flow.")
            }
            hyperlock_config::EndOfFocusAction::AutoBreak => {
                format!("Starting {mins} min break. Blocks released.")
            }
            hyperlock_config::EndOfFocusAction::AutoFlow => {
                "Automatic Hyperfocus (Flow) extension started.".to_string()
            }
        },
    }
}

pub fn fmt_rule_count_summary(
    lang: Lang,
    domains: usize,
    apps: usize,
    exceptions: usize,
) -> String {
    if exceptions == 0 {
        match lang {
            Lang::Es => format!("{domains} dominios · {apps} apps"),
            Lang::En => format!("{domains} domains · {apps} apps"),
        }
    } else {
        match lang {
            Lang::Es => {
                let ex_label = if exceptions == 1 {
                    "1 excepción".to_string()
                } else {
                    format!("{exceptions} excepciones")
                };
                format!("{domains} dominios · {apps} apps · {ex_label}")
            }
            Lang::En => {
                let ex_label = if exceptions == 1 {
                    "1 exception".to_string()
                } else {
                    format!("{exceptions} exceptions")
                };
                format!("{domains} domains · {apps} apps · {ex_label}")
            }
        }
    }
}

pub fn fmt_preset_summary_line(
    lang: Lang,
    categories: usize,
    domains: usize,
    apps: usize,
) -> String {
    match lang {
        Lang::Es => {
            let cat_label = if categories == 1 {
                "1 categoría vinculada".to_string()
            } else {
                format!("{categories} categorías vinculadas")
            };
            format!("{cat_label} ({domains} dominios · {apps} apps)")
        }
        Lang::En => {
            let cat_label = if categories == 1 {
                "1 linked category".to_string()
            } else {
                format!("{categories} linked categories")
            };
            format!("{cat_label} ({domains} domains · {apps} apps)")
        }
    }
}

pub fn fmt_preset_attached_notice(lang: Lang, preset_name: &str) -> String {
    match lang {
        Lang::Es => format!("Categoría «{preset_name}» vinculada."),
        Lang::En => format!("Category \"{preset_name}\" linked."),
    }
}

pub fn fmt_preset_detached_notice(lang: Lang, preset_name: &str) -> String {
    match lang {
        Lang::Es => format!("Categoría «{preset_name}» desvinculada."),
        Lang::En => format!("Category \"{preset_name}\" detached."),
    }
}

pub fn fmt_exception_added_notice(lang: Lang, target: &str) -> String {
    match lang {
        Lang::Es => format!("Excepción añadida: {target}"),
        Lang::En => format!("Exception added: {target}"),
    }
}

pub fn fmt_exception_removed_notice(lang: Lang, target: &str) -> String {
    match lang {
        Lang::Es => format!("Excepción eliminada: {target}"),
        Lang::En => format!("Exception removed: {target}"),
    }
}

pub fn fmt_domains_showing_of(lang: Lang, shown: usize, total: usize) -> String {
    match lang {
        Lang::Es => format!("Mostrando {shown} de {total}"),
        Lang::En => format!("Showing {shown} of {total}"),
    }
}

pub fn fmt_rule_open_pass_btn(lang: Lang, pass_mins: u32) -> String {
    match lang {
        Lang::Es => format!("Abrir pase ({pass_mins}m)"),
        Lang::En => format!("Open pass ({pass_mins}m)"),
    }
}

pub fn fmt_rule_active_pass_btn(lang: Lang, mm_ss: &str) -> String {
    match lang {
        Lang::Es => format!("Terminar pase ({mm_ss})"),
        Lang::En => format!("End pass ({mm_ss})"),
    }
}

pub fn fmt_quota_status_daily(lang: Lang, remaining: &str, daily_mins: u32) -> String {
    match lang {
        Lang::Es => format!("Saldo hoy: {remaining} / {daily_mins}m"),
        Lang::En => format!("Balance today: {remaining} / {daily_mins}m"),
    }
}

pub fn fmt_quota_status_earned(
    lang: Lang,
    remaining: &str,
    cap_mins: u32,
    cycles_today: u32,
    pomodoros_per_reward: u32,
    reward_mins: u32,
) -> String {
    match lang {
        Lang::Es => format!(
            "Saldo: {remaining} (máx {cap_mins}m) · Ciclos hoy: {cycles_today} (+{reward_mins}m c/{pomodoros_per_reward})"
        ),
        Lang::En => format!(
            "Balance: {remaining} (cap {cap_mins}m) · Cycles today: {cycles_today} (+{reward_mins}m / {pomodoros_per_reward})"
        ),
    }
}

pub fn fmt_detox_remaining_line(lang: Lang, remaining_str: &str) -> String {
    match lang {
        Lang::Es => format!("Restante: {remaining_str}"),
        Lang::En => format!("Remaining: {remaining_str}"),
    }
}

pub fn fmt_l3_cooldown_pending_line(lang: Lang, remaining_str: &str) -> String {
    match lang {
        Lang::Es => format!("Desbloqueo L3 pendiente: {remaining_str}"),
        Lang::En => format!("L3 unlock pending: {remaining_str}"),
    }
}

pub fn fmt_l3_unlocked_banner(lang: Lang) -> String {
    match lang {
        Lang::Es => "Enfriamiento L3 completado — puedes editar o eliminar.".to_string(),
        Lang::En => "L3 cooldown finished — you can edit or delete now.".to_string(),
    }
}

pub fn fmt_ratchet_l2_wait(lang: Lang, remaining_secs: u64) -> String {
    match lang {
        Lang::Es => format!("Espera: {remaining_secs} s"),
        Lang::En => format!("Wait: {remaining_secs} s"),
    }
}

pub fn fmt_ratchet_l2_prompt(lang: Lang, phrase: &str) -> String {
    match lang {
        Lang::Es => format!("Escribe exactamente: «{phrase}»"),
        Lang::En => format!("Type exactly: \"{phrase}\""),
    }
}

pub fn fmt_ratchet_l3_pending_body(lang: Lang, remaining_str: &str) -> String {
    match lang {
        Lang::Es => format!(
            "Solicitud de desbloqueo L3 activa. Restan {remaining_str} de enfriamiento antes de poder aplicar este cambio."
        ),
        Lang::En => format!(
            "L3 unlock request active. {remaining_str} remaining in cooldown before this change can be applied."
        ),
    }
}

pub fn fmt_guard_deny_reason(
    lang: Lang,
    reason: &hyperlock_core::GuardDenyReason,
    remaining_str: Option<&str>,
) -> String {
    match reason {
        hyperlock_core::GuardDenyReason::DuringActiveFocus => match lang {
            Lang::Es => {
                "Bloqueado bajo L2/L3 mientras una sesión de Enfoque está activa.".to_string()
            }
            Lang::En => "Locked under L2/L3 while a Focus session is active.".to_string(),
        },
        hyperlock_core::GuardDenyReason::DetoxIrreversibleUntilExpiry { .. } => {
            let rem = remaining_str.unwrap_or("...");
            match lang {
                Lang::Es => {
                    format!("Regla Detox bajo L3: irreversible hasta expirar ({rem} restantes).")
                }
                Lang::En => format!("L3 Detox rule: irreversible until expiry ({rem} remaining)."),
            }
        }
        hyperlock_core::GuardDenyReason::QuotaLockedUntilReset => match lang {
            Lang::Es => {
                "Cupo agotado: esta regla L3 queda bloqueada hasta el reinicio diario.".to_string()
            }
            Lang::En => {
                "Quota exhausted: this L3 rule stays locked until next daily reset.".to_string()
            }
        },
    }
}

pub fn fmt_tray_end_pass(lang: Lang, name: &str, mm_ss: &str) -> String {
    match lang {
        Lang::Es => format!("Terminar pase: {name} ({mm_ss})"),
        Lang::En => format!("End pass: {name} ({mm_ss})"),
    }
}

pub fn fmt_tray_start_pass(lang: Lang, name: &str, avail_mins: u32, pass_mins: u32) -> String {
    match lang {
        Lang::Es => format!("Abrir pase: {name} ({avail_mins}m disp. · {pass_mins}m)"),
        Lang::En => format!("Open pass: {name} ({avail_mins}m left · {pass_mins}m)"),
    }
}

pub fn fmt_pass_started_notice(lang: Lang, name: &str, mins: u32) -> String {
    match lang {
        Lang::Es => format!("Pase abierto para «{name}» ({mins}m)."),
        Lang::En => format!("Pass opened for \"{name}\" ({mins}m)."),
    }
}

pub fn fmt_pass_ended_notice(lang: Lang, name: &str) -> String {
    match lang {
        Lang::Es => format!("Pase terminado para «{name}»."),
        Lang::En => format!("Pass ended for \"{name}\"."),
    }
}

pub fn fmt_pass_error_notice(lang: Lang, err: &hyperlock_core::PassError) -> String {
    use hyperlock_core::PassError;
    match err {
        PassError::RuleNotFound | PassError::NotAQuotaRule => match lang {
            Lang::Es => "Regla de cupo no encontrada.".to_string(),
            Lang::En => "Quota rule not found.".to_string(),
        },
        PassError::RuleDisabled => match lang {
            Lang::Es => "La regla está deshabilitada.".to_string(),
            Lang::En => "Rule is disabled.".to_string(),
        },
        PassError::AlreadyActive { .. } => match lang {
            Lang::Es => "Ya hay un pase activo para esta regla.".to_string(),
            Lang::En => "A pass is already active for this rule.".to_string(),
        },
        PassError::QuotaExhausted => match lang {
            Lang::Es => "No hay saldo disponible en este ciclo.".to_string(),
            Lang::En => "No remaining quota balance in this cycle.".to_string(),
        },
        PassError::FocusActive => match lang {
            Lang::Es => "No se pueden abrir pases durante un bloque de Enfoque.".to_string(),
            Lang::En => "Passes cannot be opened during an active Focus session.".to_string(),
        },
        PassError::BreaksDisallowed => match lang {
            Lang::Es => "Esta regla no permite abrir pases durante descansos.".to_string(),
            Lang::En => "This rule does not allow passes during breaks.".to_string(),
        },
    }
}

pub fn fmt_allowlist_conflict_notice(lang: Lang, target: &str, rules: &[String]) -> String {
    let joined = rules.join(", ");
    match lang {
        Lang::Es => format!(
            "{target} está bloqueada por {joined}. Los bloqueos explícitos siempre tienen prioridad sobre Permitidos en Bóveda L3."
        ),
        Lang::En => format!(
            "{target} is blocked by {joined}. Explicit blocks always take precedence over L3 Vault Allowlist."
        ),
    }
}

pub fn fmt_allowlist_item_conflict_badge(lang: Lang, rules: &[String]) -> String {
    let joined = rules.join(", ");
    match lang {
        Lang::Es => format!("Bloqueada por {joined}"),
        Lang::En => format!("Blocked by {joined}"),
    }
}

pub fn fmt_target_covered_by_preset(lang: Lang, preset_name: &str) -> String {
    match lang {
        Lang::Es => format!("Ya está cubierto por la categoría {preset_name}."),
        Lang::En => format!("Already covered by the {preset_name} category."),
    }
}

pub fn fmt_target_overlap_note(lang: Lang, base: &str, rule_names: &[String]) -> String {
    let joined = rule_names.join(", ");
    match lang {
        Lang::Es => format!("{base} Nota: también está bloqueado por {joined}."),
        Lang::En => format!("{base} Note: also blocked by {joined}."),
    }
}

pub fn fmt_target_batch_parts(
    lang: Lang,
    added: usize,
    restored: usize,
    already_covered: usize,
) -> String {
    let mut parts = Vec::new();
    if added > 0 {
        parts.push(match lang {
            Lang::Es => {
                if added == 1 {
                    "1 añadido".to_string()
                } else {
                    format!("{added} añadidos")
                }
            }
            Lang::En => format!("{added} added"),
        });
    }
    if restored > 0 {
        parts.push(match lang {
            Lang::Es => {
                if restored == 1 {
                    "1 restaurado de excepciones".to_string()
                } else {
                    format!("{restored} restaurados de excepciones")
                }
            }
            Lang::En => format!("{restored} restored from exceptions"),
        });
    }
    if already_covered > 0 {
        parts.push(match lang {
            Lang::Es => {
                if already_covered == 1 {
                    "1 ya cubierto".to_string()
                } else {
                    format!("{already_covered} ya cubiertos")
                }
            }
            Lang::En => format!("{already_covered} already covered"),
        });
    }
    parts.join(" · ")
}

pub fn fmt_whats_new_banner(lang: Lang, version: &str) -> String {
    let clean = version.trim().trim_start_matches(['v', 'V']);
    match lang {
        Lang::Es => format!("Actualizaste a Hyperlock v{clean}"),
        Lang::En => format!("You updated to Hyperlock v{clean}"),
    }
}

pub fn fmt_onb_step_progress(step: usize, total: usize) -> String {
    format!("{step} / {total}")
}

pub fn fmt_onb_s3_btn_protect(lang: Lang, count: usize) -> String {
    match lang {
        Lang::Es => {
            if count == 1 {
                "Siguiente (proteger 1 categoría)".to_string()
            } else {
                format!("Siguiente (proteger {count} categorías)")
            }
        }
        Lang::En => {
            if count == 1 {
                "Next (protect 1 category)".to_string()
            } else {
                format!("Next (protect {count} categories)")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_explicit_es_and_en_and_returns_distinct_strings() {
        let es = strings(Lang::resolve(LanguagePreference::Es));
        let en = strings(Lang::resolve(LanguagePreference::En));
        assert_eq!(es.tab_appearance, "Apariencia");
        assert_eq!(en.tab_appearance, "Appearance");
        assert_eq!(es.tray_quit, "Salir y Restaurar Bloqueos");
        assert_eq!(en.tray_quit, "Quit and Restore Blocks");
        assert_eq!(
            fmt_whats_new_banner(Lang::Es, "0.5.0"),
            "Actualizaste a Hyperlock v0.5.0"
        );
        assert_eq!(
            fmt_whats_new_banner(Lang::En, "0.5.0"),
            "You updated to Hyperlock v0.5.0"
        );
        assert_eq!(
            fmt_onb_s3_btn_protect(Lang::Es, 2),
            "Siguiente (proteger 2 categorías)"
        );
        assert_eq!(
            fmt_onb_s3_btn_protect(Lang::En, 1),
            "Next (protect 1 category)"
        );
    }
}
