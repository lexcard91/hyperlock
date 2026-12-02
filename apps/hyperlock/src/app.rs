use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use iced::widget::text_input;
use iced::{window, Color, Element, Point, Size, Subscription, Task};
use uuid::Uuid;

use hyperlock_config::{
    AppConfig, BlockRuleRecord, BubbleAnchor, Database, ListMode, NewBlockRule, NewFrictionLog,
    RuleType, SessionRecord, ThemePreference,
};
use hyperlock_core::blocker::{
    can_unlock_level1, can_unlock_level2, can_unlock_level3, generate_challenge,
};
use hyperlock_core::{
    append_note, BlockDecision, BlockRule, BlockerEngine, LockLevel, RuleKind, RuleMode,
    TimerConfig, TimerEngine, TimerEvent, TimerTransition,
};
use hyperlock_platform::{default_platform_provider, ActiveLockGuard, PlatformProvider};

use crate::audio::AudioController;
use crate::subscriptions::{build_subscriptions, SubscriptionEvent, TrayAction};
use crate::theme::ThemePalette;
use crate::views;
use crate::views::configurator::ConfiguratorSection;

const BUBBLE_WIDTH: f32 = 340.0;
const BUBBLE_HEIGHT: f32 = 176.0;
const BUBBLE_MARGIN: f32 = 16.0;

#[derive(Debug, Clone)]
pub enum Message {
    Subscription(SubscriptionEvent),
    DragWindow(window::Id),
    TogglePin,
    OpenConfigurator,
    CloseConfigurator,
    SelectConfiguratorSection(ConfiguratorSection),
    ToggleBrownNoise,
    ToggleShowSeconds,
    TaskIntentChanged(String),
    SelectLockLevel(LockLevel),
    StartSession,
    TogglePauseSession,
    StopSession,
    AcknowledgeCircuitBreaker,
    BrainDumpInputChanged(String),
    SubmitBrainDump,
    FrictionReasonChanged(String),
    FrictionChallengeChanged(String),
    FrictionChallengePasteBlocked,
    FrictionConfirmBypass,
    FrictionReturnToFocus,
    ConfigFocusMinsStep(i64),
    ConfigShortBreakStep(i64),
    ConfigLongBreakStep(i64),
    ConfigMaxFlowStep(i64),
    ConfigToggleAutoFlow,
    ConfigThemeChanged(ThemePreference),
    ConfigBubbleAnchorChanged(BubbleAnchor),
    ConfigBrownNoiseVolumeChanged(f32),
    ConfigHotkeyChanged(String),
    SaveHotkeyConfig,
    NewRuleKindChanged(RuleKind),
    NewRuleModeChanged(RuleMode),
    NewRulePatternChanged(String),
    AddRule,
    DeleteRule(String),
    WindowPrepared,
}

#[derive(Debug, Clone, Default)]
pub struct FrictionState {
    pub target: String,
    pub elapsed_secs: u64,
    pub reason_input: String,
    pub challenge: String,
    pub challenge_input: String,
    pub paste_blocked_notice: bool,
}

pub struct HyperlockApp {
    pub config: AppConfig,
    pub db: Database,
    pub timer: TimerEngine,
    pub blocker: BlockerEngine,
    pub rules: Vec<BlockRule>,
    pub platform: Arc<dyn PlatformProvider>,
    pub lock_guard: Arc<ActiveLockGuard>,
    pub audio: AudioController,

    pub system_accent_rgb: (u8, u8, u8),
    pub palette: ThemePalette,

    pub bubble_window: Option<window::Id>,
    pub bubble_visible: bool,
    pub bubble_shown_at: Option<Instant>,
    pub bubble_hidden_by_blur_at: Option<Instant>,
    pub is_pinned: bool,

    pub configurator_window: Option<window::Id>,
    pub friction_window: Option<window::Id>,
    pub braindump_window: Option<window::Id>,

    pub configurator_section: ConfiguratorSection,
    pub task_intent: String,
    pub active_session_id: Option<String>,
    pub last_valid_activity_at: Option<Instant>,
    pub bypassed_grace: Option<(String, Instant)>,

    pub status_banner: Option<String>,
    pub braindump_input: String,
    pub friction: FrictionState,

    pub new_rule_kind: RuleKind,
    pub new_rule_mode: RuleMode,
    pub new_rule_pattern: String,
}

impl HyperlockApp {
    pub fn initialize() -> (Self, Task<Message>) {
        let mut status_banner: Option<String> = None;

        let config = match AppConfig::load_or_init() {
            Ok(cfg) => cfg,
            Err(err) => {
                status_banner = Some(format!("Config por defecto ({err})"));
                AppConfig::default()
            }
        };

        let db = match Database::open_default() {
            Ok(db) => db,
            Err(err) => {
                status_banner = Some(format!("DB en memoria ({err})"));
                Database::open_in_memory().unwrap_or_else(|_| {
                    unreachable!("SQLite in-memory database initialization failed")
                })
            }
        };

        let db_rules = db.list_block_rules().unwrap_or_default();
        let rules = map_db_rules(&db_rules);
        let blocker = BlockerEngine::new(rules.clone());

        let default_lock =
            LockLevel::try_from(config.default_lock_level).unwrap_or(LockLevel::Level1);
        let timer = TimerEngine::new(timer_config_from_app(&config), default_lock);

        let platform: Arc<dyn PlatformProvider> = Arc::from(default_platform_provider());
        let _ = platform.configure_resident_app();
        let system_accent_rgb = platform.system_accent_color().unwrap_or((0, 120, 212));
        let palette = ThemePalette::resolve(config.theme, system_accent_rgb);

        let lock_guard = Arc::new(ActiveLockGuard::new(platform.clone()));
        if let Err(err) = ActiveLockGuard::install_ctrlc_handler(&lock_guard) {
            status_banner = Some(err);
        }

        let audio = AudioController::new(config.brown_noise_volume);

        let mut app = Self {
            config,
            db,
            timer,
            blocker,
            rules,
            platform,
            lock_guard,
            audio,
            system_accent_rgb,
            palette,
            bubble_window: None,
            bubble_visible: false,
            bubble_shown_at: None,
            bubble_hidden_by_blur_at: None,
            is_pinned: false,
            configurator_window: None,
            friction_window: None,
            braindump_window: None,
            configurator_section: ConfiguratorSection::Rules,
            task_intent: String::new(),
            active_session_id: None,
            last_valid_activity_at: None,
            bypassed_grace: None,
            status_banner,
            braindump_input: String::new(),
            friction: FrictionState::default(),
            new_rule_kind: RuleKind::Domain,
            new_rule_mode: RuleMode::Blacklist,
            new_rule_pattern: String::new(),
        };

        let open_task = app.open_bubble_window();
        (app, open_task)
    }

    pub fn title(&self, window_id: window::Id) -> String {
        if Some(window_id) == self.bubble_window {
            "Hyperlock — Focus Bubble".to_string()
        } else if Some(window_id) == self.configurator_window {
            "Hyperlock — Configuración".to_string()
        } else if Some(window_id) == self.friction_window {
            "Hyperlock — Cortina de Fricción".to_string()
        } else if Some(window_id) == self.braindump_window {
            "Hyperlock — Brain Dump".to_string()
        } else {
            "Hyperlock".to_string()
        }
    }

    pub fn style(&self, _theme: &iced::Theme) -> iced::daemon::Appearance {
        iced::daemon::Appearance {
            background_color: Color::TRANSPARENT,
            text_color: self.palette.text_primary,
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        build_subscriptions(self.timer.is_lock_active()).map(Message::Subscription)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Subscription(sub) => self.handle_subscription(sub),
            Message::DragWindow(id) => window::drag(id),
            Message::TogglePin => {
                self.is_pinned = !self.is_pinned;
                if let Some(id) = self.bubble_window {
                    let level = if self.is_pinned {
                        window::Level::AlwaysOnTop
                    } else {
                        window::Level::Normal
                    };
                    window::change_level(id, level)
                } else {
                    Task::none()
                }
            }
            Message::OpenConfigurator => self.open_configurator_window(),
            Message::CloseConfigurator => {
                if let Some(id) = self.configurator_window.take() {
                    window::close(id)
                } else {
                    Task::none()
                }
            }
            Message::SelectConfiguratorSection(section) => {
                self.configurator_section = section;
                Task::none()
            }
            Message::ToggleBrownNoise => {
                if !self.audio.is_audio_available() {
                    self.status_banner = Some("Dispositivo de audio no disponible".to_string());
                } else {
                    self.audio.toggle();
                }
                Task::none()
            }
            Message::ToggleShowSeconds => {
                self.config.show_seconds = !self.config.show_seconds;
                let _ = self.config.save();
                Task::none()
            }
            Message::TaskIntentChanged(val) => {
                self.task_intent = val;
                Task::none()
            }
            Message::SelectLockLevel(level) => {
                self.timer.set_lock_level(level);
                self.config.default_lock_level = level.as_u8();
                let _ = self.config.save();
                Task::none()
            }
            Message::StartSession => self.start_session(),
            Message::TogglePauseSession => {
                if self.timer.is_paused() {
                    self.timer.handle(TimerEvent::Resume);
                } else {
                    self.timer.handle(TimerEvent::Pause);
                }
                Task::none()
            }
            Message::StopSession => {
                self.timer.handle(TimerEvent::Stop);
                self.finish_active_session()
            }
            Message::AcknowledgeCircuitBreaker => {
                if let Some(TimerTransition::EnteredShortBreak) =
                    self.timer.handle(TimerEvent::AcknowledgeBreak)
                {
                    return self.release_locks_and_close_friction();
                }
                Task::none()
            }
            Message::BrainDumpInputChanged(val) => {
                self.braindump_input = val;
                Task::none()
            }
            Message::SubmitBrainDump => {
                let note = std::mem::take(&mut self.braindump_input);
                if let Err(err) = append_note(&note) {
                    self.status_banner = Some(format!("Error al guardar nota: {err}"));
                } else if !note.trim().is_empty() {
                    self.status_banner =
                        Some("Nota guardada en ~/Hyperlock/brain-dump.md".to_string());
                }
                if let Some(id) = self.braindump_window.take() {
                    window::close(id)
                } else {
                    Task::none()
                }
            }
            Message::FrictionReasonChanged(val) => {
                self.friction.reason_input = val;
                Task::none()
            }
            Message::FrictionChallengeChanged(val) => {
                let prev_len = self.friction.challenge_input.chars().count();
                let next_len = val.chars().count();
                if next_len > prev_len + 1 {
                    self.friction.paste_blocked_notice = true;
                } else {
                    self.friction.paste_blocked_notice = false;
                    self.friction.challenge_input = val;
                }
                Task::none()
            }
            Message::FrictionChallengePasteBlocked => {
                self.friction.paste_blocked_notice = true;
                Task::none()
            }
            Message::FrictionConfirmBypass => self.confirm_friction_bypass(),
            Message::FrictionReturnToFocus => self.return_to_focus_from_friction(),
            Message::ConfigFocusMinsStep(delta) => {
                self.config.focus_duration_mins =
                    apply_step(self.config.focus_duration_mins, delta, 5, 180);
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigShortBreakStep(delta) => {
                self.config.short_break_mins =
                    apply_step(self.config.short_break_mins, delta, 1, 60);
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigLongBreakStep(delta) => {
                self.config.long_break_mins = apply_step(self.config.long_break_mins, delta, 5, 90);
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigMaxFlowStep(delta) => {
                self.config.max_flow_extension_mins =
                    apply_step(self.config.max_flow_extension_mins, delta, 15, 180);
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigToggleAutoFlow => {
                self.config.auto_flow_extension = !self.config.auto_flow_extension;
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigThemeChanged(pref) => {
                self.config.theme = pref;
                let _ = self.config.save();
                self.refresh_palette();
                self.reapply_open_windows_vibrancy()
            }
            Message::ConfigBubbleAnchorChanged(anchor) => {
                self.config.bubble_anchor = anchor;
                let _ = self.config.save();
                if let Some(id) = self.bubble_window {
                    if let Some(pos) = self.compute_anchored_point() {
                        return window::move_to(id, pos);
                    }
                }
                Task::none()
            }
            Message::ConfigBrownNoiseVolumeChanged(vol) => {
                self.config.brown_noise_volume = vol.clamp(0.0, 1.0);
                self.audio.set_volume(self.config.brown_noise_volume);
                let _ = self.config.save();
                Task::none()
            }
            Message::ConfigHotkeyChanged(val) => {
                self.config.brain_dump_hotkey = val;
                Task::none()
            }
            Message::SaveHotkeyConfig => {
                if let Err(err) = self.config.save() {
                    self.status_banner = Some(format!("No se pudo guardar atajo: {err}"));
                } else {
                    self.status_banner = Some(
                        "Atajo guardado en config.toml (se aplicará al reiniciar Hyperlock)"
                            .to_string(),
                    );
                }
                Task::none()
            }
            Message::NewRuleKindChanged(kind) => {
                self.new_rule_kind = kind;
                Task::none()
            }
            Message::NewRuleModeChanged(mode) => {
                self.new_rule_mode = mode;
                Task::none()
            }
            Message::NewRulePatternChanged(pat) => {
                self.new_rule_pattern = pat;
                Task::none()
            }
            Message::AddRule => {
                let raw = self.new_rule_pattern.trim().to_string();
                if !raw.is_empty() {
                    let rule_type = match self.new_rule_kind {
                        RuleKind::Domain => RuleType::Domain,
                        RuleKind::App => RuleType::App,
                    };
                    let list_mode = match self.new_rule_mode {
                        RuleMode::Blacklist => ListMode::Blacklist,
                        RuleMode::Allowlist => ListMode::Allowlist,
                    };
                    if let Err(err) = self.db.add_block_rule(&NewBlockRule {
                        rule_type,
                        pattern: raw,
                        list_mode,
                    }) {
                        self.status_banner = Some(format!("Regla inválida: {err}"));
                    } else {
                        self.new_rule_pattern.clear();
                        self.reload_rules();
                    }
                }
                Task::none()
            }
            Message::DeleteRule(pattern) => {
                let _ = self.db.delete_block_rule_by_pattern(&pattern);
                self.reload_rules();
                Task::none()
            }
            Message::WindowPrepared => Task::none(),
        }
    }

    pub fn view<'a>(&'a self, window_id: window::Id) -> Element<'a, Message> {
        if Some(window_id) == self.bubble_window {
            views::bubble::view(self, window_id)
        } else if Some(window_id) == self.configurator_window {
            views::configurator::view(self, window_id)
        } else if Some(window_id) == self.friction_window {
            views::friction::view(self)
        } else if Some(window_id) == self.braindump_window {
            views::braindump::view(self)
        } else {
            views::bubble::view(self, window_id)
        }
    }

    fn handle_subscription(&mut self, event: SubscriptionEvent) -> Task<Message> {
        match event {
            SubscriptionEvent::TimerTick => self.on_timer_tick(),
            SubscriptionEvent::WindowWatchTick => self.on_window_watch_tick(),
            SubscriptionEvent::Tray(action) => match action {
                TrayAction::ToggleBubble => self.toggle_bubble_window(),
                TrayAction::OpenConfigurator => self.open_configurator_window(),
                TrayAction::BrainDump => self.open_braindump_window(),
                TrayAction::Quit => {
                    let _ = self.finish_active_session();
                    iced::exit()
                }
            },
            SubscriptionEvent::HotkeyPressed => self.open_braindump_window(),
            SubscriptionEvent::KeyEscape(win_id) => {
                if Some(win_id) == self.braindump_window {
                    self.braindump_input.clear();
                    self.braindump_window = None;
                    window::close(win_id)
                } else if Some(win_id) == self.configurator_window {
                    self.configurator_window = None;
                    window::close(win_id)
                } else {
                    Task::none()
                }
            }
            SubscriptionEvent::WindowUnfocused(win_id) => {
                if Some(win_id) == self.bubble_window && !self.is_pinned && self.bubble_visible {
                    let within_grace = self
                        .bubble_shown_at
                        .map(|shown| shown.elapsed() < Duration::from_millis(350))
                        .unwrap_or(false);
                    if !within_grace {
                        self.bubble_visible = false;
                        self.bubble_hidden_by_blur_at = Some(Instant::now());
                        return window::change_mode(win_id, window::Mode::Hidden);
                    }
                }
                Task::none()
            }
            SubscriptionEvent::WindowClosed(win_id) => {
                if Some(win_id) == self.bubble_window {
                    self.bubble_window = None;
                    self.bubble_visible = false;
                } else if Some(win_id) == self.configurator_window {
                    self.configurator_window = None;
                } else if Some(win_id) == self.friction_window {
                    self.friction_window = None;
                } else if Some(win_id) == self.braindump_window {
                    self.braindump_window = None;
                }
                Task::none()
            }
        }
    }

    fn refresh_palette(&mut self) {
        if let Some(accent) = self.platform.system_accent_color() {
            self.system_accent_rgb = accent;
        }
        self.palette = ThemePalette::resolve(self.config.theme, self.system_accent_rgb);
    }

    fn reapply_open_windows_vibrancy(&self) -> Task<Message> {
        let tint = self.palette.vibrancy_tint();
        let mut tasks = Vec::new();
        for id in [
            self.bubble_window,
            self.configurator_window,
            self.friction_window,
            self.braindump_window,
        ]
        .into_iter()
        .flatten()
        {
            tasks.push(apply_resident_window_effects(
                id,
                self.platform.clone(),
                tint,
            ));
        }
        Task::batch(tasks)
    }

    fn start_session(&mut self) -> Task<Message> {
        let intent = if self.task_intent.trim().is_empty() {
            "Sesión de enfoque profundo".to_string()
        } else {
            self.task_intent.trim().to_string()
        };
        self.task_intent = intent.clone();

        let level = self.timer.lock_level();
        let focus_mins = self.config.focus_duration_mins;
        let session_id = Uuid::new_v4().to_string();

        if let Err(err) = self.db.create_session(&SessionRecord {
            id: session_id.clone(),
            task_intent: intent,
            lock_level: level.as_u8(),
            planned_mins: i64::try_from(focus_mins).unwrap_or(45),
            focus_mins: 0,
            flow_mins: 0,
            started_at: Utc::now().to_rfc3339(),
            ended_at: None,
        }) {
            self.status_banner = Some(format!("No se pudo registrar sesión: {err}"));
        } else {
            self.active_session_id = Some(session_id);
        }

        self.last_valid_activity_at = Some(Instant::now());
        self.bypassed_grace = None;
        self.timer.handle(TimerEvent::Start {
            focus_mins,
            lock_level: level,
        });

        let domains = self.blocker.blacklisted_domains();
        if let Err(err) = self.lock_guard.activate(&domains) {
            self.status_banner = Some(format!("Aviso de sistema: {err}"));
        } else {
            self.status_banner = None;
        }
        Task::none()
    }

    fn on_timer_tick(&mut self) -> Task<Message> {
        if self.config.theme == ThemePreference::System {
            self.refresh_palette();
        }

        if self.friction_window.is_some() {
            self.friction.elapsed_secs = self.friction.elapsed_secs.saturating_add(1);
        }

        let had_recent_valid_activity = self
            .last_valid_activity_at
            .map(|t| t.elapsed() <= Duration::from_secs(60))
            .unwrap_or(false);

        let transition = self.timer.handle(TimerEvent::Tick {
            had_recent_valid_activity,
        });

        if let Some(session_id) = &self.active_session_id {
            let total_secs = self.timer.session_focus_secs() + self.timer.session_flow_secs();
            if total_secs > 0 && total_secs.is_multiple_of(60) {
                let focus_mins = i64::try_from(self.timer.session_focus_secs() / 60).unwrap_or(0);
                let flow_mins = i64::try_from(self.timer.session_flow_secs() / 60).unwrap_or(0);
                let _ = self
                    .db
                    .update_session_progress(session_id, focus_mins, flow_mins);
            }
        }

        match transition {
            Some(TimerTransition::EnteredShortBreak) | Some(TimerTransition::EnteredLongBreak) => {
                self.release_locks_and_close_friction()
            }
            Some(TimerTransition::ReturnedToIdle) => self.finish_active_session(),
            _ => Task::none(),
        }
    }

    fn on_window_watch_tick(&mut self) -> Task<Message> {
        if !self.timer.is_lock_active() || self.timer.is_paused() {
            return Task::none();
        }

        let Some(active) = self.platform.get_active_window() else {
            return Task::none();
        };

        let decision = self.blocker.evaluate_window(
            &active.app_name,
            &active.window_title,
            self.timer.lock_level(),
        );

        match decision {
            BlockDecision::Allowed => {
                self.last_valid_activity_at = Some(Instant::now());
                Task::none()
            }
            BlockDecision::Blocked { target, .. } => {
                if let Some((grace_target, until)) = &self.bypassed_grace {
                    if grace_target == &target && Instant::now() < *until {
                        return Task::none();
                    }
                }
                if self.friction_window.is_some() {
                    return Task::none();
                }

                let _ = self.platform.minimize_active_window();
                let challenge = if self.timer.lock_level() == LockLevel::Level2 {
                    generate_challenge()
                } else {
                    String::new()
                };

                self.friction = FrictionState {
                    target,
                    elapsed_secs: 0,
                    reason_input: String::new(),
                    challenge,
                    challenge_input: String::new(),
                    paste_blocked_notice: false,
                };

                self.open_friction_window()
            }
        }
    }

    fn confirm_friction_bypass(&mut self) -> Task<Message> {
        let level = self.timer.lock_level();
        let allowed = match level {
            LockLevel::Level1 => {
                can_unlock_level1(self.friction.elapsed_secs, &self.friction.reason_input)
            }
            LockLevel::Level2 => {
                can_unlock_level2(&self.friction.challenge, &self.friction.challenge_input)
            }
            LockLevel::Level3 => can_unlock_level3(self.friction.elapsed_secs),
        };

        if !allowed {
            return Task::none();
        }

        self.log_friction_event(true);
        self.bypassed_grace = Some((
            self.friction.target.clone(),
            Instant::now() + Duration::from_secs(60),
        ));

        if let Some(id) = self.friction_window.take() {
            window::close(id)
        } else {
            Task::none()
        }
    }

    fn return_to_focus_from_friction(&mut self) -> Task<Message> {
        self.log_friction_event(false);
        if let Some(id) = self.friction_window.take() {
            window::close(id)
        } else {
            Task::none()
        }
    }

    fn log_friction_event(&self, bypassed: bool) {
        if let Some(session_id) = &self.active_session_id {
            let reason = if self.friction.reason_input.trim().is_empty() {
                None
            } else {
                Some(self.friction.reason_input.trim().to_string())
            };
            let _ = self.db.insert_friction_log(&NewFrictionLog {
                session_id: session_id.clone(),
                target: self.friction.target.clone(),
                reason,
                bypassed,
                created_at: Utc::now().to_rfc3339(),
            });
        }
    }

    fn finish_active_session(&mut self) -> Task<Message> {
        if let Some(session_id) = self.active_session_id.take() {
            let focus_mins = i64::try_from(self.timer.session_focus_secs() / 60).unwrap_or(0);
            let flow_mins = i64::try_from(self.timer.session_flow_secs() / 60).unwrap_or(0);
            let _ =
                self.db
                    .end_session(&session_id, focus_mins, flow_mins, &Utc::now().to_rfc3339());
        }
        self.release_locks_and_close_friction()
    }

    fn release_locks_and_close_friction(&mut self) -> Task<Message> {
        if let Err(err) = self.lock_guard.deactivate() {
            self.status_banner = Some(format!("Restauración con aviso: {err}"));
        }
        if let Some(id) = self.friction_window.take() {
            window::close(id)
        } else {
            Task::none()
        }
    }

    fn sync_config_to_timer(&mut self) {
        self.timer
            .update_config(timer_config_from_app(&self.config));
        let _ = self.config.save();
    }

    fn reload_rules(&mut self) {
        let db_rules = self.db.list_block_rules().unwrap_or_default();
        self.rules = map_db_rules(&db_rules);
        self.blocker = BlockerEngine::new(self.rules.clone());
    }

    fn toggle_bubble_window(&mut self) -> Task<Message> {
        if let Some(id) = self.bubble_window {
            if self.bubble_visible {
                self.bubble_visible = false;
                self.bubble_hidden_by_blur_at = None;
                window::change_mode(id, window::Mode::Hidden)
            } else {
                let just_blurred_by_tray_click = self
                    .bubble_hidden_by_blur_at
                    .take()
                    .map(|t| t.elapsed() < Duration::from_millis(220))
                    .unwrap_or(false);
                if just_blurred_by_tray_click {
                    return Task::none();
                }
                self.refresh_palette();
                self.bubble_visible = true;
                self.bubble_shown_at = Some(Instant::now());
                let level = if self.is_pinned {
                    window::Level::AlwaysOnTop
                } else {
                    window::Level::Normal
                };
                let mut tasks = vec![
                    window::change_mode(id, window::Mode::Windowed),
                    window::change_level(id, level),
                    window::gain_focus(id),
                ];
                if let Some(pos) = self.compute_anchored_point() {
                    tasks.push(window::move_to(id, pos));
                }
                Task::batch(tasks)
            }
        } else {
            self.open_bubble_window()
        }
    }

    fn compute_anchored_point(&self) -> Option<Point> {
        let area = self.platform.primary_work_area()?;
        let x = (area.x + area.width - BUBBLE_WIDTH - BUBBLE_MARGIN).max(area.x + BUBBLE_MARGIN);
        let top_right = match self.config.bubble_anchor {
            BubbleAnchor::TopRight => true,
            BubbleAnchor::BottomRight => false,
            BubbleAnchor::Auto => cfg!(target_os = "macos"),
        };
        let y = if top_right {
            area.y + BUBBLE_MARGIN
        } else {
            (area.y + area.height - BUBBLE_HEIGHT - BUBBLE_MARGIN).max(area.y + BUBBLE_MARGIN)
        };
        Some(Point::new(x, y))
    }

    fn bubble_window_position(&self) -> window::Position {
        if let Some(point) = self.compute_anchored_point() {
            return window::Position::Specific(point);
        }
        let top_right = match self.config.bubble_anchor {
            BubbleAnchor::TopRight => true,
            BubbleAnchor::BottomRight => false,
            BubbleAnchor::Auto => cfg!(target_os = "macos"),
        };
        if top_right {
            window::Position::SpecificWith(|win, mon| {
                Point::new((mon.width - win.width - 16.0).max(16.0), 36.0)
            })
        } else {
            window::Position::SpecificWith(|win, mon| {
                Point::new(
                    (mon.width - win.width - 16.0).max(16.0),
                    (mon.height - win.height - 56.0).max(16.0),
                )
            })
        }
    }

    fn open_bubble_window(&mut self) -> Task<Message> {
        if let Some(id) = self.bubble_window {
            self.bubble_visible = true;
            self.bubble_shown_at = Some(Instant::now());
            return Task::batch([
                window::change_mode(id, window::Mode::Windowed),
                window::gain_focus(id),
            ]);
        }
        let level = if self.is_pinned {
            window::Level::AlwaysOnTop
        } else {
            window::Level::Normal
        };
        let settings = resident_window_settings(
            Size::new(BUBBLE_WIDTH, BUBBLE_HEIGHT),
            self.bubble_window_position(),
            level,
        );
        let (id, task) = window::open(settings);
        self.bubble_window = Some(id);
        self.bubble_visible = true;
        self.bubble_shown_at = Some(Instant::now());
        let platform = self.platform.clone();
        let tint = self.palette.vibrancy_tint();
        Task::batch([
            task.then(move |opened_id| {
                apply_resident_window_effects(opened_id, platform.clone(), tint)
            }),
            window::gain_focus(id),
        ])
    }

    fn open_configurator_window(&mut self) -> Task<Message> {
        if let Some(id) = self.configurator_window {
            return window::gain_focus(id);
        }
        let settings = resident_window_settings(
            Size::new(680.0, 520.0),
            window::Position::Centered,
            window::Level::Normal,
        );
        let (id, task) = window::open(settings);
        self.configurator_window = Some(id);
        let platform = self.platform.clone();
        let tint = self.palette.vibrancy_tint();
        Task::batch([
            task.then(move |opened_id| {
                apply_resident_window_effects(opened_id, platform.clone(), tint)
            }),
            window::gain_focus(id),
        ])
    }

    fn open_friction_window(&mut self) -> Task<Message> {
        if let Some(id) = self.friction_window {
            return window::gain_focus(id);
        }
        let settings = resident_window_settings(
            Size::new(640.0, 420.0),
            window::Position::Centered,
            window::Level::AlwaysOnTop,
        );
        let (id, task) = window::open(settings);
        self.friction_window = Some(id);
        let platform = self.platform.clone();
        let tint = self.palette.vibrancy_tint();
        Task::batch([
            task.then(move |opened_id| {
                apply_resident_window_effects(opened_id, platform.clone(), tint)
            }),
            window::gain_focus(id),
        ])
    }

    fn open_braindump_window(&mut self) -> Task<Message> {
        if let Some(id) = self.braindump_window {
            return Task::batch([
                window::gain_focus(id),
                text_input::focus(views::braindump::input_id()),
            ]);
        }
        let settings = resident_window_settings(
            Size::new(480.0, 64.0),
            window::Position::Centered,
            window::Level::AlwaysOnTop,
        );
        let (id, task) = window::open(settings);
        self.braindump_window = Some(id);
        let platform = self.platform.clone();
        let tint = self.palette.vibrancy_tint();
        Task::batch([
            task.then(move |opened_id| {
                apply_resident_window_effects(opened_id, platform.clone(), tint)
            }),
            window::gain_focus(id),
            text_input::focus(views::braindump::input_id()),
        ])
    }
}

fn resident_window_settings(
    size: Size,
    position: window::Position,
    level: window::Level,
) -> window::Settings {
    #[allow(unused_mut)]
    let mut settings = window::Settings {
        size,
        position,
        resizable: false,
        decorations: false,
        transparent: true,
        level,
        exit_on_close_request: true,
        ..Default::default()
    };

    #[cfg(target_os = "windows")]
    {
        settings.platform_specific.skip_taskbar = true;
    }

    settings
}

fn apply_resident_window_effects(
    id: window::Id,
    platform: Arc<dyn PlatformProvider>,
    tint: (u8, u8, u8, u8),
) -> Task<Message> {
    window::run_with_handle(id, move |handle| {
        let _ = platform.configure_resident_app();
        let _ = platform.apply_skip_taskbar(&handle);

        #[cfg(target_os = "windows")]
        {
            if window_vibrancy::apply_acrylic(&handle, Some(tint)).is_err() {
                let _ = window_vibrancy::apply_mica(&handle, Some(tint.0 < 128));
            }
        }
        #[cfg(target_os = "macos")]
        {
            let _ = tint;
            let _ = window_vibrancy::apply_vibrancy(
                &handle,
                window_vibrancy::NSVisualEffectMaterial::HudWindow,
                None,
                Some(16.0),
            );
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let _ = tint;
            let _ = std::any::type_name::<window_vibrancy::Error>();
        }

        let _ = platform.apply_rounded_corners(&handle);
    })
    .map(|_| Message::WindowPrepared)
}

fn timer_config_from_app(cfg: &AppConfig) -> TimerConfig {
    TimerConfig {
        focus_duration_mins: cfg.focus_duration_mins,
        short_break_mins: cfg.short_break_mins,
        long_break_mins: cfg.long_break_mins,
        max_flow_extension_mins: cfg.max_flow_extension_mins,
        auto_flow_extension: cfg.auto_flow_extension,
        long_break_interval: 4,
    }
}

fn map_db_rules(records: &[BlockRuleRecord]) -> Vec<BlockRule> {
    records
        .iter()
        .map(|r| BlockRule {
            kind: match r.rule_type {
                RuleType::Domain => RuleKind::Domain,
                RuleType::App => RuleKind::App,
            },
            pattern: r.pattern.clone(),
            mode: match r.list_mode {
                ListMode::Blacklist => RuleMode::Blacklist,
                ListMode::Allowlist => RuleMode::Allowlist,
            },
        })
        .collect()
}

fn apply_step(current: u64, delta: i64, min: u64, max: u64) -> u64 {
    let next = (current as i64).saturating_add(delta);
    let clamped = next.clamp(min as i64, max as i64);
    u64::try_from(clamped).unwrap_or(min)
}
