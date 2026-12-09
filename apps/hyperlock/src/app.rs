use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use global_hotkey::hotkey::HotKey;
use global_hotkey::GlobalHotKeyManager;
use iced::keyboard;
use iced::widget::text_input;
use iced::{clipboard, window, Color, Element, Point, Size, Subscription, Task};
use uuid::Uuid;

use hyperlock_config::{
    default_config_path, default_db_path, find_preset, validate_webhook_url, AppConfig,
    BlockRuleRecord, BubbleAnchor, BubblePlacement, Database, EndOfFocusAction, LanguagePreference,
    ListMode, NewBlockRule, NewFrictionLog, RuleMode as BlockingRuleMode, RuleType, SessionRecord,
    StartupState, StatePalette, StrictBreakBehavior, ThemeFamily, ThemeMode, ThemePreference,
};
use hyperlock_core::blocker::{
    can_unlock_level1, can_unlock_level2, can_unlock_level3, generate_challenge,
};
use hyperlock_core::{
    add_rule_exception_app, add_rule_exception_domain, append_note, attach_preset_to_rule,
    cancel_l3_unlock, compute_effective_block_set, compute_persistent_block_set,
    compute_quota_cycle_start, default_brain_dump_path, detach_preset_from_rule,
    evaluate_rule_mutation, evaluate_window_with_effective_blocks, expire_finished_detox_rules,
    find_allowlist_conflicts, normalize_app_target, normalize_domain_target, prune_expired_passes,
    quota_reset_hour, record_completed_focus_cycle, remove_rule_exception_app,
    remove_rule_exception_domain, request_l3_unlock, revoke_disallowed_passes_for_break,
    revoke_pass, revoke_passes_for_focus, rollover_all_quota_states, start_pass,
    validate_exception_addition, ActivePass, BlockDecision, BlockRule, BlockerEngine,
    EffectiveBlockSet, EndOfFocusMode, EvaluationContext, EventPayload, EventSink,
    ExceptionAddCheck, GuardDecision, HyperlockEvent, LockLevel, MultiEventSink, PassError,
    RuleKind, RuleMode, RuleMutation, RuleQuotaState,
    StrictBreakBehavior as CoreStrictBreakBehavior, TargetKind, TimerCommand, TimerConfig,
    TimerEngine, TimerEvent, TimerState,
};
use hyperlock_platform::{
    anchor_point_in_monitor, classify_presence, default_platform_provider, open_path_in_os,
    open_url_in_os, resolve_bubble_placement, resolve_startup_position, select_target_monitor,
    ActiveLockGuard, ChimeKind, OpenAppInfo, PlatformProvider, ServiceStatus, UserPresence,
};

use crate::blocking_ui::{
    apply_target_batch_to_rule, build_tray_quota_items, classify_rule_edit_mutation,
    effective_remaining_quota_secs, format_detox_remaining, format_target_batch_notice,
    EditorQuotaSourceKind, PendingRatchetAction, RatchetModalKind, RatchetModalState,
    RuleEditorDraft, RuleModeKind, TargetBatchReport,
};
use crate::diagnostics::{
    build_github_feedback_url, default_log_path, format_diagnostic_report, log_diagnostic,
    read_recent_logs,
};
use crate::i18n::{
    fmt_allowlist_conflict_notice, fmt_exception_added_notice, fmt_exception_removed_notice,
    fmt_focus_done_body, fmt_guard_deny_reason, fmt_pass_ended_notice, fmt_pass_error_notice,
    fmt_pass_started_notice, fmt_preset_attached_notice, fmt_preset_detached_notice, strings, Lang,
};
use crate::mqtt::{MqttBridgeEvent, MqttCommand, MqttConnectionState, MqttSink};
use crate::rules_io::{format_rules_csv, parse_rules_text};
use crate::subscriptions::{build_subscriptions, SubscriptionEvent, TrayAction};
use crate::theme::{ThemePalette, STRICT_WARNING_AMBER};
use crate::updater::{
    check_latest_release, current_release_tag_url, download_release_asset, launch_update_installer,
    UpdateStatus, REPO_RELEASES_URL,
};
use crate::views;
use crate::views::onboarding::{
    apply_onboarding_presets_to_config, OnboardingMode, OnboardingState, OnboardingStep,
    TourCycleSimState, ONBOARDING_HEIGHT, ONBOARDING_WIDTH,
};
use crate::views::transitions::{
    detect_state_transition, ActiveTransition, StateKind, FLOW_NUDGE_DURATION_MS,
    STRICT_REMINDER_DURATION_MS, STRICT_RESET_DURATION_MS,
};
use crate::webhooks::WebhookSink;
use crate::TrayMenuHandles;

const BUBBLE_WIDTH: f32 = 320.0;
const BUBBLE_HEIGHT: f32 = 52.0;
const CONFIGURATOR_WIDTH: f32 = 640.0;
const CONFIGURATOR_HEIGHT: f32 = 500.0;
const BUBBLE_MARGIN: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickPreset {
    Mins5,
    Mins15,
    Mins25,
    Mins45,
    Flow,
}

impl QuickPreset {
    const ALL: [Self; 5] = [
        Self::Mins5,
        Self::Mins15,
        Self::Mins25,
        Self::Mins45,
        Self::Flow,
    ];

    pub fn from_mins(mins: u64) -> Self {
        match mins {
            5 => Self::Mins5,
            15 => Self::Mins15,
            25 => Self::Mins25,
            _ => Self::Mins45,
        }
    }

    pub fn mins(self) -> Option<u64> {
        match self {
            Self::Mins5 => Some(5),
            Self::Mins15 => Some(15),
            Self::Mins25 => Some(25),
            Self::Mins45 => Some(45),
            Self::Flow => None,
        }
    }

    pub fn step(self, delta: i32) -> Self {
        let idx = Self::ALL.iter().position(|&p| p == self).unwrap_or(2) as isize;
        let len = Self::ALL.len() as isize;
        let next = (idx + (delta.signum() as isize)).rem_euclid(len) as usize;
        Self::ALL[next]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimelineSegment {
    #[default]
    Focus,
    ShortBreak,
    LongBreak,
    MaxFlow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConfigTab {
    #[default]
    Focus,
    Blocks,
    Appearance,
    Integrations,
    About,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum WebhookTestStatus {
    #[default]
    Idle,
    Sending,
    Success,
    Error(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateColorSlot {
    Focus,
    Flow,
    Break,
    Paused,
}

#[derive(Debug, Clone)]
pub enum Message {
    Subscription(SubscriptionEvent),
    DragWindow(window::Id),
    BubbleHovered(bool),
    DialStep(i32),
    TogglePin,
    OpenConfigurator,
    CloseConfigurator,
    SelectConfigTab(ConfigTab),
    ToggleShowSeconds,
    SelectLockLevel(LockLevel),
    StartSession,
    ExtendFiveMinutes,
    StopSession,
    FinishToBreak,
    ContinueFlow,
    SkipBreak,
    BrainDumpInputChanged(String),
    SubmitBrainDump,
    FrictionReasonChanged(String),
    FrictionChallengeChanged(String),
    FrictionChallengePasteBlocked,
    FrictionConfirmBypass,
    FrictionReturnToFocus,
    SelectTimelineSegment(TimelineSegment),
    StepSelectedTimelineSegment(i32),
    ResetTimelineToPomodoro,
    ConfigEndOfFocusChanged(EndOfFocusAction),
    ConfigToggleProportionalBreak,
    ConfigFlowtimeDivisorChanged(u32),
    ConfigToggleFlowNudge,
    ConfigFlowNudgeMinutesChanged(u32),
    ConfigToggleStrictBreakMode,
    ConfigStrictBreakBehaviorChanged(StrictBreakBehavior),
    ConfigTogglePassiveReadingAutoFlow,
    ConfigToggleCompletionSound,
    ConfigToggleCompletionNotification,
    PreviewCompletionChime,
    CompletionAlertDispatched,
    ConfigThemeFamilyChanged(ThemeFamily),
    ConfigThemeModeChanged(ThemeMode),
    ConfigLanguageChanged(LanguagePreference),
    ConfigStatePaletteChanged(StatePalette),
    ConfigCustomColorChanged(StateColorSlot, String),
    ConfigBubbleAnchorChanged(BubbleAnchor),
    ConfigToggleMagneticSnap,
    ConfigToggleAlwaysOnTopByDefault,
    ConfigToggleTransitionAnimations,
    ConfigWebhookToggleEnabled,
    ConfigWebhookUrlChanged(String),
    ConfigWebhookTokenChanged(String),
    ConfigWebhookToggleEvent(HyperlockEvent),
    SendWebhookTestEvent,
    WebhookTestCompleted(Result<(), String>),
    ConfigMqttToggleEnabled,
    ConfigMqttHostChanged(String),
    ConfigMqttPortChanged(String),
    ConfigMqttToggleTls,
    ConfigMqttUsernameChanged(String),
    ConfigMqttPasswordChanged(String),
    ConfigMqttBaseTopicChanged(String),
    ConfigMqttDiscoveryPrefixChanged(String),
    ConfigMqttDeviceIdChanged(String),
    TestMqttConnection,
    MqttTestCompleted(Result<(), String>),
    ToggleHotkeyCapture,
    ToggleManualHotkeyEdit,
    ConfigHotkeyChanged(String),
    SaveHotkeyConfig,
    ResetDefaults,
    NewRuleKindChanged(RuleKind),
    NewRulePatternChanged(String),
    AddRule,
    DeleteRule(String),
    RefreshOpenWindows,
    OpenWindowsRefreshed(Vec<OpenAppInfo>),
    RulesExported(Result<Option<PathBuf>, String>),
    CheckForUpdates,
    UpdatesChecked(UpdateStatus),
    DownloadAndInstallUpdate,
    UpdateDownloaded(Result<PathBuf, String>),
    InstallDownloadedUpdate,
    OpenConfigFolder,
    OpenDataFolder,
    OpenBrainDumpFile,
    OpenReleasesPage,
    OpenFeedbackIssue,
    CopyDiagnostics,
    OpenDiagnosticsLog,
    OpenPathInOs(PathBuf),
    ServiceStatusRefreshed(ServiceStatus),
    InstallWebBlockerService,
    UninstallWebBlockerService,
    ServiceActionCompleted(Result<ServiceStatus, String>),
    LocksActivated(Result<(), String>),
    LocksDeactivated(Result<(), String>),
    OrphanedHostsRecovered(Result<bool, String>),
    WindowPrepared,
    BubbleScaleFactorChanged(f32),
    DragSettleCheck(u64),
    SnapAnimationStep(u64, u8),
    PresenceSampled(UserPresence),
    StartQuotaPass(String),
    EndQuotaPass(String),
    BlockingMaintenanceTick,
    ToggleRuleExpanded(String),
    ToggleRuleEnabled(String, bool),
    DeleteBlockRule(String),
    ExtendDetoxRule24h(String),
    DismissBlocksNotice,
    OpenCreateRuleEditor,
    OpenEditRuleEditor(String),
    CloseRuleEditor,
    EditorNameChanged(String),
    EditorModeChanged(RuleModeKind),
    EditorLockLevelChanged(LockLevel),
    EditorDetoxHoursChanged(String),
    EditorDetoxPreset(u32),
    EditorQuotaSourceChanged(EditorQuotaSourceKind),
    EditorQuotaDailyMinsChanged(String),
    EditorQuotaPomodorosChanged(String),
    EditorQuotaRewardMinsChanged(String),
    EditorQuotaCapMinsChanged(String),
    EditorQuotaPassMinsChanged(String),
    EditorQuotaResetHourChanged(String),
    EditorQuotaAllowBreaksToggled(bool),
    EditorFocusIncludeBreaksToggled(bool),
    EditorInitialDomainsChanged(String),
    EditorInitialAppsChanged(String),
    EditorTogglePreset(&'static str),
    SaveRuleEditor,
    RuleTargetKindChanged(RuleKind),
    RuleTargetInputChanged(String),
    AddTargetsToRule(String),
    AddSingleAppToRule(String, String),
    AttachPresetToRule(String, &'static str),
    DetachPresetFromRule(String, String),
    RuleExceptionKindChanged(RuleKind),
    RuleExceptionInputChanged(String),
    AddExceptionToRule(String),
    RemoveExceptionFromRule(String, RuleKind, String),
    RuleDomainFilterChanged(String),
    ToggleRuleShowAllDomains,
    RemoveTargetFromRule(String, RuleKind, String),
    ImportTargetsToRule(String),
    RuleTargetsImported(String, Result<Option<String>, String>),
    ExportRuleTargets(String),
    RatchetPhraseChanged(String),
    RatchetPasteBlocked,
    RatchetConfirm,
    RatchetRequestL3Unlock,
    RatchetCancelL3Unlock(String),
    RatchetDismiss,
    DismissAllowlistNotice,
    OpenOnboardingReplay,
    OnboardingSelectSimState(TourCycleSimState),
    OnboardingTogglePreset(&'static str),
    OnboardingNext,
    OnboardingBack,
    OnboardingSkip,
    OnboardingFinish,
    OpenWhatsNew,
    DismissWhatsNewBanner,
}

#[derive(Debug, Clone, Copy)]
pub struct BubbleSnapAnimation {
    pub id: u64,
    pub start: Point,
    pub target: Point,
    pub final_placement: BubblePlacement,
    pub anchor_hint: BubbleAnchor,
    pub total_steps: u8,
}

#[derive(Debug, Clone, Default)]
pub struct FrictionState {
    pub target: String,
    pub elapsed_secs: u64,
    pub reason_input: String,
    pub challenge: String,
    pub challenge_input: String,
    pub paste_blocked_notice: bool,
    pub pending_stop: bool,
}

pub struct HyperlockApp {
    pub config: AppConfig,
    pub db: Database,
    pub timer: TimerEngine,
    pub blocker: BlockerEngine,
    pub rules: Vec<BlockRule>,
    pub platform: Arc<dyn PlatformProvider>,
    pub lock_guard: Arc<ActiveLockGuard>,
    pub hotkey_manager: Option<GlobalHotKeyManager>,
    pub registered_hotkey: Option<HotKey>,

    pub palette: ThemePalette,

    pub bubble_window: Option<window::Id>,
    pub bubble_visible: bool,
    pub bubble_hovered: bool,
    pub bubble_shown_at: Option<Instant>,
    pub bubble_hidden_by_blur_at: Option<Instant>,
    pub bubble_scale_factor: f32,
    pub bubble_position: Option<Point>,
    pub bubble_drag_seq: u64,
    pub bubble_snap_anim: Option<BubbleSnapAnimation>,
    pub last_programmatic_bubble_move: Option<(Point, Instant)>,
    pub bubble_drag_active: bool,
    pub is_pinned: bool,

    pub configurator_window: Option<window::Id>,
    pub config_tab: ConfigTab,
    pub friction_window: Option<window::Id>,
    pub braindump_window: Option<window::Id>,
    pub onboarding_window: Option<window::Id>,
    pub onboarding: Option<OnboardingState>,
    pub has_unseen_update: bool,

    pub quick_preset: QuickPreset,
    pub selected_focus_mins: u64,
    pub selected_timeline_segment: TimelineSegment,
    pub task_intent: String,
    pub active_session_id: Option<String>,
    pub last_valid_activity_at: Option<Instant>,
    pub bypassed_grace: Option<(String, Instant)>,

    pub status_banner: Option<String>,
    pub banner_expires_at: Option<Instant>,
    pub braindump_input: String,
    pub friction: FrictionState,

    pub capturing_hotkey: bool,
    pub manual_hotkey_edit: bool,

    pub new_rule_kind: RuleKind,
    pub new_rule_pattern: String,
    pub allowlist_conflict_notice: Option<String>,

    pub open_windows: Vec<OpenAppInfo>,
    pub refreshing_open_windows: bool,
    pub service_status: ServiceStatus,
    pub service_action_in_progress: bool,
    pub update_status: UpdateStatus,
    pub last_notified_update_tag: Option<String>,
    pub auto_install_on_download: bool,
    pub active_transition: Option<ActiveTransition>,
    pub strict_break_notice_until: Option<Instant>,
    pub strict_reminder_notice_until: Option<Instant>,
    pub flow_nudge_notice_until: Option<Instant>,
    pub flow_nudge_minutes_shown: u32,
    pub last_presence: UserPresence,
    pub presence_poll_in_flight: bool,
    pub last_presence_poll_at: Option<Instant>,
    pub tray_handles: Option<TrayMenuHandles>,
    pub event_sink: Arc<MultiEventSink>,
    pub webhook_sink: Arc<WebhookSink>,
    pub webhook_test_status: WebhookTestStatus,
    pub mqtt_sink: Arc<MqttSink>,
    pub mqtt_connection_state: MqttConnectionState,
    pub mqtt_port_input: String,
    pub mqtt_test_status: WebhookTestStatus,
    pub quota_states: HashMap<String, RuleQuotaState>,
    pub active_passes: Vec<ActivePass>,
    pub expanded_rule_id: Option<String>,
    pub rule_editor: Option<RuleEditorDraft>,
    pub ratchet_modal: Option<RatchetModalState>,
    pub blocks_notice: Option<String>,
    pub rule_target_kind: RuleKind,
    pub rule_target_input: String,
    pub rule_exception_kind: RuleKind,
    pub rule_exception_input: String,
    pub rule_domain_filter: String,
    pub rule_show_all_domains: bool,
}

impl HyperlockApp {
    pub fn initialize(
        hotkey_manager: Option<GlobalHotKeyManager>,
        registered_hotkey: Option<HotKey>,
        tray_handles: Option<TrayMenuHandles>,
    ) -> (Self, Task<Message>) {
        let mut status_banner: Option<String> = None;

        let (mut config, mut config_dirty, startup_state) =
            match AppConfig::load_or_init_for_version(env!("CARGO_PKG_VERSION")) {
                Ok(triple) => triple,
                Err(err) => {
                    status_banner = Some(format!("Config por defecto ({err})"));
                    let mut fallback = AppConfig::default();
                    fallback.migrate_legacy_blocks();
                    (
                        fallback,
                        false,
                        StartupState {
                            show_onboarding: false,
                            has_unseen_update: false,
                        },
                    )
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
        let should_seed_from_db = config
            .default_focus_rule()
            .is_some_and(|r| r.domains.is_empty() && r.apps.is_empty())
            && !db_rules.is_empty();
        if should_seed_from_db {
            let (domains, apps) = extract_blacklist_targets(&db_rules);
            if !domains.is_empty() || !apps.is_empty() {
                config.sync_default_focus_targets(&domains, &apps, default_lock);
                config_dirty = true;
            }
        }
        let now_utc = now_utc_secs();
        let local_offset = local_utc_offset_secs();
        if !expire_finished_detox_rules(&mut config.block_rules, now_utc).is_empty() {
            config_dirty = true;
        }
        if config_dirty {
            let _ = config.save();
        }

        let mut quota_states = db.load_quota_states().unwrap_or_default();
        let mut active_passes = db.load_active_passes().unwrap_or_default();
        let expired_startup_passes = prune_expired_passes(&mut active_passes, now_utc);
        for id in &expired_startup_passes {
            let _ = db.delete_active_pass(id);
        }
        let rolled_startup = rollover_all_quota_states(
            &config.block_rules,
            &mut quota_states,
            now_utc,
            local_offset,
        );
        for id in &rolled_startup {
            if let Some(st) = quota_states.get(id) {
                let _ = db.upsert_quota_state(st);
            }
        }

        let webhook_sink = Arc::new(WebhookSink::new(config.integrations.webhook.clone()));
        let mqtt_sink = Arc::new(MqttSink::new(config.integrations.mqtt.clone()));
        let mqtt_connection_state = mqtt_sink.connection_state();
        let mqtt_port_input = config.integrations.mqtt.port.to_string();
        let event_sink = Arc::new(MultiEventSink::new(vec![
            Arc::clone(&webhook_sink) as Arc<dyn EventSink>,
            Arc::clone(&mqtt_sink) as Arc<dyn EventSink>,
        ]));
        let timer = TimerEngine::new(timer_config_from_app(&config), default_lock)
            .with_event_sink(Arc::clone(&event_sink) as Arc<dyn EventSink>);

        let platform: Arc<dyn PlatformProvider> = Arc::from(default_platform_provider());
        let _ = platform.configure_resident_app();
        if let Err(err) = platform.recover_pending_dnd() {
            eprintln!("[hyperlock] recover_pending_dnd failed: {err}");
            log_diagnostic("dnd", &format!("recover_pending_dnd failed: {err}"));
            status_banner = Some(format!("Recuperación de silencio: {err}"));
        }
        let palette = ThemePalette::resolve(
            config.theme,
            config.effective_theme_mode(),
            config.state_palette,
            &config.custom_state_colors,
        );

        let lock_guard = Arc::new(ActiveLockGuard::new(platform.clone()));
        lock_guard.set_persistent_rules(config.block_rules.clone());
        if let Err(err) = ActiveLockGuard::install_ctrlc_handler(&lock_guard) {
            status_banner = Some(err);
        }

        let startup_effective = compute_effective_block_set(
            &config.block_rules,
            &EvaluationContext::idle(now_utc),
            &active_passes,
        );

        let quick_preset = QuickPreset::from_mins(config.focus_duration_mins);
        let selected_focus_mins = config.focus_duration_mins;
        let banner_expires_at = status_banner
            .as_ref()
            .map(|_| Instant::now() + Duration::from_secs(4));

        let initial_pinned = config.always_on_top_by_default;

        let mut app = Self {
            config,
            db,
            timer,
            blocker,
            rules,
            platform,
            lock_guard,
            hotkey_manager,
            registered_hotkey,
            palette,
            bubble_window: None,
            bubble_visible: false,
            bubble_hovered: false,
            bubble_shown_at: None,
            bubble_hidden_by_blur_at: None,
            bubble_scale_factor: 1.0,
            bubble_position: None,
            bubble_drag_seq: 0,
            bubble_snap_anim: None,
            last_programmatic_bubble_move: None,
            bubble_drag_active: false,
            is_pinned: initial_pinned,
            configurator_window: None,
            config_tab: ConfigTab::Focus,
            friction_window: None,
            braindump_window: None,
            onboarding_window: None,
            onboarding: None,
            has_unseen_update: startup_state.has_unseen_update,
            quick_preset,
            selected_focus_mins,
            selected_timeline_segment: TimelineSegment::Focus,
            task_intent: String::new(),
            active_session_id: None,
            last_valid_activity_at: None,
            bypassed_grace: None,
            status_banner,
            banner_expires_at,
            braindump_input: String::new(),
            friction: FrictionState::default(),
            capturing_hotkey: false,
            manual_hotkey_edit: false,
            new_rule_kind: RuleKind::Domain,
            new_rule_pattern: String::new(),
            allowlist_conflict_notice: None,
            open_windows: Vec::new(),
            refreshing_open_windows: false,
            service_status: ServiceStatus::NotInstalled,
            service_action_in_progress: false,
            update_status: UpdateStatus::Checking,
            last_notified_update_tag: None,
            auto_install_on_download: false,
            active_transition: None,
            strict_break_notice_until: None,
            strict_reminder_notice_until: None,
            flow_nudge_notice_until: None,
            flow_nudge_minutes_shown: 0,
            last_presence: UserPresence::Active,
            presence_poll_in_flight: false,
            last_presence_poll_at: None,
            tray_handles,
            event_sink,
            webhook_sink,
            webhook_test_status: WebhookTestStatus::Idle,
            mqtt_sink,
            mqtt_connection_state,
            mqtt_port_input,
            mqtt_test_status: WebhookTestStatus::Idle,
            quota_states,
            active_passes,
            expanded_rule_id: None,
            rule_editor: None,
            ratchet_modal: None,
            blocks_notice: None,
            rule_target_kind: RuleKind::Domain,
            rule_target_input: String::new(),
            rule_exception_kind: RuleKind::Domain,
            rule_exception_input: String::new(),
            rule_domain_filter: String::new(),
            rule_show_all_domains: false,
        };

        app.sync_tray_quota_menu();
        let open_task = if startup_state.show_onboarding {
            app.open_onboarding_window(OnboardingMode::FirstRun)
        } else {
            app.open_bubble_window()
        };
        let update_task = spawn_update_check();
        let service_task = spawn_service_status_check(Arc::clone(&app.platform));
        let hosts_recovery_task =
            spawn_startup_reconcile(Arc::clone(&app.lock_guard), startup_effective);
        (
            app,
            Task::batch([open_task, update_task, service_task, hosts_recovery_task]),
        )
    }

    pub fn lang(&self) -> Lang {
        Lang::resolve(self.config.language)
    }

    pub fn is_strict_break_notice_active(&self) -> bool {
        self.strict_break_notice_until
            .map(|until| Instant::now() < until)
            .unwrap_or(false)
    }

    pub fn is_strict_reminder_notice_active(&self) -> bool {
        self.strict_reminder_notice_until
            .map(|until| Instant::now() < until)
            .unwrap_or(false)
    }

    pub fn is_flow_nudge_notice_active(&self) -> bool {
        self.flow_nudge_notice_until
            .map(|until| Instant::now() < until)
            .unwrap_or(false)
    }

    pub fn idle_clock_label(&self) -> String {
        if self.quick_preset == QuickPreset::Flow {
            strings(self.lang()).bubble_flow_infinity.to_string()
        } else if self.config.show_seconds {
            format!("{:02}:00", self.selected_focus_mins)
        } else {
            format!("{}m", self.selected_focus_mins)
        }
    }

    pub fn title(&self, window_id: window::Id) -> String {
        let s = strings(self.lang());
        if Some(window_id) == self.bubble_window {
            s.title_bubble.to_string()
        } else if Some(window_id) == self.configurator_window {
            s.title_config.to_string()
        } else if Some(window_id) == self.friction_window {
            s.title_friction.to_string()
        } else if Some(window_id) == self.braindump_window {
            s.title_braindump.to_string()
        } else if Some(window_id) == self.onboarding_window {
            s.title_onboarding.to_string()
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

    fn should_watch_windows(&self) -> bool {
        if self.timer.is_lock_active() {
            return true;
        }
        let now_utc = now_utc_secs();
        let has_active_detox = self.config.block_rules.iter().any(|r| {
            r.enabled
                && matches!(
                    r.mode,
                    BlockingRuleMode::Detox { ends_at_utc } if now_utc < ends_at_utc
                )
        });
        if !self.active_passes.is_empty() || has_active_detox {
            return true;
        }
        let effective = compute_effective_block_set(
            &self.config.block_rules,
            &self.evaluation_context(),
            &self.active_passes,
        );
        !effective.apps.is_empty()
    }

    fn has_blocking_maintenance(&self) -> bool {
        if !self.active_passes.is_empty() {
            return true;
        }
        self.config.block_rules.iter().any(|r| {
            r.enabled
                && matches!(
                    r.mode,
                    BlockingRuleMode::Detox { .. } | BlockingRuleMode::Quota { .. }
                )
        })
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let has_l2_friction = matches!(
            self.ratchet_modal.as_ref().map(|m| &m.kind),
            Some(RatchetModalKind::FrictionL2 { .. })
        );
        let configurator_live_tick = self.configurator_window.is_some()
            && (has_l2_friction
                || (self.config_tab == ConfigTab::Blocks && !self.active_passes.is_empty()));
        build_subscriptions(
            self.should_watch_windows(),
            self.has_blocking_maintenance(),
            configurator_live_tick,
            self.capturing_hotkey,
            self.active_transition.is_some(),
        )
        .map(Message::Subscription)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Subscription(sub) => self.handle_subscription(sub),
            Message::DragWindow(id) => {
                if Some(id) == self.bubble_window {
                    self.bubble_snap_anim = None;
                    self.bubble_drag_active = true;
                    self.bubble_drag_seq = self.bubble_drag_seq.wrapping_add(1);
                }
                window::drag(id)
            }
            Message::BubbleHovered(hovered) => {
                self.bubble_hovered = hovered;
                Task::none()
            }
            Message::DialStep(delta) => {
                let next = self.quick_preset.step(delta);
                self.quick_preset = next;
                if let Some(mins) = next.mins() {
                    self.selected_focus_mins = mins;
                }
                Task::none()
            }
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
                self.capturing_hotkey = false;
                if let Some(id) = self.configurator_window.take() {
                    window::close(id)
                } else {
                    Task::none()
                }
            }
            Message::SelectConfigTab(tab) => {
                self.config_tab = tab;
                if tab != ConfigTab::Appearance {
                    self.capturing_hotkey = false;
                }
                if tab == ConfigTab::Blocks {
                    let mut tasks = vec![spawn_service_status_check(Arc::clone(&self.platform))];
                    if self.open_windows.is_empty() {
                        tasks.push(self.spawn_refresh_open_windows());
                    }
                    return Task::batch(tasks);
                }
                Task::none()
            }
            Message::ToggleShowSeconds => {
                self.config.show_seconds = !self.config.show_seconds;
                let _ = self.config.save();
                Task::none()
            }
            Message::SelectLockLevel(level) => {
                self.timer.set_lock_level(level);
                self.config.default_lock_level = level.as_u8();
                if let Some(rule) = self.config.default_focus_rule_mut() {
                    rule.lock_level = level;
                }
                self.lock_guard
                    .set_persistent_rules(self.config.block_rules.clone());
                let _ = self.config.save();
                Task::none()
            }
            Message::StartSession => self.start_session(),
            Message::ExtendFiveMinutes => {
                self.timer
                    .handle(TimerCommand::ExtendMinutes { extra_mins: 5 });
                Task::none()
            }
            Message::StopSession => {
                if should_require_friction_on_stop(self.timer.state()) {
                    let challenge = if self.timer.lock_level() == LockLevel::Level2 {
                        generate_challenge()
                    } else {
                        String::new()
                    };
                    self.friction = FrictionState {
                        target: strings(self.lang()).friction_stop_target.to_string(),
                        elapsed_secs: 0,
                        reason_input: String::new(),
                        challenge,
                        challenge_input: String::new(),
                        paste_blocked_notice: false,
                        pending_stop: true,
                    };
                    return self.open_friction_window();
                }
                self.stop_session_direct()
            }
            Message::FinishToBreak => {
                let prev_state = self.timer.state().clone();
                if let Some(TimerEvent::EnteredBreak(_)) =
                    self.timer.handle(TimerCommand::FinishToBreak)
                {
                    self.evaluate_transition(&prev_state);
                    self.bubble_hovered = false;
                    self.strict_break_notice_until = None;
                    self.strict_reminder_notice_until = None;
                    self.flow_nudge_notice_until = None;
                    self.last_presence = UserPresence::Active;
                    self.revoke_passes_disallowed_for_break();
                    return self.release_locks_and_close_friction();
                }
                Task::none()
            }
            Message::ContinueFlow => {
                let prev_state = self.timer.state().clone();
                self.last_presence = UserPresence::Active;
                self.last_presence_poll_at = None;
                self.timer.handle(TimerCommand::ContinueFlow);
                self.evaluate_transition(&prev_state);
                self.bubble_hovered = false;
                self.revoke_all_passes_for_focus();
                Task::none()
            }
            Message::SkipBreak => {
                let prev_state = self.timer.state().clone();
                if let Some(TimerEvent::ReturnedToIdle) = self.timer.handle(TimerCommand::SkipBreak)
                {
                    self.evaluate_transition(&prev_state);
                    self.strict_break_notice_until = None;
                    self.strict_reminder_notice_until = None;
                    self.flow_nudge_notice_until = None;
                    self.last_presence = UserPresence::Active;
                    return self.finish_active_session();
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
                    self.set_status_banner(format!("{err}"));
                } else if !note.trim().is_empty() {
                    self.event_sink.emit(EventPayload::new(
                        HyperlockEvent::BrainDumpSaved,
                        self.timer.current_phase(),
                        self.timer.current_block_index(),
                        0,
                    ));
                    self.set_status_banner(strings(self.lang()).banner_brain_dump_saved);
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
                if next_len > prev_len + 4 {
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
            Message::SelectTimelineSegment(seg) => {
                self.selected_timeline_segment = seg;
                Task::none()
            }
            Message::StepSelectedTimelineSegment(dir) => {
                let sign = i64::from(dir.signum());
                match self.selected_timeline_segment {
                    TimelineSegment::Focus => {
                        self.config.focus_duration_mins =
                            apply_step(self.config.focus_duration_mins, sign * 5, 5, 180);
                        self.selected_focus_mins = self.config.focus_duration_mins;
                        self.quick_preset = QuickPreset::from_mins(self.config.focus_duration_mins);
                    }
                    TimelineSegment::ShortBreak => {
                        self.config.short_break_mins =
                            step_short_break_mins(self.config.short_break_mins, dir);
                    }
                    TimelineSegment::LongBreak => {
                        self.config.long_break_mins =
                            apply_step(self.config.long_break_mins, sign * 5, 5, 90);
                    }
                    TimelineSegment::MaxFlow => {
                        self.config.max_flow_extension_mins =
                            apply_step(self.config.max_flow_extension_mins, sign * 15, 15, 180);
                    }
                }
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ResetTimelineToPomodoro => {
                self.config.apply_pomodoro_preset();
                self.selected_focus_mins = self.config.focus_duration_mins;
                self.quick_preset = QuickPreset::from_mins(self.config.focus_duration_mins);
                self.sync_config_to_timer();
                self.set_status_banner(strings(self.lang()).banner_pomodoro_reset);
                Task::none()
            }
            Message::ConfigEndOfFocusChanged(action) => {
                self.config.end_of_focus = action;
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigToggleProportionalBreak => {
                self.config.proportional_break_enabled = !self.config.proportional_break_enabled;
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigFlowtimeDivisorChanged(divisor) => {
                self.config.flowtime_break_divisor = divisor.clamp(3, 5);
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigToggleFlowNudge => {
                self.config.flow_nudge_enabled = !self.config.flow_nudge_enabled;
                if !self.config.flow_nudge_enabled {
                    self.flow_nudge_notice_until = None;
                }
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigFlowNudgeMinutesChanged(mins) => {
                self.config.flow_nudge_minutes = mins.clamp(1, 180);
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigToggleStrictBreakMode => {
                self.config.strict_break_mode = !self.config.strict_break_mode;
                self.strict_break_notice_until = None;
                self.strict_reminder_notice_until = None;
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigStrictBreakBehaviorChanged(behavior) => {
                self.config.strict_break_behavior = behavior;
                self.strict_break_notice_until = None;
                self.strict_reminder_notice_until = None;
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigTogglePassiveReadingAutoFlow => {
                self.config.passive_reading_auto_flow = !self.config.passive_reading_auto_flow;
                if !self.config.passive_reading_auto_flow {
                    self.last_presence = UserPresence::Active;
                }
                self.sync_config_to_timer();
                Task::none()
            }
            Message::ConfigToggleCompletionSound => {
                self.config.completion_sound_enabled = !self.config.completion_sound_enabled;
                let _ = self.config.save();
                Task::none()
            }
            Message::ConfigToggleCompletionNotification => {
                self.config.completion_notification_enabled =
                    !self.config.completion_notification_enabled;
                let _ = self.config.save();
                Task::none()
            }
            Message::PreviewCompletionChime => spawn_completion_alert(
                Arc::clone(&self.platform),
                Some(ChimeKind::FocusComplete),
                None,
            ),
            Message::CompletionAlertDispatched => Task::none(),
            Message::ConfigThemeFamilyChanged(family) => {
                let mode = self.config.effective_theme_mode();
                self.config.theme = ThemePreference::from_family_and_mode(family, mode);
                self.config.theme_mode = Some(mode);
                let _ = self.config.save();
                self.refresh_palette();
                Task::none()
            }
            Message::ConfigThemeModeChanged(mode) => {
                let family = self.config.theme.family();
                self.config.theme_mode = Some(mode);
                self.config.theme = ThemePreference::from_family_and_mode(family, mode);
                let _ = self.config.save();
                self.refresh_palette();
                Task::none()
            }
            Message::ConfigLanguageChanged(pref) => {
                self.config.language = pref;
                let _ = self.config.save();
                if let Some(handles) = &self.tray_handles {
                    handles.apply_lang(self.lang());
                }
                self.sync_tray_quota_menu();
                Task::none()
            }
            Message::ConfigStatePaletteChanged(pal) => {
                self.config.state_palette = pal;
                let _ = self.config.save();
                self.refresh_palette();
                Task::none()
            }
            Message::ConfigCustomColorChanged(slot, value) => {
                match slot {
                    StateColorSlot::Focus => self.config.custom_state_colors.focus = value,
                    StateColorSlot::Flow => self.config.custom_state_colors.flow = value,
                    StateColorSlot::Break => self.config.custom_state_colors.break_color = value,
                    StateColorSlot::Paused => self.config.custom_state_colors.paused = value,
                }
                let _ = self.config.save();
                self.refresh_palette();
                Task::none()
            }
            Message::ConfigBubbleAnchorChanged(anchor) => {
                let placement = BubblePlacement::Anchor(anchor);
                self.config.bubble_anchor = anchor;
                self.config.bubble_placement = placement;
                let _ = self.config.save();

                if let Some(id) = self.bubble_window {
                    let monitors = self.platform.list_monitor_work_areas();
                    if monitors.is_empty() {
                        return Task::batch([
                            window::get_scale_factor(id).map(Message::BubbleScaleFactorChanged),
                            self.sync_bubble_geometry(),
                        ]);
                    }
                    let current_pos = self.bubble_position.unwrap_or_else(|| {
                        let startup = resolve_startup_position(
                            &placement,
                            (BUBBLE_WIDTH, BUBBLE_HEIGHT),
                            &monitors,
                            self.config.edge_margin_px,
                        );
                        Point::new(startup.0, startup.1)
                    });
                    if let Some(monitor) = select_target_monitor(
                        (current_pos.x, current_pos.y),
                        (BUBBLE_WIDTH, BUBBLE_HEIGHT),
                        &monitors,
                    ) {
                        let (tx, ty) = anchor_point_in_monitor(
                            anchor,
                            monitor,
                            (BUBBLE_WIDTH, BUBBLE_HEIGHT),
                            self.config.edge_margin_px,
                        );
                        let target = Point::new(tx, ty);
                        if self.bubble_visible {
                            return Task::batch([
                                window::get_scale_factor(id).map(Message::BubbleScaleFactorChanged),
                                self.start_snap_animation(current_pos, target, placement, anchor),
                            ]);
                        }
                        return Task::batch([
                            window::get_scale_factor(id).map(Message::BubbleScaleFactorChanged),
                            self.move_bubble_programmatic(id, target),
                        ]);
                    }
                }
                Task::none()
            }
            Message::ConfigToggleMagneticSnap => {
                self.config.magnetic_snap = !self.config.magnetic_snap;
                let _ = self.config.save();
                self.set_status_banner(strings(self.lang()).footer_autosaved);
                Task::none()
            }
            Message::ConfigToggleAlwaysOnTopByDefault => {
                let next = !self.config.always_on_top_by_default;
                self.config.always_on_top_by_default = next;
                self.is_pinned = next;
                let _ = self.config.save();
                self.set_status_banner(strings(self.lang()).footer_autosaved);
                if let Some(id) = self.bubble_window {
                    let level = if self.is_pinned {
                        window::Level::AlwaysOnTop
                    } else {
                        window::Level::Normal
                    };
                    return window::change_level(id, level);
                }
                Task::none()
            }
            Message::ConfigToggleTransitionAnimations => {
                self.config.transition_animations_enabled =
                    !self.config.transition_animations_enabled;
                if !self.config.transition_animations_enabled {
                    self.active_transition = None;
                }
                let _ = self.config.save();
                self.set_status_banner(strings(self.lang()).footer_autosaved);
                Task::none()
            }
            Message::ConfigWebhookToggleEnabled => {
                self.config.integrations.webhook.enabled =
                    !self.config.integrations.webhook.enabled;
                self.webhook_sink
                    .update_config(self.config.integrations.webhook.clone());
                let _ = self.config.save();
                Task::none()
            }
            Message::ConfigWebhookUrlChanged(url) => {
                self.config.integrations.webhook.url = url;
                self.webhook_test_status = WebhookTestStatus::Idle;
                self.webhook_sink
                    .update_config(self.config.integrations.webhook.clone());
                let _ = self.config.save();
                Task::none()
            }
            Message::ConfigWebhookTokenChanged(token) => {
                self.config.integrations.webhook.auth_header =
                    if token.is_empty() { None } else { Some(token) };
                self.webhook_test_status = WebhookTestStatus::Idle;
                self.webhook_sink
                    .update_config(self.config.integrations.webhook.clone());
                let _ = self.config.save();
                Task::none()
            }
            Message::ConfigWebhookToggleEvent(ev) => {
                let name = ev.as_str();
                let next = !self.config.integrations.webhook.allows_event(name);
                self.config
                    .integrations
                    .webhook
                    .set_event_enabled(name, next);
                self.webhook_sink
                    .update_config(self.config.integrations.webhook.clone());
                let _ = self.config.save();
                Task::none()
            }
            Message::SendWebhookTestEvent => {
                if validate_webhook_url(&self.config.integrations.webhook.url).is_err() {
                    self.webhook_test_status =
                        WebhookTestStatus::Error(strings(self.lang()).wh_url_invalid.to_string());
                    return Task::none();
                }
                self.webhook_test_status = WebhookTestStatus::Sending;
                let sink = Arc::clone(&self.webhook_sink);
                sink.update_config(self.config.integrations.webhook.clone());
                Task::perform(
                    async move {
                        match tokio::task::spawn_blocking(move || sink.send_test_event()).await {
                            Ok(res) => res,
                            Err(err) => Err(format!("{err}")),
                        }
                    },
                    Message::WebhookTestCompleted,
                )
            }
            Message::WebhookTestCompleted(res) => {
                self.webhook_test_status = match res {
                    Ok(()) => WebhookTestStatus::Success,
                    Err(err) => WebhookTestStatus::Error(err),
                };
                Task::none()
            }
            Message::ConfigMqttToggleEnabled => {
                self.config.integrations.mqtt.enabled = !self.config.integrations.mqtt.enabled;
                self.sync_mqtt_config();
                let _ = self.config.save();
                Task::none()
            }
            Message::ConfigMqttHostChanged(host) => {
                self.config.integrations.mqtt.host = host;
                self.mqtt_test_status = WebhookTestStatus::Idle;
                self.sync_mqtt_config();
                let _ = self.config.save();
                Task::none()
            }
            Message::ConfigMqttPortChanged(port_raw) => {
                self.mqtt_port_input = port_raw
                    .chars()
                    .filter(|c| c.is_ascii_digit())
                    .take(5)
                    .collect();
                if let Ok(port) = self.mqtt_port_input.parse::<u16>() {
                    if port > 0 {
                        self.config.integrations.mqtt.port = port;
                        self.mqtt_test_status = WebhookTestStatus::Idle;
                        self.sync_mqtt_config();
                        let _ = self.config.save();
                    }
                }
                Task::none()
            }
            Message::ConfigMqttToggleTls => {
                self.config.integrations.mqtt.use_tls = !self.config.integrations.mqtt.use_tls;
                self.mqtt_test_status = WebhookTestStatus::Idle;
                self.sync_mqtt_config();
                let _ = self.config.save();
                Task::none()
            }
            Message::ConfigMqttUsernameChanged(user) => {
                self.config.integrations.mqtt.username =
                    if user.is_empty() { None } else { Some(user) };
                self.mqtt_test_status = WebhookTestStatus::Idle;
                self.sync_mqtt_config();
                let _ = self.config.save();
                Task::none()
            }
            Message::ConfigMqttPasswordChanged(pass) => {
                self.config.integrations.mqtt.password =
                    if pass.is_empty() { None } else { Some(pass) };
                self.mqtt_test_status = WebhookTestStatus::Idle;
                self.sync_mqtt_config();
                let _ = self.config.save();
                Task::none()
            }
            Message::ConfigMqttBaseTopicChanged(topic) => {
                self.config.integrations.mqtt.base_topic = topic;
                self.mqtt_test_status = WebhookTestStatus::Idle;
                self.sync_mqtt_config();
                let _ = self.config.save();
                Task::none()
            }
            Message::ConfigMqttDiscoveryPrefixChanged(prefix) => {
                self.config.integrations.mqtt.discovery_prefix = prefix;
                self.mqtt_test_status = WebhookTestStatus::Idle;
                self.sync_mqtt_config();
                let _ = self.config.save();
                Task::none()
            }
            Message::ConfigMqttDeviceIdChanged(device_id) => {
                self.config.integrations.mqtt.device_id = device_id;
                self.mqtt_test_status = WebhookTestStatus::Idle;
                self.sync_mqtt_config();
                let _ = self.config.save();
                Task::none()
            }
            Message::TestMqttConnection => {
                if self.config.integrations.mqtt.host.trim().is_empty() {
                    self.mqtt_test_status = WebhookTestStatus::Error(
                        strings(self.lang()).mqtt_host_invalid.to_string(),
                    );
                    return Task::none();
                }
                self.mqtt_test_status = WebhookTestStatus::Sending;
                let sink = Arc::clone(&self.mqtt_sink);
                sink.apply_config(self.config.integrations.mqtt.clone());
                Task::perform(
                    async move {
                        match tokio::task::spawn_blocking(move || sink.test_connection()).await {
                            Ok(res) => res,
                            Err(err) => Err(format!("{err}")),
                        }
                    },
                    Message::MqttTestCompleted,
                )
            }
            Message::MqttTestCompleted(res) => {
                self.mqtt_test_status = match res {
                    Ok(()) => WebhookTestStatus::Success,
                    Err(err) => WebhookTestStatus::Error(err),
                };
                Task::none()
            }
            Message::ToggleHotkeyCapture => {
                self.capturing_hotkey = !self.capturing_hotkey;
                if self.capturing_hotkey {
                    self.manual_hotkey_edit = false;
                }
                Task::none()
            }
            Message::ToggleManualHotkeyEdit => {
                self.manual_hotkey_edit = !self.manual_hotkey_edit;
                if self.manual_hotkey_edit {
                    self.capturing_hotkey = false;
                }
                Task::none()
            }
            Message::ConfigHotkeyChanged(val) => {
                self.config.brain_dump_hotkey = val;
                Task::none()
            }
            Message::SaveHotkeyConfig => {
                let candidate = self.config.brain_dump_hotkey.trim().to_string();
                self.apply_and_save_hotkey(&candidate);
                Task::none()
            }
            Message::ResetDefaults => self.reset_defaults(),
            Message::NewRuleKindChanged(kind) => {
                self.new_rule_kind = kind;
                Task::none()
            }
            Message::NewRulePatternChanged(pat) => {
                self.new_rule_pattern = pat;
                Task::none()
            }
            Message::AddRule => {
                let raw = self.new_rule_pattern.trim().to_string();
                let kind = self.new_rule_kind;
                let normalized_opt = match kind {
                    RuleKind::App => normalize_app_target(&raw),
                    RuleKind::Domain => normalize_domain_target(&raw),
                };
                if let Some(clean_target) = normalized_opt {
                    if let Err(err) = self.insert_rule(kind, &clean_target, RuleMode::Allowlist) {
                        self.set_status_banner(format!("Regla inválida: {err}"));
                    } else {
                        self.new_rule_pattern.clear();
                        self.reload_rules();
                        let conflicts = find_allowlist_conflicts(
                            kind,
                            &clean_target,
                            &self.config.block_rules,
                            now_utc_secs(),
                        );
                        if !conflicts.is_empty() {
                            let notice = fmt_allowlist_conflict_notice(
                                self.lang(),
                                &clean_target,
                                &conflicts,
                            );
                            self.allowlist_conflict_notice = Some(notice.clone());
                            self.set_status_banner(notice);
                        } else {
                            self.allowlist_conflict_notice = None;
                        }
                        return self.reconcile_effective_blocks();
                    }
                }
                Task::none()
            }
            Message::DeleteRule(pattern) => {
                let _ = self.db.delete_block_rule_by_pattern(&pattern);
                self.allowlist_conflict_notice = None;
                self.reload_rules();
                self.reconcile_effective_blocks()
            }
            Message::DismissAllowlistNotice => {
                self.allowlist_conflict_notice = None;
                Task::none()
            }
            Message::RefreshOpenWindows => self.spawn_refresh_open_windows(),
            Message::OpenWindowsRefreshed(apps) => {
                self.refreshing_open_windows = false;
                self.open_windows = apps;
                Task::none()
            }
            Message::RulesExported(res) => {
                match res {
                    Ok(Some(_)) => {
                        self.set_status_banner(strings(self.lang()).banner_rules_exported)
                    }
                    Ok(None) => {}
                    Err(err) => self.set_status_banner(err),
                }
                Task::none()
            }
            Message::CheckForUpdates => {
                if !matches!(self.update_status, UpdateStatus::Downloading(_)) {
                    self.update_status = UpdateStatus::Checking;
                    return spawn_update_check();
                }
                Task::none()
            }
            Message::UpdatesChecked(status) => {
                if matches!(
                    self.update_status,
                    UpdateStatus::Downloading(_) | UpdateStatus::Downloaded { .. }
                ) {
                    return Task::none();
                }
                let notify_info = match &status {
                    UpdateStatus::Available(info)
                        if self.last_notified_update_tag.as_deref() != Some(info.tag.as_str()) =>
                    {
                        Some(info.clone())
                    }
                    _ => None,
                };
                self.update_status = status;
                if let Some(info) = notify_info {
                    self.last_notified_update_tag = Some(info.tag.clone());
                    let platform = Arc::clone(&self.platform);
                    let lang = self.lang();
                    let title = match lang {
                        Lang::Es => format!("Actualización disponible ({})", info.tag),
                        Lang::En => format!("Update available ({})", info.tag),
                    };
                    let body = match lang {
                        Lang::Es => "Hay una nueva versión de Hyperlock en GitHub. Abre Configuración → Acerca de para descargar e instalar.".to_string(),
                        Lang::En => "A new Hyperlock release is on GitHub. Open Settings → About to download and install.".to_string(),
                    };
                    return Task::perform(
                        async move {
                            let _ = tokio::task::spawn_blocking(move || {
                                let _ = platform.send_completion_notification(&title, &body);
                            })
                            .await;
                        },
                        |()| Message::CompletionAlertDispatched,
                    );
                }
                Task::none()
            }
            Message::DownloadAndInstallUpdate => self.start_update_download(true),
            Message::UpdateDownloaded(res) => {
                let should_auto_install = self.auto_install_on_download;
                self.auto_install_on_download = false;
                match res {
                    Ok(saved_path) => {
                        let release = match &self.update_status {
                            UpdateStatus::Downloading(info) => info.clone(),
                            _ => crate::updater::ReleaseInfo {
                                tag: String::new(),
                                version: String::new(),
                                html_url: REPO_RELEASES_URL.to_string(),
                                asset_name: None,
                                asset_download_url: None,
                            },
                        };
                        self.update_status = UpdateStatus::Downloaded {
                            release,
                            saved_path: saved_path.clone(),
                        };
                        self.set_status_banner(strings(self.lang()).banner_update_downloaded);
                        if should_auto_install {
                            return self.launch_installer_and_exit(&saved_path);
                        }
                    }
                    Err(err) => {
                        eprintln!("[hyperlock] update download failed: {err}");
                        log_diagnostic("updater", &format!("download failed: {err}"));
                        self.update_status = UpdateStatus::Unavailable;
                        self.set_status_banner(strings(self.lang()).banner_update_download_err);
                    }
                }
                Task::none()
            }
            Message::InstallDownloadedUpdate => {
                if let UpdateStatus::Downloaded { saved_path, .. } = self.update_status.clone() {
                    return self.launch_installer_and_exit(&saved_path);
                }
                Task::none()
            }
            Message::OpenConfigFolder => {
                match default_config_path() {
                    Ok(path) => {
                        let dir = path.parent().unwrap_or(&path);
                        let _ = fs::create_dir_all(dir);
                        if let Err(err) = open_path_in_os(dir) {
                            self.set_status_banner(err);
                        }
                    }
                    Err(err) => self.set_status_banner(err.to_string()),
                }
                Task::none()
            }
            Message::OpenDataFolder => {
                match default_db_path() {
                    Ok(path) => {
                        let dir = path.parent().unwrap_or(&path);
                        let _ = fs::create_dir_all(dir);
                        if let Err(err) = open_path_in_os(dir) {
                            self.set_status_banner(err);
                        }
                    }
                    Err(err) => self.set_status_banner(err.to_string()),
                }
                Task::none()
            }
            Message::OpenBrainDumpFile => {
                match default_brain_dump_path() {
                    Ok(path) => {
                        if let Some(parent) = path.parent() {
                            let _ = fs::create_dir_all(parent);
                        }
                        if !path.exists() {
                            let _ = OpenOptions::new().create(true).append(true).open(&path);
                        }
                        if let Err(err) = open_path_in_os(&path) {
                            self.set_status_banner(err);
                        }
                    }
                    Err(err) => self.set_status_banner(err.to_string()),
                }
                Task::none()
            }
            Message::OpenReleasesPage => {
                let url = match &self.update_status {
                    UpdateStatus::Available(info)
                    | UpdateStatus::Downloading(info)
                    | UpdateStatus::Downloaded { release: info, .. } => info.html_url.as_str(),
                    _ => REPO_RELEASES_URL,
                };
                if let Err(err) = open_url_in_os(url) {
                    self.set_status_banner(err);
                }
                Task::none()
            }
            Message::OpenFeedbackIssue => {
                let logs = read_recent_logs(25);
                let url = build_github_feedback_url(
                    env!("CARGO_PKG_VERSION"),
                    self.service_status,
                    &self.update_status_summary(),
                    &logs,
                );
                if let Err(err) = open_url_in_os(&url) {
                    self.set_status_banner(err);
                }
                Task::none()
            }
            Message::CopyDiagnostics => {
                let logs = read_recent_logs(25);
                let report = format_diagnostic_report(
                    env!("CARGO_PKG_VERSION"),
                    self.service_status,
                    &self.update_status_summary(),
                    &logs,
                );
                self.set_status_banner(strings(self.lang()).banner_copied_diag);
                clipboard::write(report)
            }
            Message::OpenDiagnosticsLog => {
                let path = default_log_path();
                if let Some(parent) = path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if !path.exists() {
                    let _ = OpenOptions::new().create(true).append(true).open(&path);
                }
                if let Err(err) = open_path_in_os(&path) {
                    self.set_status_banner(err);
                }
                Task::none()
            }
            Message::OpenPathInOs(path) => {
                if let Err(err) = open_path_in_os(&path) {
                    self.set_status_banner(err);
                }
                Task::none()
            }
            Message::ServiceStatusRefreshed(status) => {
                self.service_status = status;
                Task::none()
            }
            Message::InstallWebBlockerService => {
                self.service_action_in_progress = true;
                let platform = Arc::clone(&self.platform);
                Task::perform(
                    async move {
                        match tokio::task::spawn_blocking(move || {
                            platform.install_web_blocker_service()?;
                            Ok(platform.web_blocker_service_status())
                        })
                        .await
                        {
                            Ok(res) => res,
                            Err(e) => Err(format!("{e}")),
                        }
                    },
                    Message::ServiceActionCompleted,
                )
            }
            Message::UninstallWebBlockerService => {
                self.service_action_in_progress = true;
                let platform = Arc::clone(&self.platform);
                Task::perform(
                    async move {
                        match tokio::task::spawn_blocking(move || {
                            platform.uninstall_web_blocker_service()?;
                            Ok(platform.web_blocker_service_status())
                        })
                        .await
                        {
                            Ok(res) => res,
                            Err(e) => Err(format!("{e}")),
                        }
                    },
                    Message::ServiceActionCompleted,
                )
            }
            Message::ServiceActionCompleted(res) => {
                self.service_action_in_progress = false;
                match res {
                    Ok(status) => {
                        self.service_status = status;
                        let s = strings(self.lang());
                        let msg = if status == ServiceStatus::Active {
                            s.banner_svc_active
                        } else {
                            s.banner_svc_removed
                        };
                        self.set_status_banner(msg);
                        Task::none()
                    }
                    Err(err) => {
                        log_diagnostic("service", &err);
                        self.set_status_banner(err);
                        spawn_service_status_check(Arc::clone(&self.platform))
                    }
                }
            }
            Message::LocksActivated(res) => {
                if let Err(err) = res {
                    eprintln!("[hyperlock] lock_guard.reconcile_blocks failed: {err}");
                    log_diagnostic("lock_activate", &err);
                    let has_domains = !self.current_effective_block_set().domains.is_empty();
                    if cfg!(target_os = "windows")
                        && has_domains
                        && self.service_status != ServiceStatus::Active
                    {
                        self.set_status_banner(strings(self.lang()).banner_svc_uac_hint);
                    } else {
                        self.set_status_banner(err);
                    }
                } else {
                    self.status_banner = None;
                    self.banner_expires_at = None;
                }
                Task::none()
            }
            Message::LocksDeactivated(res) => {
                if let Err(err) = res {
                    eprintln!("[hyperlock] lock_guard.deactivate failed: {err}");
                    log_diagnostic("lock_deactivate", &err);
                    self.set_status_banner(err);
                }
                Task::none()
            }
            Message::OrphanedHostsRecovered(res) => {
                match res {
                    Ok(true) => {
                        log_diagnostic(
                            "hosts_recovery",
                            "restored orphaned hosts block on startup",
                        );
                        self.set_status_banner(strings(self.lang()).banner_orphaned_hosts);
                    }
                    Ok(false) => {}
                    Err(err) => {
                        eprintln!("[hyperlock] recover_orphaned_hosts_if_present failed: {err}");
                        log_diagnostic("hosts_recovery", &err);
                        self.set_status_banner(err);
                    }
                }
                Task::none()
            }
            Message::WindowPrepared => Task::none(),
            Message::BubbleScaleFactorChanged(scale) => {
                self.bubble_scale_factor = scale.max(0.5);
                Task::none()
            }
            Message::DragSettleCheck(seq) => {
                if seq != self.bubble_drag_seq
                    || !self.bubble_drag_active
                    || self.bubble_window.is_none()
                    || !self.bubble_visible
                {
                    return Task::none();
                }
                if self.platform.is_primary_mouse_button_down() == Some(true) {
                    return Task::perform(
                        tokio::time::sleep(Duration::from_millis(80)),
                        move |_| Message::DragSettleCheck(seq),
                    );
                }
                self.bubble_drag_active = false;
                let Some(current) = self.bubble_position else {
                    return Task::none();
                };
                let monitors = self.platform.list_monitor_work_areas();
                if monitors.is_empty() {
                    let fallback = BubblePlacement::Free {
                        x: current.x.max(4.0),
                        y: current.y.max(4.0),
                    };
                    self.commit_bubble_placement(fallback, self.config.bubble_anchor);
                    return Task::none();
                }
                let resolution = resolve_bubble_placement(
                    (current.x, current.y),
                    (BUBBLE_WIDTH, BUBBLE_HEIGHT),
                    &monitors,
                    self.config.edge_margin_px,
                    self.config.snap_threshold_px,
                    self.config.magnetic_snap,
                );
                let target = Point::new(resolution.x, resolution.y);
                let anchor_hint = match resolution.placement {
                    BubblePlacement::Anchor(anchor) => anchor,
                    BubblePlacement::Free { .. } => self.config.bubble_anchor,
                };
                self.start_snap_animation(current, target, resolution.placement, anchor_hint)
            }
            Message::SnapAnimationStep(anim_id, step) => {
                self.handle_snap_animation_step(anim_id, step)
            }
            Message::PresenceSampled(presence) => {
                self.presence_poll_in_flight = false;
                self.last_presence = presence;
                Task::none()
            }
            Message::StartQuotaPass(rule_id) => self.start_quota_pass(&rule_id),
            Message::EndQuotaPass(rule_id) => self.end_quota_pass(&rule_id),
            Message::BlockingMaintenanceTick => self.on_blocking_maintenance_tick(),
            Message::ToggleRuleExpanded(rule_id) => {
                self.rule_domain_filter.clear();
                self.rule_show_all_domains = false;
                if self.expanded_rule_id.as_deref() == Some(rule_id.as_str()) {
                    self.expanded_rule_id = None;
                } else {
                    self.expanded_rule_id = Some(rule_id);
                    self.rule_target_input.clear();
                    self.rule_exception_input.clear();
                }
                Task::none()
            }
            Message::ToggleRuleEnabled(rule_id, enable) => {
                self.blocks_notice = None;
                self.dispatch_rule_mutation(PendingRatchetAction::ToggleEnabled { rule_id, enable })
            }
            Message::DeleteBlockRule(rule_id) => {
                self.blocks_notice = None;
                self.dispatch_rule_mutation(PendingRatchetAction::DeleteRule { rule_id })
            }
            Message::ExtendDetoxRule24h(rule_id) => self.extend_detox_rule_24h(&rule_id),
            Message::DismissBlocksNotice => {
                self.blocks_notice = None;
                Task::none()
            }
            Message::OpenCreateRuleEditor => {
                let default_lock = LockLevel::try_from(self.config.default_lock_level)
                    .unwrap_or(LockLevel::Level1);
                self.blocks_notice = None;
                self.rule_editor = Some(RuleEditorDraft::new_default(default_lock));
                Task::none()
            }
            Message::OpenEditRuleEditor(rule_id) => {
                self.blocks_notice = None;
                if let Some(rule) = self.config.block_rules.iter().find(|r| r.id == rule_id) {
                    self.rule_editor = Some(RuleEditorDraft::from_rule(rule, now_utc_secs()));
                }
                Task::none()
            }
            Message::CloseRuleEditor => {
                self.rule_editor = None;
                Task::none()
            }
            Message::EditorNameChanged(val) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.name = val;
                    ed.validation_error = None;
                }
                Task::none()
            }
            Message::EditorModeChanged(mode) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.mode_kind = mode;
                    ed.validation_error = None;
                }
                Task::none()
            }
            Message::EditorLockLevelChanged(lvl) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.lock_level = lvl;
                }
                Task::none()
            }
            Message::EditorDetoxHoursChanged(val) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.detox_hours_input = val;
                    ed.validation_error = None;
                }
                Task::none()
            }
            Message::EditorDetoxPreset(hours) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.detox_hours_input = hours.to_string();
                    ed.validation_error = None;
                }
                Task::none()
            }
            Message::EditorQuotaSourceChanged(kind) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.quota_source_kind = kind;
                    ed.validation_error = None;
                }
                Task::none()
            }
            Message::EditorQuotaDailyMinsChanged(val) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.quota_daily_mins_input = val;
                    ed.validation_error = None;
                }
                Task::none()
            }
            Message::EditorQuotaPomodorosChanged(val) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.quota_pomodoros_input = val;
                    ed.validation_error = None;
                }
                Task::none()
            }
            Message::EditorQuotaRewardMinsChanged(val) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.quota_reward_mins_input = val;
                    ed.validation_error = None;
                }
                Task::none()
            }
            Message::EditorQuotaCapMinsChanged(val) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.quota_daily_cap_input = val;
                    ed.validation_error = None;
                }
                Task::none()
            }
            Message::EditorQuotaPassMinsChanged(val) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.quota_pass_mins_input = val;
                    ed.validation_error = None;
                }
                Task::none()
            }
            Message::EditorQuotaResetHourChanged(val) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.quota_reset_hour_input = val;
                    ed.validation_error = None;
                }
                Task::none()
            }
            Message::EditorQuotaAllowBreaksToggled(allow) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.quota_allow_during_breaks = allow;
                }
                Task::none()
            }
            Message::EditorFocusIncludeBreaksToggled(include) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.include_breaks = include;
                }
                Task::none()
            }
            Message::EditorInitialDomainsChanged(val) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.initial_domains_input = val;
                }
                Task::none()
            }
            Message::EditorInitialAppsChanged(val) => {
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.initial_apps_input = val;
                }
                Task::none()
            }
            Message::EditorTogglePreset(preset_id) => {
                let lang = self.lang();
                if let Some(ed) = self.rule_editor.as_mut() {
                    ed.toggle_preset(preset_id, lang);
                }
                Task::none()
            }
            Message::SaveRuleEditor => self.save_rule_editor(),
            Message::RuleTargetKindChanged(kind) => {
                self.rule_target_kind = kind;
                Task::none()
            }
            Message::RuleTargetInputChanged(val) => {
                self.rule_target_input = val;
                Task::none()
            }
            Message::AddTargetsToRule(rule_id) => {
                let raw = self.rule_target_input.clone();
                let kind = self.rule_target_kind;
                let parts: Vec<String> = raw
                    .split([',', ';', '\n'])
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect();
                let target_kind = match kind {
                    RuleKind::Domain => TargetKind::Domain,
                    RuleKind::App => TargetKind::App,
                };
                let report = self.add_targets_to_rule(&rule_id, target_kind, &parts);
                if report.processed_count() > 0 {
                    self.rule_target_input.clear();
                    if let Some(msg) = format_target_batch_notice(self.lang(), &report) {
                        self.blocks_notice = Some(msg.clone());
                        self.set_status_banner(msg);
                    }
                }
                if report.changed() {
                    self.reconcile_effective_blocks()
                } else {
                    Task::none()
                }
            }
            Message::AddSingleAppToRule(rule_id, app_name) => {
                let report = self.add_targets_to_rule(&rule_id, TargetKind::App, &[app_name]);
                if let Some(msg) = format_target_batch_notice(self.lang(), &report) {
                    self.blocks_notice = Some(msg.clone());
                    self.set_status_banner(msg);
                }
                if report.changed() {
                    self.reconcile_effective_blocks()
                } else {
                    Task::none()
                }
            }
            Message::AttachPresetToRule(rule_id, preset_id) => {
                let lang = self.lang();
                let Some(preset) = find_preset(preset_id) else {
                    return Task::none();
                };
                let attached = if let Some(rule) =
                    self.config.block_rules.iter_mut().find(|r| r.id == rule_id)
                {
                    attach_preset_to_rule(rule, preset.id)
                } else {
                    false
                };
                let preset_name = match lang {
                    Lang::Es => preset.name_es,
                    Lang::En => preset.name_en,
                };
                if attached {
                    let msg = fmt_preset_attached_notice(lang, preset_name);
                    self.blocks_notice = Some(msg.clone());
                    self.set_status_banner(msg);
                    let _ = self.config.save();
                    self.lock_guard
                        .set_persistent_rules(self.config.block_rules.clone());
                    self.reconcile_effective_blocks()
                } else {
                    Task::none()
                }
            }
            Message::DetachPresetFromRule(rule_id, preset_id) => {
                self.blocks_notice = None;
                self.dispatch_rule_mutation(PendingRatchetAction::DetachPreset {
                    rule_id,
                    preset_id,
                })
            }
            Message::RuleExceptionKindChanged(kind) => {
                self.rule_exception_kind = kind;
                Task::none()
            }
            Message::RuleExceptionInputChanged(val) => {
                self.rule_exception_input = val;
                Task::none()
            }
            Message::AddExceptionToRule(rule_id) => {
                self.blocks_notice = None;
                let lang = self.lang();
                let s = strings(lang);
                let kind = self.rule_exception_kind;
                let target_kind = match kind {
                    RuleKind::Domain => TargetKind::Domain,
                    RuleKind::App => TargetKind::App,
                };
                let check = self
                    .config
                    .block_rules
                    .iter()
                    .find(|r| r.id == rule_id)
                    .map(|rule| {
                        validate_exception_addition(rule, &self.rule_exception_input, target_kind)
                    })
                    .unwrap_or(ExceptionAddCheck::InvalidEmpty);
                match check {
                    ExceptionAddCheck::InvalidEmpty => Task::none(),
                    ExceptionAddCheck::AlreadyExcluded => {
                        self.rule_exception_input.clear();
                        let msg = s.exception_already_excluded.to_string();
                        self.blocks_notice = Some(msg.clone());
                        self.set_status_banner(msg);
                        Task::none()
                    }
                    ExceptionAddCheck::IsManualTarget => {
                        let msg = s.exception_is_manual.to_string();
                        self.blocks_notice = Some(msg.clone());
                        self.set_status_banner(msg);
                        Task::none()
                    }
                    ExceptionAddCheck::Proceed => {
                        let normalized = match kind {
                            RuleKind::Domain => normalize_domain_target(&self.rule_exception_input),
                            RuleKind::App => normalize_app_target(&self.rule_exception_input),
                        };
                        let Some(target) = normalized else {
                            return Task::none();
                        };
                        self.dispatch_rule_mutation(PendingRatchetAction::AddException {
                            rule_id,
                            kind,
                            target,
                        })
                    }
                }
            }
            Message::RemoveExceptionFromRule(rule_id, kind, target) => {
                self.blocks_notice = None;
                let lang = self.lang();
                let removed = if let Some(rule) =
                    self.config.block_rules.iter_mut().find(|r| r.id == rule_id)
                {
                    match kind {
                        RuleKind::Domain => remove_rule_exception_domain(rule, &target),
                        RuleKind::App => remove_rule_exception_app(rule, &target),
                    }
                } else {
                    false
                };
                if removed {
                    let msg = fmt_exception_removed_notice(lang, &target);
                    self.blocks_notice = Some(msg.clone());
                    self.set_status_banner(msg);
                    let _ = self.config.save();
                    self.lock_guard
                        .set_persistent_rules(self.config.block_rules.clone());
                    self.reconcile_effective_blocks()
                } else {
                    Task::none()
                }
            }
            Message::RuleDomainFilterChanged(filter) => {
                self.rule_domain_filter = filter;
                Task::none()
            }
            Message::ToggleRuleShowAllDomains => {
                self.rule_show_all_domains = !self.rule_show_all_domains;
                Task::none()
            }
            Message::RemoveTargetFromRule(rule_id, kind, target) => {
                self.blocks_notice = None;
                self.dispatch_rule_mutation(PendingRatchetAction::RemoveTarget {
                    rule_id,
                    kind,
                    target,
                })
            }
            Message::ImportTargetsToRule(rule_id) => Task::perform(
                async {
                    match tokio::task::spawn_blocking(move || {
                        let picked = rfd::FileDialog::new()
                            .add_filter("Rules", &["txt", "csv"])
                            .pick_file();
                        let Some(path) = picked else {
                            return Ok(None);
                        };
                        fs::read_to_string(&path)
                            .map(Some)
                            .map_err(|e| format!("{e}"))
                    })
                    .await
                    {
                        Ok(res) => res,
                        Err(e) => Err(format!("{e}")),
                    }
                },
                move |res| Message::RuleTargetsImported(rule_id.clone(), res),
            ),
            Message::RuleTargetsImported(rule_id, res) => match res {
                Ok(Some(raw)) => {
                    let entries =
                        parse_rules_text(&raw, self.rule_target_kind, RuleMode::Blacklist);
                    let mut domains = Vec::new();
                    let mut apps = Vec::new();
                    for (kind, pat, _) in entries {
                        match kind {
                            RuleKind::Domain => domains.push(pat),
                            RuleKind::App => apps.push(pat),
                        }
                    }
                    let mut combined = TargetBatchReport::default();
                    combined.merge(self.add_targets_to_rule(
                        &rule_id,
                        TargetKind::Domain,
                        &domains,
                    ));
                    combined.merge(self.add_targets_to_rule(&rule_id, TargetKind::App, &apps));
                    if let Some(msg) = format_target_batch_notice(self.lang(), &combined) {
                        self.blocks_notice = Some(msg.clone());
                        self.set_status_banner(msg);
                    } else {
                        self.set_status_banner(strings(self.lang()).banner_import_empty);
                    }
                    if combined.changed() {
                        self.reconcile_effective_blocks()
                    } else {
                        Task::none()
                    }
                }
                Ok(None) => Task::none(),
                Err(err) => {
                    self.set_status_banner(err);
                    Task::none()
                }
            },
            Message::ExportRuleTargets(rule_id) => {
                let mut export_rules = Vec::new();
                if let Some(rule) = self.config.block_rules.iter().find(|r| r.id == rule_id) {
                    for dom in &rule.domains {
                        export_rules.push(BlockRule {
                            kind: RuleKind::Domain,
                            pattern: dom.clone(),
                            mode: RuleMode::Blacklist,
                        });
                    }
                    for app_name in &rule.apps {
                        export_rules.push(BlockRule {
                            kind: RuleKind::App,
                            pattern: app_name.clone(),
                            mode: RuleMode::Blacklist,
                        });
                    }
                }
                let csv = format_rules_csv(&export_rules);
                let file_name = format!("hyperlock-{rule_id}.csv");
                Task::perform(
                    async move {
                        match tokio::task::spawn_blocking(move || {
                            let picked = rfd::FileDialog::new()
                                .add_filter("CSV", &["csv"])
                                .add_filter("Text", &["txt"])
                                .set_file_name(&file_name)
                                .save_file();
                            let Some(path) = picked else {
                                return Ok(None);
                            };
                            fs::write(&path, csv)
                                .map(|()| Some(path))
                                .map_err(|e| format!("{e}"))
                        })
                        .await
                        {
                            Ok(res) => res,
                            Err(e) => Err(format!("{e}")),
                        }
                    },
                    Message::RulesExported,
                )
            }
            Message::RatchetPhraseChanged(val) => {
                if let Some(modal) = self.ratchet_modal.as_mut() {
                    if let RatchetModalKind::FrictionL2 {
                        phrase_input,
                        paste_blocked,
                        ..
                    } = &mut modal.kind
                    {
                        *phrase_input = val;
                        *paste_blocked = false;
                    }
                }
                Task::none()
            }
            Message::RatchetPasteBlocked => {
                if let Some(modal) = self.ratchet_modal.as_mut() {
                    if let RatchetModalKind::FrictionL2 { paste_blocked, .. } = &mut modal.kind {
                        *paste_blocked = true;
                    }
                }
                Task::none()
            }
            Message::RatchetConfirm => self.confirm_ratchet_modal(),
            Message::RatchetRequestL3Unlock => self.request_l3_unlock_from_modal(),
            Message::RatchetCancelL3Unlock(rule_id) => self.cancel_l3_unlock_for_rule(&rule_id),
            Message::RatchetDismiss => {
                self.ratchet_modal = None;
                Task::none()
            }
            Message::OpenOnboardingReplay => self.open_onboarding_window(OnboardingMode::Replay),
            Message::OnboardingSelectSimState(sim) => {
                if let Some(onb) = self.onboarding.as_mut() {
                    onb.sim_state = sim;
                }
                Task::none()
            }
            Message::OnboardingTogglePreset(preset_id) => {
                if let Some(onb) = self.onboarding.as_mut() {
                    onb.toggle_preset(preset_id);
                }
                Task::none()
            }
            Message::OnboardingBack => {
                if let Some(onb) = self.onboarding.as_mut() {
                    if let Some(prev) = onb.step.prev() {
                        onb.step = prev;
                    }
                }
                Task::none()
            }
            Message::OnboardingNext => {
                let apply_step3 = self
                    .onboarding
                    .as_ref()
                    .is_some_and(|o| o.step == OnboardingStep::OptionalBlock);
                if apply_step3 {
                    if let Some(onb) = &self.onboarding {
                        if apply_onboarding_presets_to_config(
                            &mut self.config,
                            onb.mode,
                            &onb.selected_presets,
                        ) {
                            let _ = self.config.save();
                            self.lock_guard
                                .set_persistent_rules(self.config.block_rules.clone());
                        }
                    }
                }
                if let Some(onb) = self.onboarding.as_mut() {
                    if let Some(next) = onb.step.next() {
                        onb.step = next;
                    }
                }
                Task::none()
            }
            Message::OnboardingSkip => self.complete_onboarding(false),
            Message::OnboardingFinish => self.complete_onboarding(true),
            Message::OpenWhatsNew => self.open_whats_new(),
            Message::DismissWhatsNewBanner => {
                self.mark_current_version_seen();
                Task::none()
            }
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
        } else if Some(window_id) == self.onboarding_window {
            views::onboarding::view(self, window_id)
        } else {
            views::bubble::view(self, window_id)
        }
    }

    fn insert_rule(
        &self,
        kind: RuleKind,
        pattern: &str,
        mode: RuleMode,
    ) -> Result<(), hyperlock_config::ConfigError> {
        let rule_type = match kind {
            RuleKind::Domain => RuleType::Domain,
            RuleKind::App => RuleType::App,
        };
        let list_mode = match mode {
            RuleMode::Blacklist => ListMode::Blacklist,
            RuleMode::Allowlist => ListMode::Allowlist,
        };
        self.db
            .add_block_rule(&NewBlockRule {
                rule_type,
                pattern: pattern.trim().to_string(),
                list_mode,
            })
            .map(|_| ())
    }

    fn spawn_refresh_open_windows(&mut self) -> Task<Message> {
        self.refreshing_open_windows = true;
        let platform = Arc::clone(&self.platform);
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || platform.list_open_windows())
                    .await
                    .unwrap_or_default()
            },
            Message::OpenWindowsRefreshed,
        )
    }

    fn set_status_banner(&mut self, msg: impl Into<String>) {
        self.status_banner = Some(msg.into());
        self.banner_expires_at = Some(Instant::now() + Duration::from_secs(3));
    }

    fn handle_subscription(&mut self, event: SubscriptionEvent) -> Task<Message> {
        match event {
            SubscriptionEvent::TimerTick => self.on_timer_tick(),
            SubscriptionEvent::AnimationFrame => {
                if let Some(tr) = &self.active_transition {
                    if tr.is_finished(Instant::now()) {
                        self.active_transition = None;
                    }
                }
                Task::none()
            }
            SubscriptionEvent::WindowWatchTick => self.on_window_watch_tick(),
            SubscriptionEvent::BlockingMaintenanceTick => {
                self.update(Message::BlockingMaintenanceTick)
            }
            SubscriptionEvent::ConfiguratorCountdownTick => self.on_configurator_countdown_tick(),
            SubscriptionEvent::Tray(action) => match action {
                TrayAction::ToggleBubble => self.toggle_bubble_window(),
                TrayAction::OpenConfigurator => self.open_configurator_window(),
                TrayAction::WhatsNew => self.open_whats_new(),
                TrayAction::BrainDump => self.open_braindump_window(),
                TrayAction::StartQuotaPass(rule_id) => self.start_quota_pass(&rule_id),
                TrayAction::EndQuotaPass(rule_id) => self.end_quota_pass(&rule_id),
                TrayAction::Quit => {
                    if let Some(session_id) = self.active_session_id.take() {
                        let focus_mins =
                            i64::try_from(self.timer.session_focus_secs() / 60).unwrap_or(0);
                        let flow_mins =
                            i64::try_from(self.timer.session_flow_secs() / 60).unwrap_or(0);
                        let _ = self.db.end_session(
                            &session_id,
                            focus_mins,
                            flow_mins,
                            &Utc::now().to_rfc3339(),
                        );
                    }
                    self.reconcile_persistent_on_exit();
                    self.mqtt_sink.shutdown_blocking();
                    iced::exit()
                }
            },
            SubscriptionEvent::HotkeyPressed => self.open_braindump_window(),
            SubscriptionEvent::KeyEscape(win_id) => {
                if self.capturing_hotkey && Some(win_id) == self.configurator_window {
                    self.capturing_hotkey = false;
                    return Task::none();
                }
                if Some(win_id) == self.configurator_window {
                    if self.ratchet_modal.is_some() {
                        self.ratchet_modal = None;
                        return Task::none();
                    }
                    if self.rule_editor.is_some() {
                        self.rule_editor = None;
                        return Task::none();
                    }
                }
                if Some(win_id) == self.braindump_window {
                    self.braindump_input.clear();
                    self.braindump_window = None;
                    window::close(win_id)
                } else if Some(win_id) == self.configurator_window {
                    self.capturing_hotkey = false;
                    self.configurator_window = None;
                    window::close(win_id)
                } else if Some(win_id) == self.onboarding_window {
                    self.complete_onboarding(false)
                } else {
                    Task::none()
                }
            }
            SubscriptionEvent::KeyCaptured {
                window_id,
                key,
                modifiers,
            } => {
                if !self.capturing_hotkey || Some(window_id) != self.configurator_window {
                    return Task::none();
                }
                if is_modifier_only_key(&key) {
                    return Task::none();
                }
                match hotkey_string_from_iced(&key, modifiers) {
                    Some(combo) => {
                        self.capturing_hotkey = false;
                        self.config.brain_dump_hotkey = combo.clone();
                        self.apply_and_save_hotkey(&combo);
                    }
                    None => {
                        self.set_status_banner("Incluye Ctrl, Alt o Shift + una tecla");
                    }
                }
                Task::none()
            }
            SubscriptionEvent::WindowUnfocused(win_id) => {
                if Some(win_id) == self.bubble_window && !self.is_pinned && self.bubble_visible {
                    let within_grace = self
                        .bubble_shown_at
                        .map(|shown| shown.elapsed() < Duration::from_millis(350))
                        .unwrap_or(false);
                    if !within_grace {
                        self.bubble_visible = false;
                        self.bubble_hovered = false;
                        self.bubble_hidden_by_blur_at = Some(Instant::now());
                        return window::change_mode(win_id, window::Mode::Hidden);
                    }
                }
                Task::none()
            }
            SubscriptionEvent::WindowMoved(win_id, point) => {
                if Some(win_id) != self.bubble_window || !self.bubble_visible {
                    return Task::none();
                }
                if self.is_programmatic_bubble_move(point) {
                    self.bubble_position = Some(point);
                    return Task::none();
                }
                self.bubble_snap_anim = None;
                self.bubble_position = Some(point);
                self.bubble_drag_active = true;
                self.bubble_drag_seq = self.bubble_drag_seq.wrapping_add(1);
                let seq = self.bubble_drag_seq;
                Task::perform(tokio::time::sleep(Duration::from_millis(120)), move |_| {
                    Message::DragSettleCheck(seq)
                })
            }
            SubscriptionEvent::WindowClosed(win_id) => {
                if Some(win_id) == self.bubble_window {
                    self.bubble_window = None;
                    self.bubble_visible = false;
                    self.bubble_hovered = false;
                    self.bubble_drag_active = false;
                    self.bubble_snap_anim = None;
                } else if Some(win_id) == self.configurator_window {
                    self.capturing_hotkey = false;
                    self.configurator_window = None;
                } else if Some(win_id) == self.friction_window {
                    self.friction.pending_stop = false;
                    self.friction_window = None;
                } else if Some(win_id) == self.braindump_window {
                    self.braindump_window = None;
                } else if Some(win_id) == self.onboarding_window {
                    self.onboarding_window = None;
                    if let Some(state) = self.onboarding.take() {
                        if state.mode == OnboardingMode::FirstRun {
                            self.config.onboarding_completed = true;
                            let _ = self.config.save();
                            return self.open_bubble_window();
                        }
                    }
                }
                Task::none()
            }
            SubscriptionEvent::UpdateCheckTick => {
                if !matches!(
                    self.update_status,
                    UpdateStatus::Downloading(_) | UpdateStatus::Downloaded { .. }
                ) {
                    return spawn_update_check();
                }
                Task::none()
            }
            SubscriptionEvent::Mqtt(ev) => match ev {
                MqttBridgeEvent::StateChanged(state) => {
                    self.mqtt_connection_state = state;
                    Task::none()
                }
                MqttBridgeEvent::CommandReceived(cmd) => self.handle_mqtt_command(cmd),
            },
        }
    }

    fn apply_and_save_hotkey(&mut self, combo: &str) {
        let s = strings(self.lang());
        let Ok(new_hk) = combo.parse::<HotKey>() else {
            self.set_status_banner(s.banner_hotkey_invalid);
            return;
        };

        let mut registered_live = false;
        if let Some(mgr) = &self.hotkey_manager {
            let prev = self.registered_hotkey.take();
            if let Some(prev_hk) = prev {
                let _ = mgr.unregister(prev_hk);
            }
            match mgr.register(new_hk) {
                Ok(()) => {
                    self.registered_hotkey = Some(new_hk);
                    registered_live = true;
                }
                Err(err) => {
                    if let Some(prev_hk) = prev {
                        if mgr.register(prev_hk).is_ok() {
                            self.registered_hotkey = Some(prev_hk);
                        }
                    }
                    self.set_status_banner(format!("{err}"));
                    return;
                }
            }
        }

        self.config.brain_dump_hotkey = combo.to_string();
        if let Err(err) = self.config.save() {
            self.set_status_banner(format!("{err}"));
        } else if registered_live {
            self.set_status_banner(format!("{} ({combo})", s.banner_hotkey_saved));
        } else {
            self.set_status_banner(format!("{} ({combo})", s.banner_hotkey_saved));
        }
        self.manual_hotkey_edit = false;
    }

    fn reset_defaults(&mut self) -> Task<Message> {
        let existing_rules = std::mem::take(&mut self.config.block_rules);
        let existing_onboarding = self.config.onboarding_completed;
        let existing_seen_version = self.config.last_seen_version.clone();
        self.config = AppConfig::default();
        self.config.onboarding_completed = existing_onboarding;
        self.config.last_seen_version = existing_seen_version;
        if !existing_rules.is_empty() {
            self.config.block_rules = existing_rules;
        } else {
            self.config.migrate_legacy_blocks();
        }
        self.reload_rules();
        self.active_transition = None;
        self.webhook_sink
            .update_config(self.config.integrations.webhook.clone());
        self.webhook_test_status = WebhookTestStatus::Idle;
        self.mqtt_port_input = self.config.integrations.mqtt.port.to_string();
        self.mqtt_test_status = WebhookTestStatus::Idle;
        self.sync_mqtt_config();
        self.is_pinned = self.config.always_on_top_by_default;
        self.capturing_hotkey = false;
        self.manual_hotkey_edit = false;
        self.selected_focus_mins = self.config.focus_duration_mins;
        self.quick_preset = QuickPreset::from_mins(self.config.focus_duration_mins);

        let default_lock =
            LockLevel::try_from(self.config.default_lock_level).unwrap_or(LockLevel::Level1);
        self.timer.set_lock_level(default_lock);
        self.sync_config_to_timer();

        let hotkey = self.config.brain_dump_hotkey.clone();
        self.apply_and_save_hotkey(&hotkey);
        let lang = self.lang();
        if let Some(handles) = &self.tray_handles {
            handles.apply_lang(lang);
        }
        self.set_status_banner(strings(lang).banner_defaults_reset);

        self.refresh_palette();
        let mut tasks = vec![self.sync_bubble_geometry()];
        if let Some(id) = self.bubble_window {
            let level = if self.is_pinned {
                window::Level::AlwaysOnTop
            } else {
                window::Level::Normal
            };
            tasks.push(window::change_level(id, level));
        }
        Task::batch(tasks)
    }

    fn refresh_palette(&mut self) {
        self.palette = ThemePalette::resolve(
            self.config.theme,
            self.config.effective_theme_mode(),
            self.config.state_palette,
            &self.config.custom_state_colors,
        );
    }

    fn sync_mqtt_config(&mut self) {
        self.mqtt_sink
            .apply_config(self.config.integrations.mqtt.clone());
        self.mqtt_connection_state = self.mqtt_sink.connection_state();
    }

    fn evaluate_transition(&mut self, prev_state: &TimerState) {
        if !self.config.transition_animations_enabled {
            self.active_transition = None;
            return;
        }
        let prev_kind = StateKind::from_timer(prev_state);
        let next_kind = StateKind::from_timer(self.timer.state());
        if prev_kind != next_kind && next_kind == StateKind::Idle {
            self.active_transition = None;
            return;
        }
        if let Some(transition) = detect_state_transition(
            prev_state,
            self.timer.state(),
            &self.palette,
            true,
            Instant::now(),
        ) {
            self.active_transition = Some(transition);
        }
    }

    fn stop_session_direct(&mut self) -> Task<Message> {
        if matches!(self.timer.state(), TimerState::Idle) {
            return Task::none();
        }
        let prev_state = self.timer.state().clone();
        self.strict_break_notice_until = None;
        self.strict_reminder_notice_until = None;
        self.flow_nudge_notice_until = None;
        self.last_presence = UserPresence::Active;
        self.timer.handle(TimerCommand::Stop);
        self.evaluate_transition(&prev_state);
        self.finish_active_session()
    }

    fn handle_mqtt_command(&mut self, cmd: MqttCommand) -> Task<Message> {
        match cmd {
            MqttCommand::Start => {
                if matches!(self.timer.state(), TimerState::Idle) {
                    self.begin_session(false)
                } else {
                    Task::none()
                }
            }
            MqttCommand::StartFlow => {
                if matches!(self.timer.state(), TimerState::Idle) {
                    self.begin_session(true)
                } else {
                    Task::none()
                }
            }
            MqttCommand::Stop => self.stop_session_direct(),
            other => {
                let prev_state = self.timer.state().clone();
                let timer_cmd =
                    other.to_timer_command(self.selected_focus_mins, self.timer.lock_level());
                let event = self.timer.handle(timer_cmd);
                self.evaluate_transition(&prev_state);
                match event {
                    Some(TimerEvent::EnteredBreak(_)) => {
                        self.bubble_hovered = false;
                        self.strict_break_notice_until = None;
                        self.strict_reminder_notice_until = None;
                        self.flow_nudge_notice_until = None;
                        self.last_presence = UserPresence::Active;
                        self.release_locks_and_close_friction()
                    }
                    Some(TimerEvent::ReturnedToIdle) => {
                        self.strict_break_notice_until = None;
                        self.strict_reminder_notice_until = None;
                        self.flow_nudge_notice_until = None;
                        self.last_presence = UserPresence::Active;
                        self.finish_active_session()
                    }
                    _ => {
                        if matches!(other, MqttCommand::ContinueFlow) {
                            self.bubble_hovered = false;
                            self.last_presence = UserPresence::Active;
                            self.last_presence_poll_at = None;
                        }
                        Task::none()
                    }
                }
            }
        }
    }

    fn start_session(&mut self) -> Task<Message> {
        let is_flow_start = self.quick_preset == QuickPreset::Flow;
        self.begin_session(is_flow_start)
    }

    fn begin_session(&mut self, is_flow_start: bool) -> Task<Message> {
        let intent = "Sesión de enfoque".to_string();
        self.task_intent = intent.clone();

        let level = self.timer.lock_level();
        let focus_mins = if is_flow_start {
            self.config.max_flow_extension_mins
        } else {
            self.selected_focus_mins
        };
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
            self.set_status_banner(format!("No se pudo registrar sesión: {err}"));
        } else {
            self.active_session_id = Some(session_id);
        }

        // Optimistic immediate timer & UI update (<16ms) before spawning OS/hosts tasks.
        let prev_state = self.timer.state().clone();
        self.bubble_hovered = false;
        self.last_presence = UserPresence::Active;
        self.last_presence_poll_at = None;
        self.last_valid_activity_at = Some(Instant::now());
        self.bypassed_grace = None;
        if is_flow_start {
            self.timer
                .handle(TimerCommand::StartFlow { lock_level: level });
        } else {
            self.timer.handle(TimerCommand::Start {
                focus_mins,
                lock_level: level,
            });
        }
        self.evaluate_transition(&prev_state);
        self.revoke_all_passes_for_focus();

        self.reconcile_effective_blocks()
    }

    fn on_timer_tick(&mut self) -> Task<Message> {
        if self.config.effective_theme_mode() == ThemeMode::System {
            self.refresh_palette();
        }

        if let Some(exp) = self.banner_expires_at {
            if Instant::now() >= exp {
                self.status_banner = None;
                self.banner_expires_at = None;
            }
        }

        if let Some(until) = self.strict_break_notice_until {
            if Instant::now() >= until {
                self.strict_break_notice_until = None;
            }
        }

        if let Some(until) = self.strict_reminder_notice_until {
            if Instant::now() >= until {
                self.strict_reminder_notice_until = None;
            }
        }

        if let Some(until) = self.flow_nudge_notice_until {
            if Instant::now() >= until {
                self.flow_nudge_notice_until = None;
            }
        }

        if self.friction_window.is_some() {
            self.friction.elapsed_secs = self.friction.elapsed_secs.saturating_add(1);
        }

        let in_last_min_of_focus = matches!(
            self.timer.state(),
            TimerState::Focus { remaining_secs, .. } if *remaining_secs <= 65
        );
        let in_flow_ext = matches!(self.timer.state(), TimerState::FlowExtension { .. });
        let should_refresh_presence =
            self.config.passive_reading_auto_flow && (in_last_min_of_focus || in_flow_ext);

        let mut presence_task = Task::none();
        if should_refresh_presence
            && !self.presence_poll_in_flight
            && self
                .last_presence_poll_at
                .map(|t| t.elapsed() >= Duration::from_secs(5))
                .unwrap_or(true)
        {
            self.presence_poll_in_flight = true;
            self.last_presence_poll_at = Some(Instant::now());
            let extra_apps: Vec<String> = self
                .rules
                .iter()
                .filter(|r| r.kind == RuleKind::App && r.mode == RuleMode::Allowlist)
                .map(|r| r.pattern.clone())
                .collect();
            presence_task = spawn_presence_poll(
                Arc::clone(&self.platform),
                self.config.passive_reading_max_idle_minutes,
                extra_apps,
            );
        }

        let should_poll_idle = (self.config.strict_break_mode
            && matches!(
                self.timer.state(),
                TimerState::ShortBreak { .. } | TimerState::LongBreak { .. }
            ))
            || (self.config.end_of_focus == EndOfFocusAction::AskInPill
                && matches!(self.timer.state(), TimerState::AwaitingDecision { .. }));

        let idle_duration_ms = if should_poll_idle {
            self.platform.idle_duration_ms()
        } else {
            None
        };

        let presence = if self.config.passive_reading_auto_flow {
            self.last_presence
        } else {
            UserPresence::Active
        };

        let prev_state = self.timer.state().clone();
        let event = self.timer.handle(TimerCommand::TickWithPresence {
            idle_duration_ms,
            presence,
        });
        self.evaluate_transition(&prev_state);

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

        let event_task = match event {
            Some(TimerEvent::FocusCompleted { next_break: _ }) => {
                self.flow_nudge_notice_until = None;
                let updated_quota_ids = record_completed_focus_cycle(
                    &self.config.block_rules,
                    &mut self.quota_states,
                    now_utc_secs(),
                    local_utc_offset_secs(),
                );
                for id in &updated_quota_ids {
                    if let Some(st) = self.quota_states.get(id) {
                        let _ = self.db.upsert_quota_state(st);
                    }
                }
                if !updated_quota_ids.is_empty() {
                    self.sync_tray_quota_menu();
                }

                if matches!(self.timer.state(), TimerState::FlowExtension { .. }) {
                    // Focus -> Flow (AutoFlow) is 100% visual and completely silent.
                    self.bubble_hovered = false;
                    self.revoke_all_passes_for_focus();
                    Task::none()
                } else {
                    let lang = self.lang();
                    let s = strings(lang);
                    let chime = self
                        .config
                        .completion_sound_enabled
                        .then_some(ChimeKind::FocusComplete);
                    let notification = if self.config.completion_notification_enabled {
                        let mins = self.timer.preview_next_break_secs().div_ceil(60).max(1);
                        Some((
                            s.notif_focus_done_title.to_string(),
                            fmt_focus_done_body(lang, self.config.end_of_focus, mins),
                        ))
                    } else {
                        None
                    };

                    let mut tasks = vec![spawn_completion_alert(
                        Arc::clone(&self.platform),
                        chime,
                        notification,
                    )];
                    if !self.timer.is_lock_active() {
                        self.revoke_passes_disallowed_for_break();
                        tasks.push(self.release_locks_and_close_friction());
                    } else if matches!(self.timer.state(), TimerState::AwaitingDecision { .. })
                        && !self.bubble_visible
                    {
                        tasks.push(self.open_bubble_window());
                    }
                    Task::batch(tasks)
                }
            }
            Some(TimerEvent::EnteredFlowExtension) => {
                self.bubble_hovered = false;
                self.flow_nudge_notice_until = None;
                self.last_presence = UserPresence::Active;
                self.last_presence_poll_at = None;
                self.revoke_all_passes_for_focus();
                Task::none()
            }
            Some(TimerEvent::ExtendedFlowNudge {
                elapsed_flow_minutes,
            }) => {
                self.flow_nudge_minutes_shown = elapsed_flow_minutes;
                self.flow_nudge_notice_until = Some(Instant::now() + Duration::from_secs(10));
                if self.config.transition_animations_enabled {
                    self.active_transition = Some(ActiveTransition::double_pulse(
                        self.palette.flow_accent,
                        FLOW_NUDGE_DURATION_MS,
                        Instant::now(),
                    ));
                }
                Task::none()
            }
            Some(TimerEvent::FlowPausedByAway) => {
                self.flow_nudge_notice_until = None;
                if !self.bubble_visible {
                    self.open_bubble_window()
                } else {
                    Task::none()
                }
            }
            Some(TimerEvent::CircuitBreakerReached) => {
                self.flow_nudge_notice_until = None;
                let s = strings(self.lang());
                let chime = self
                    .config
                    .completion_sound_enabled
                    .then_some(ChimeKind::FocusComplete);
                let notification = self
                    .config
                    .completion_notification_enabled
                    .then(|| (s.notif_cb_title.to_string(), s.notif_cb_body.to_string()));
                let mut tasks = vec![spawn_completion_alert(
                    Arc::clone(&self.platform),
                    chime,
                    notification,
                )];
                if !self.bubble_visible {
                    tasks.push(self.open_bubble_window());
                }
                Task::batch(tasks)
            }
            Some(TimerEvent::StrictBreakReset) => {
                self.strict_reminder_notice_until = None;
                self.strict_break_notice_until = Some(Instant::now() + Duration::from_secs(3));
                if self.config.transition_animations_enabled {
                    self.active_transition = Some(ActiveTransition::event_pulse(
                        STRICT_WARNING_AMBER,
                        STRICT_RESET_DURATION_MS,
                        Instant::now(),
                    ));
                }
                Task::none()
            }
            Some(TimerEvent::StrictBreakReminder) => {
                self.strict_break_notice_until = None;
                self.strict_reminder_notice_until = Some(Instant::now() + Duration::from_secs(4));
                if self.config.transition_animations_enabled {
                    self.active_transition = Some(ActiveTransition::event_pulse(
                        STRICT_WARNING_AMBER,
                        STRICT_REMINDER_DURATION_MS,
                        Instant::now(),
                    ));
                }
                if self.config.completion_notification_enabled {
                    let (title, body) = match self.lang() {
                        Lang::Es => (
                            "Estás en descanso".to_string(),
                            "Tu descanso sigue corriendo; respira y descansa la vista.".to_string(),
                        ),
                        Lang::En => (
                            "You are on a break".to_string(),
                            "Your break timer is still running; take a breather.".to_string(),
                        ),
                    };
                    spawn_completion_alert(Arc::clone(&self.platform), None, Some((title, body)))
                } else {
                    Task::none()
                }
            }
            Some(TimerEvent::BreakCompleted) => {
                self.strict_break_notice_until = None;
                self.strict_reminder_notice_until = None;
                self.flow_nudge_notice_until = None;
                self.last_presence = UserPresence::Active;
                let s = strings(self.lang());
                let chime = self
                    .config
                    .completion_sound_enabled
                    .then_some(ChimeKind::BreakComplete);
                let notification = self.config.completion_notification_enabled.then(|| {
                    (
                        s.notif_break_done_title.to_string(),
                        s.notif_break_done_body.to_string(),
                    )
                });
                Task::batch([
                    spawn_completion_alert(Arc::clone(&self.platform), chime, notification),
                    self.finish_active_session(),
                ])
            }
            Some(TimerEvent::EnteredBreak(_)) => {
                self.flow_nudge_notice_until = None;
                self.last_presence = UserPresence::Active;
                self.revoke_passes_disallowed_for_break();
                self.release_locks_and_close_friction()
            }
            Some(TimerEvent::ReturnedToIdle) => {
                self.strict_break_notice_until = None;
                self.strict_reminder_notice_until = None;
                self.flow_nudge_notice_until = None;
                self.last_presence = UserPresence::Active;
                self.finish_active_session()
            }
            _ => Task::none(),
        };

        Task::batch([presence_task, event_task])
    }

    fn on_window_watch_tick(&mut self) -> Task<Message> {
        let ctx = self.evaluation_context();
        let effective = self.current_effective_block_set();
        if !ctx.is_focus_active && effective.apps.is_empty() {
            return Task::none();
        }

        let Some(active) = self.platform.get_active_window() else {
            return Task::none();
        };

        let decision = evaluate_window_with_effective_blocks(
            &effective,
            &self.blocker,
            &active.app_name,
            &active.window_title,
            &ctx,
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
                    pending_stop: false,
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
        if self.friction.pending_stop {
            self.friction.pending_stop = false;
            let prev_state = self.timer.state().clone();
            self.timer.handle(TimerCommand::Stop);
            self.evaluate_transition(&prev_state);
            return self.finish_active_session();
        }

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
        self.friction.pending_stop = false;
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
        self.bubble_hovered = false;
        self.friction.pending_stop = false;
        if let Some(session_id) = self.active_session_id.take() {
            let focus_mins = i64::try_from(self.timer.session_focus_secs() / 60).unwrap_or(0);
            let flow_mins = i64::try_from(self.timer.session_flow_secs() / 60).unwrap_or(0);
            let _ =
                self.db
                    .end_session(&session_id, focus_mins, flow_mins, &Utc::now().to_rfc3339());
        }
        self.release_locks_and_close_friction()
    }

    pub(crate) fn evaluation_context(&self) -> EvaluationContext {
        EvaluationContext::from_timer_state(self.timer.state(), now_utc_secs())
    }

    fn current_effective_block_set(&mut self) -> EffectiveBlockSet {
        let now_utc = now_utc_secs();
        let offset = local_utc_offset_secs();
        let expired_passes = prune_expired_passes(&mut self.active_passes, now_utc);
        for id in &expired_passes {
            let _ = self.db.delete_active_pass(id);
        }
        let rolled = rollover_all_quota_states(
            &self.config.block_rules,
            &mut self.quota_states,
            now_utc,
            offset,
        );
        for id in &rolled {
            if let Some(st) = self.quota_states.get(id) {
                let _ = self.db.upsert_quota_state(st);
            }
        }
        if !expire_finished_detox_rules(&mut self.config.block_rules, now_utc).is_empty() {
            let _ = self.config.save();
            self.lock_guard
                .set_persistent_rules(self.config.block_rules.clone());
        }
        compute_effective_block_set(
            &self.config.block_rules,
            &self.evaluation_context(),
            &self.active_passes,
        )
    }

    fn revoke_all_passes_for_focus(&mut self) {
        if self.active_passes.is_empty() {
            return;
        }
        let revoked = revoke_passes_for_focus(
            &mut self.active_passes,
            &mut self.quota_states,
            now_utc_secs(),
        );
        for id in &revoked {
            if let Some(st) = self.quota_states.get(id) {
                let _ = self.db.upsert_quota_state(st);
            }
        }
        if !revoked.is_empty() {
            let _ = self.db.clear_active_passes();
        }
    }

    fn revoke_passes_disallowed_for_break(&mut self) {
        if self.active_passes.is_empty() {
            return;
        }
        let revoked = revoke_disallowed_passes_for_break(
            &self.config.block_rules,
            &mut self.active_passes,
            &mut self.quota_states,
            now_utc_secs(),
        );
        for id in &revoked {
            if let Some(st) = self.quota_states.get(id) {
                let _ = self.db.upsert_quota_state(st);
            }
            let _ = self.db.delete_active_pass(id);
        }
    }

    fn sync_tray_quota_menu(&self) {
        let Some(handles) = &self.tray_handles else {
            return;
        };
        let items = build_tray_quota_items(
            &self.config.block_rules,
            &self.quota_states,
            &self.active_passes,
            &self.evaluation_context(),
            local_utc_offset_secs(),
        );
        handles.sync_quota_passes(self.lang(), &items);
    }

    fn on_configurator_countdown_tick(&mut self) -> Task<Message> {
        if let Some(modal) = self.ratchet_modal.as_mut() {
            if let RatchetModalKind::FrictionL2 {
                wait_secs,
                elapsed_secs,
                ..
            } = &mut modal.kind
            {
                if *elapsed_secs < *wait_secs {
                    *elapsed_secs = elapsed_secs.saturating_add(1);
                }
            }
        }
        let now_utc = now_utc_secs();
        if self
            .active_passes
            .iter()
            .any(|p| p.expires_at_utc <= now_utc)
        {
            return self.on_blocking_maintenance_tick();
        }
        Task::none()
    }

    fn add_targets_to_rule(
        &mut self,
        rule_id: &str,
        kind: TargetKind,
        raw_items: &[String],
    ) -> TargetBatchReport {
        let report = apply_target_batch_to_rule(
            rule_id,
            kind,
            raw_items,
            &mut self.config.block_rules,
            now_utc_secs(),
        );
        if report.changed() {
            let _ = self.config.save();
            self.lock_guard
                .set_persistent_rules(self.config.block_rules.clone());
        }
        report
    }

    fn extend_detox_rule_24h(&mut self, rule_id: &str) -> Task<Message> {
        let now_utc = now_utc_secs();
        let Some(rule) = self.config.block_rules.iter_mut().find(|r| r.id == rule_id) else {
            return Task::none();
        };
        if let BlockingRuleMode::Detox { ends_at_utc } = &mut rule.mode {
            *ends_at_utc = (*ends_at_utc).max(now_utc) + 86_400;
            rule.enabled = true;
            let _ = self.config.save();
            self.lock_guard
                .set_persistent_rules(self.config.block_rules.clone());
            return self.reconcile_effective_blocks();
        }
        Task::none()
    }

    fn save_rule_editor(&mut self) -> Task<Message> {
        let Some(mut draft) = self.rule_editor.take() else {
            return Task::none();
        };
        let lang = self.lang();
        let now_utc = now_utc_secs();

        if let Some(existing_id) = draft.editing_rule_id.clone() {
            let Some(existing) = self
                .config
                .block_rules
                .iter()
                .find(|r| r.id == existing_id)
                .cloned()
            else {
                return Task::none();
            };
            match draft.to_block_rule(Some(&existing), &existing.id, now_utc) {
                Ok(updated) => {
                    return self.dispatch_rule_mutation(PendingRatchetAction::SaveRuleEdit {
                        rule_id: existing.id,
                        updated,
                    });
                }
                Err(err) => {
                    draft.validation_error = Some(err.localized(lang).to_string());
                    self.rule_editor = Some(draft);
                    return Task::none();
                }
            }
        }

        let new_id = format!("rule-{}", &Uuid::new_v4().simple().to_string()[..12]);
        match draft.to_block_rule(None, &new_id, now_utc) {
            Ok(new_rule) => {
                self.rule_domain_filter.clear();
                self.rule_show_all_domains = false;
                if new_rule.domains.len() <= crate::blocking_ui::DOMAIN_FILTER_THRESHOLD {
                    self.expanded_rule_id = Some(new_rule.id.clone());
                } else {
                    self.expanded_rule_id = None;
                }
                self.config.block_rules.push(new_rule);
                let _ = self.config.save();
                self.lock_guard
                    .set_persistent_rules(self.config.block_rules.clone());
                self.reconcile_effective_blocks()
            }
            Err(err) => {
                draft.validation_error = Some(err.localized(lang).to_string());
                self.rule_editor = Some(draft);
                Task::none()
            }
        }
    }

    fn dispatch_rule_mutation(&mut self, action: PendingRatchetAction) -> Task<Message> {
        let now_utc = now_utc_secs();
        let offset = local_utc_offset_secs();
        let lang = self.lang();

        let Some(rule) = self
            .config
            .block_rules
            .iter()
            .find(|r| r.id == action.rule_id())
            .cloned()
        else {
            return Task::none();
        };

        let mutation = match &action {
            PendingRatchetAction::ToggleEnabled { enable, .. } => {
                if *enable {
                    RuleMutation::Enable
                } else {
                    RuleMutation::Disable
                }
            }
            PendingRatchetAction::DeleteRule { .. } => RuleMutation::Delete,
            PendingRatchetAction::RemoveTarget { .. }
            | PendingRatchetAction::DetachPreset { .. }
            | PendingRatchetAction::AddException { .. } => RuleMutation::RemoveTarget,
            PendingRatchetAction::SaveRuleEdit { updated, .. } => {
                classify_rule_edit_mutation(&rule, updated, now_utc)
            }
        };

        let quota_remaining = if matches!(rule.mode, BlockingRuleMode::Quota { .. }) {
            Some(u64::from(
                effective_remaining_quota_secs(&rule, &self.quota_states, now_utc, offset).0,
            ))
        } else {
            None
        };

        let ctx = self.evaluation_context();
        match evaluate_rule_mutation(&rule, &mutation, &ctx, quota_remaining) {
            GuardDecision::Allowed => self.execute_ratchet_action(action),
            GuardDecision::RequiresConfirmation => {
                self.ratchet_modal = Some(RatchetModalState {
                    rule_id: rule.id,
                    rule_name: rule.name,
                    lock_level: rule.lock_level,
                    action,
                    kind: RatchetModalKind::ConfirmL1,
                });
                Task::none()
            }
            GuardDecision::RequiresFriction { wait_secs } => {
                self.ratchet_modal = Some(RatchetModalState {
                    rule_id: rule.id,
                    rule_name: rule.name,
                    lock_level: rule.lock_level,
                    action,
                    kind: RatchetModalKind::FrictionL2 {
                        wait_secs,
                        elapsed_secs: 0,
                        phrase_input: String::new(),
                        paste_blocked: false,
                    },
                });
                Task::none()
            }
            GuardDecision::RequiresCooldown { cooldown_secs } => {
                self.ratchet_modal = Some(RatchetModalState {
                    rule_id: rule.id,
                    rule_name: rule.name,
                    lock_level: rule.lock_level,
                    action,
                    kind: RatchetModalKind::CooldownL3Request { cooldown_secs },
                });
                Task::none()
            }
            GuardDecision::CooldownPending { remaining_secs } => {
                self.ratchet_modal = Some(RatchetModalState {
                    rule_id: rule.id,
                    rule_name: rule.name,
                    lock_level: rule.lock_level,
                    action,
                    kind: RatchetModalKind::CooldownL3Pending { remaining_secs },
                });
                Task::none()
            }
            GuardDecision::Denied { reason } => {
                let rem_str = match &reason {
                    hyperlock_core::GuardDenyReason::DetoxIrreversibleUntilExpiry {
                        remaining_secs,
                    } => Some(format_detox_remaining(*remaining_secs, lang)),
                    _ => None,
                };
                let msg = fmt_guard_deny_reason(lang, &reason, rem_str.as_deref());
                self.blocks_notice = Some(msg.clone());
                self.set_status_banner(msg);
                Task::none()
            }
        }
    }

    fn execute_ratchet_action(&mut self, action: PendingRatchetAction) -> Task<Message> {
        match action {
            PendingRatchetAction::ToggleEnabled { rule_id, enable } => {
                if let Some(rule) = self.config.block_rules.iter_mut().find(|r| r.id == rule_id) {
                    rule.enabled = enable;
                    if !enable {
                        rule.pending_unlock = None;
                    }
                }
                if !enable {
                    self.active_passes.retain(|p| p.rule_id != rule_id);
                    let _ = self.db.delete_active_pass(&rule_id);
                }
            }
            PendingRatchetAction::DeleteRule { rule_id } => {
                self.config.block_rules.retain(|r| r.id != rule_id);
                self.quota_states.remove(&rule_id);
                self.active_passes.retain(|p| p.rule_id != rule_id);
                let _ = self.db.delete_quota_state(&rule_id);
                let _ = self.db.delete_active_pass(&rule_id);
                if self.expanded_rule_id.as_deref() == Some(rule_id.as_str()) {
                    self.expanded_rule_id = None;
                }
            }
            PendingRatchetAction::RemoveTarget {
                rule_id,
                kind,
                target,
            } => {
                if let Some(rule) = self.config.block_rules.iter_mut().find(|r| r.id == rule_id) {
                    match kind {
                        RuleKind::Domain => rule.domains.retain(|d| d != &target),
                        RuleKind::App => rule.apps.retain(|a| a != &target),
                    }
                    rule.pending_unlock = None;
                }
            }
            PendingRatchetAction::DetachPreset { rule_id, preset_id } => {
                let lang = self.lang();
                let detached = if let Some(rule) =
                    self.config.block_rules.iter_mut().find(|r| r.id == rule_id)
                {
                    let changed = detach_preset_from_rule(rule, &preset_id);
                    rule.pending_unlock = None;
                    changed
                } else {
                    false
                };
                if detached {
                    let preset_name = find_preset(&preset_id)
                        .map(|p| match lang {
                            Lang::Es => p.name_es,
                            Lang::En => p.name_en,
                        })
                        .unwrap_or(preset_id.as_str());
                    let msg = fmt_preset_detached_notice(lang, preset_name);
                    self.blocks_notice = Some(msg.clone());
                    self.set_status_banner(msg);
                }
            }
            PendingRatchetAction::AddException {
                rule_id,
                kind,
                target,
            } => {
                let lang = self.lang();
                let added = if let Some(rule) =
                    self.config.block_rules.iter_mut().find(|r| r.id == rule_id)
                {
                    let changed = match kind {
                        RuleKind::Domain => add_rule_exception_domain(rule, &target),
                        RuleKind::App => add_rule_exception_app(rule, &target),
                    };
                    rule.pending_unlock = None;
                    changed
                } else {
                    false
                };
                if added {
                    self.rule_exception_input.clear();
                    let msg = fmt_exception_added_notice(lang, &target);
                    self.blocks_notice = Some(msg.clone());
                    self.set_status_banner(msg);
                }
            }
            PendingRatchetAction::SaveRuleEdit {
                rule_id,
                mut updated,
            } => {
                let became_non_quota = !matches!(updated.mode, BlockingRuleMode::Quota { .. });
                if became_non_quota {
                    self.active_passes.retain(|p| p.rule_id != rule_id);
                    let _ = self.db.delete_active_pass(&rule_id);
                }
                updated.pending_unlock = None;
                if let Some(slot) = self.config.block_rules.iter_mut().find(|r| r.id == rule_id) {
                    *slot = updated.normalized();
                }
            }
        }

        let _ = self.config.save();
        self.lock_guard
            .set_persistent_rules(self.config.block_rules.clone());
        self.reconcile_effective_blocks()
    }

    fn confirm_ratchet_modal(&mut self) -> Task<Message> {
        let Some(modal) = self.ratchet_modal.clone() else {
            return Task::none();
        };
        let lang = self.lang();
        match &modal.kind {
            RatchetModalKind::ConfirmL1 => {
                self.ratchet_modal = None;
                self.execute_ratchet_action(modal.action)
            }
            RatchetModalKind::FrictionL2 {
                wait_secs,
                elapsed_secs,
                phrase_input,
                ..
            } => {
                let target_phrase = strings(lang).ratchet_l2_phrase;
                if *elapsed_secs >= *wait_secs
                    && phrase_input.trim().eq_ignore_ascii_case(target_phrase)
                {
                    self.ratchet_modal = None;
                    self.execute_ratchet_action(modal.action)
                } else {
                    Task::none()
                }
            }
            RatchetModalKind::CooldownL3Request { .. } => self.request_l3_unlock_from_modal(),
            RatchetModalKind::CooldownL3Pending { .. } => {
                self.ratchet_modal = None;
                Task::none()
            }
        }
    }

    fn request_l3_unlock_from_modal(&mut self) -> Task<Message> {
        let Some(mut modal) = self.ratchet_modal.take() else {
            return Task::none();
        };
        let now_utc = now_utc_secs();
        let pending_opt = if let Some(rule) = self
            .config
            .block_rules
            .iter_mut()
            .find(|r| r.id == modal.rule_id)
        {
            request_l3_unlock(rule, now_utc);
            rule.pending_unlock
        } else {
            None
        };
        if let Some(pending) = pending_opt {
            let _ = self.config.save();
            modal.kind = RatchetModalKind::CooldownL3Pending {
                remaining_secs: (pending.unlocks_at_utc - now_utc).max(1),
            };
            self.ratchet_modal = Some(modal);
        }
        Task::none()
    }

    fn cancel_l3_unlock_for_rule(&mut self, rule_id: &str) -> Task<Message> {
        if let Some(rule) = self.config.block_rules.iter_mut().find(|r| r.id == rule_id) {
            cancel_l3_unlock(rule);
            let _ = self.config.save();
        }
        if self
            .ratchet_modal
            .as_ref()
            .is_some_and(|m| m.rule_id == rule_id)
        {
            self.ratchet_modal = None;
        }
        Task::none()
    }

    fn start_quota_pass(&mut self, rule_id: &str) -> Task<Message> {
        let lang = self.lang();
        let Some(rule) = self
            .config
            .block_rules
            .iter()
            .find(|r| r.id == rule_id)
            .cloned()
        else {
            let msg = fmt_pass_error_notice(lang, &PassError::RuleNotFound);
            self.blocks_notice = Some(msg.clone());
            self.set_status_banner(msg);
            return Task::none();
        };

        let now_utc = now_utc_secs();
        let offset = local_utc_offset_secs();
        let (reset_hour, pass_mins) = match &rule.mode {
            BlockingRuleMode::Quota {
                source,
                pass_duration_minutes,
                ..
            } => (quota_reset_hour(source), *pass_duration_minutes),
            _ => {
                let msg = fmt_pass_error_notice(lang, &PassError::NotAQuotaRule);
                self.blocks_notice = Some(msg.clone());
                self.set_status_banner(msg);
                return Task::none();
            }
        };

        let ctx = self.evaluation_context();
        let cycle_start = compute_quota_cycle_start(now_utc, reset_hour, offset);
        let state = self
            .quota_states
            .entry(rule.id.clone())
            .or_insert_with(|| RuleQuotaState::new(rule.id.clone(), cycle_start));

        match start_pass(&rule, state, &mut self.active_passes, &ctx, offset) {
            Ok(pass) => {
                let _ = self.db.upsert_quota_state(state);
                let _ = self.db.upsert_active_pass(&pass);
                let msg = fmt_pass_started_notice(lang, &rule.name, pass_mins);
                self.blocks_notice = Some(msg.clone());
                self.set_status_banner(msg);
                self.reconcile_effective_blocks()
            }
            Err(err) => {
                let msg = fmt_pass_error_notice(lang, &err);
                self.blocks_notice = Some(msg.clone());
                self.set_status_banner(msg);
                Task::none()
            }
        }
    }

    fn end_quota_pass(&mut self, rule_id: &str) -> Task<Message> {
        let revoked = revoke_pass(
            rule_id,
            &mut self.active_passes,
            &mut self.quota_states,
            now_utc_secs(),
        );
        if !revoked {
            return Task::none();
        }
        if let Some(st) = self.quota_states.get(rule_id) {
            let _ = self.db.upsert_quota_state(st);
        }
        let _ = self.db.delete_active_pass(rule_id);
        let rule_name = self
            .config
            .block_rules
            .iter()
            .find(|r| r.id == rule_id)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| rule_id.to_string());
        let msg = fmt_pass_ended_notice(self.lang(), &rule_name);
        self.blocks_notice = Some(msg.clone());
        self.set_status_banner(msg);
        self.reconcile_effective_blocks()
    }

    fn on_blocking_maintenance_tick(&mut self) -> Task<Message> {
        let now_utc = now_utc_secs();
        let offset = local_utc_offset_secs();

        let expired_passes = prune_expired_passes(&mut self.active_passes, now_utc);
        for id in &expired_passes {
            let _ = self.db.delete_active_pass(id);
        }

        let expired_detox = expire_finished_detox_rules(&mut self.config.block_rules, now_utc);
        if !expired_detox.is_empty() {
            let _ = self.config.save();
            self.lock_guard
                .set_persistent_rules(self.config.block_rules.clone());
        }

        let rolled_over = rollover_all_quota_states(
            &self.config.block_rules,
            &mut self.quota_states,
            now_utc,
            offset,
        );
        for id in &rolled_over {
            if let Some(st) = self.quota_states.get(id) {
                let _ = self.db.upsert_quota_state(st);
            }
        }

        let mut tasks = Vec::new();
        if !expired_passes.is_empty() {
            let (title, body) = match self.lang() {
                Lang::Es => (
                    "Pase temporal finalizado".to_string(),
                    "El tiempo del pase terminó y el bloqueo volvió a activarse.".to_string(),
                ),
                Lang::En => (
                    "Temporary pass ended".to_string(),
                    "Pass time expired and rule blocking is active again.".to_string(),
                ),
            };
            tasks.push(spawn_completion_alert(
                Arc::clone(&self.platform),
                None,
                Some((title, body)),
            ));
        }

        if !expired_passes.is_empty() || !expired_detox.is_empty() {
            tasks.push(self.reconcile_effective_blocks());
        } else if !rolled_over.is_empty() {
            self.sync_tray_quota_menu();
        }

        if tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(tasks)
        }
    }

    fn reconcile_effective_blocks(&mut self) -> Task<Message> {
        let effective = self.current_effective_block_set();
        self.sync_tray_quota_menu();
        let dnd_enabled = self.timer.is_lock_active();
        let guard = Arc::clone(&self.lock_guard);
        let task = Task::perform(
            async move {
                match tokio::task::spawn_blocking(move || {
                    guard.reconcile_blocks(&effective, dnd_enabled).map(|_| ())
                })
                .await
                {
                    Ok(res) => res,
                    Err(err) => Err(format!("Error reconciliando bloqueos: {err}")),
                }
            },
            if dnd_enabled {
                Message::LocksActivated
            } else {
                Message::LocksDeactivated
            },
        );
        task
    }

    fn reconcile_persistent_on_exit(&mut self) {
        let now_utc = now_utc_secs();
        self.revoke_all_passes_for_focus();
        let _ = expire_finished_detox_rules(&mut self.config.block_rules, now_utc);
        self.lock_guard
            .set_persistent_rules(self.config.block_rules.clone());
        let persistent = compute_persistent_block_set(&self.config.block_rules, now_utc);
        let _ = self.lock_guard.reconcile_blocks(&persistent, false);
    }

    fn release_locks_and_close_friction(&mut self) -> Task<Message> {
        let reconcile_task = self.reconcile_effective_blocks();
        if let Some(id) = self.friction_window.take() {
            Task::batch([reconcile_task, window::close(id)])
        } else {
            reconcile_task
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

    fn current_bubble_size(&self) -> Size {
        Size::new(BUBBLE_WIDTH, BUBBLE_HEIGHT)
    }

    fn sync_bubble_geometry(&mut self) -> Task<Message> {
        let Some(id) = self.bubble_window else {
            return Task::none();
        };
        let size = self.current_bubble_size();
        let mut tasks = vec![window::resize(id, size)];
        if let Some(pos) = self.compute_bubble_target_point() {
            tasks.push(self.move_bubble_programmatic(id, pos));
        }
        Task::batch(tasks)
    }

    fn toggle_bubble_window(&mut self) -> Task<Message> {
        if let Some(id) = self.bubble_window {
            if self.bubble_visible {
                self.bubble_visible = false;
                self.bubble_hovered = false;
                self.bubble_hidden_by_blur_at = None;
                self.bubble_snap_anim = None;
                self.bubble_drag_active = false;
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
                let size = self.current_bubble_size();
                let mut tasks = vec![
                    window::change_mode(id, window::Mode::Windowed),
                    window::resize(id, size),
                    window::change_level(id, level),
                    window::gain_focus(id),
                ];
                if let Some(pos) = self.compute_bubble_target_point() {
                    tasks.push(self.move_bubble_programmatic(id, pos));
                }
                Task::batch(tasks)
            }
        } else {
            self.open_bubble_window()
        }
    }

    fn compute_bubble_target_point(&self) -> Option<Point> {
        let monitors = self.platform.list_monitor_work_areas();
        if monitors.is_empty() {
            return match self.config.bubble_placement {
                BubblePlacement::Free { x, y } => Some(Point::new(x.max(4.0), y.max(4.0))),
                BubblePlacement::Anchor(_) => None,
            };
        }
        let (x, y) = resolve_startup_position(
            &self.config.bubble_placement,
            (BUBBLE_WIDTH, BUBBLE_HEIGHT),
            &monitors,
            self.config.edge_margin_px,
        );
        Some(Point::new(x, y))
    }

    fn record_programmatic_bubble_move(&mut self, pos: Point) {
        self.bubble_position = Some(pos);
        self.last_programmatic_bubble_move = Some((pos, Instant::now()));
    }

    fn move_bubble_programmatic(&mut self, id: window::Id, pos: Point) -> Task<Message> {
        self.record_programmatic_bubble_move(pos);
        window::move_to(id, pos)
    }

    fn is_programmatic_bubble_move(&self, point: Point) -> bool {
        if let Some((expected, emitted_at)) = self.last_programmatic_bubble_move {
            if emitted_at.elapsed() < Duration::from_millis(320)
                && (point.x - expected.x).abs() <= 2.5
                && (point.y - expected.y).abs() <= 2.5
            {
                return true;
            }
        }
        self.bubble_snap_anim.is_some() && !self.bubble_drag_active
    }

    fn start_snap_animation(
        &mut self,
        start: Point,
        target: Point,
        final_placement: BubblePlacement,
        anchor_hint: BubbleAnchor,
    ) -> Task<Message> {
        const SNAP_STEPS: u8 = 9;
        const SNAP_STEP_MS: u64 = 15;

        let dx = target.x - start.x;
        let dy = target.y - start.y;
        let distance = (dx * dx + dy * dy).sqrt();

        let Some(id) = self.bubble_window.filter(|_| self.bubble_visible) else {
            self.bubble_snap_anim = None;
            self.commit_bubble_placement(final_placement, anchor_hint);
            return Task::none();
        };

        if !distance.is_finite() || distance <= 1.0 {
            self.bubble_snap_anim = None;
            self.commit_bubble_placement(final_placement, anchor_hint);
            return Task::none();
        }

        self.bubble_drag_seq = self.bubble_drag_seq.wrapping_add(1);
        let anim_id = self.bubble_drag_seq;
        self.bubble_snap_anim = Some(BubbleSnapAnimation {
            id: anim_id,
            start,
            target,
            final_placement,
            anchor_hint,
            total_steps: SNAP_STEPS,
        });

        let first_pos = ease_out_cubic_point(start, target, 1, SNAP_STEPS);
        let move_task = self.move_bubble_programmatic(id, first_pos);
        let next_task = Task::perform(
            tokio::time::sleep(Duration::from_millis(SNAP_STEP_MS)),
            move |_| Message::SnapAnimationStep(anim_id, 2),
        );
        Task::batch([move_task, next_task])
    }

    fn handle_snap_animation_step(&mut self, anim_id: u64, step: u8) -> Task<Message> {
        const SNAP_STEP_MS: u64 = 15;

        let Some(anim) = self.bubble_snap_anim else {
            return Task::none();
        };
        if anim.id != anim_id || self.bubble_drag_active {
            return Task::none();
        }
        let Some(id) = self.bubble_window.filter(|_| self.bubble_visible) else {
            self.bubble_snap_anim = None;
            return Task::none();
        };

        if step >= anim.total_steps {
            self.bubble_snap_anim = None;
            let move_task = self.move_bubble_programmatic(id, anim.target);
            self.commit_bubble_placement(anim.final_placement, anim.anchor_hint);
            return move_task;
        }

        let pos = ease_out_cubic_point(anim.start, anim.target, step, anim.total_steps);
        let move_task = self.move_bubble_programmatic(id, pos);
        let next_step = step.saturating_add(1);
        let next_task = Task::perform(
            tokio::time::sleep(Duration::from_millis(SNAP_STEP_MS)),
            move |_| Message::SnapAnimationStep(anim_id, next_step),
        );
        Task::batch([move_task, next_task])
    }

    fn commit_bubble_placement(&mut self, placement: BubblePlacement, anchor_hint: BubbleAnchor) {
        let placement_changed = self.config.bubble_placement != placement;
        let anchor_changed = self.config.bubble_anchor != anchor_hint;
        self.config.bubble_placement = placement;
        self.config.bubble_anchor = anchor_hint;
        if placement_changed || anchor_changed {
            let _ = self.config.save();
        }
    }

    fn bubble_window_position(&self) -> (window::Position, Option<Point>) {
        if let Some(point) = self.compute_bubble_target_point() {
            return (window::Position::Specific(point), Some(point));
        }
        let anchor = match self.config.bubble_placement {
            BubblePlacement::Anchor(a) => a,
            BubblePlacement::Free { .. } => self.config.bubble_anchor,
        };
        let pos = match anchor {
            BubbleAnchor::TopLeft => window::Position::SpecificWith(|win, mon| {
                compute_anchor_point_for_bounds(
                    BubbleAnchor::TopLeft,
                    0.0,
                    0.0,
                    mon.width,
                    mon.height,
                    win.width,
                    win.height,
                    36.0,
                    56.0,
                )
            }),
            BubbleAnchor::TopCenter => window::Position::SpecificWith(|win, mon| {
                compute_anchor_point_for_bounds(
                    BubbleAnchor::TopCenter,
                    0.0,
                    0.0,
                    mon.width,
                    mon.height,
                    win.width,
                    win.height,
                    36.0,
                    56.0,
                )
            }),
            BubbleAnchor::TopRight => window::Position::SpecificWith(|win, mon| {
                compute_anchor_point_for_bounds(
                    BubbleAnchor::TopRight,
                    0.0,
                    0.0,
                    mon.width,
                    mon.height,
                    win.width,
                    win.height,
                    36.0,
                    56.0,
                )
            }),
            BubbleAnchor::BottomLeft => window::Position::SpecificWith(|win, mon| {
                compute_anchor_point_for_bounds(
                    BubbleAnchor::BottomLeft,
                    0.0,
                    0.0,
                    mon.width,
                    mon.height,
                    win.width,
                    win.height,
                    36.0,
                    56.0,
                )
            }),
            BubbleAnchor::BottomCenter => window::Position::SpecificWith(|win, mon| {
                compute_anchor_point_for_bounds(
                    BubbleAnchor::BottomCenter,
                    0.0,
                    0.0,
                    mon.width,
                    mon.height,
                    win.width,
                    win.height,
                    36.0,
                    56.0,
                )
            }),
            BubbleAnchor::BottomRight => window::Position::SpecificWith(|win, mon| {
                compute_anchor_point_for_bounds(
                    BubbleAnchor::BottomRight,
                    0.0,
                    0.0,
                    mon.width,
                    mon.height,
                    win.width,
                    win.height,
                    36.0,
                    56.0,
                )
            }),
        };
        (pos, None)
    }

    fn open_bubble_window(&mut self) -> Task<Message> {
        if let Some(id) = self.bubble_window {
            self.bubble_visible = true;
            self.bubble_shown_at = Some(Instant::now());
            return Task::batch([
                window::change_mode(id, window::Mode::Windowed),
                self.sync_bubble_geometry(),
                window::gain_focus(id),
            ]);
        }
        let level = if self.is_pinned {
            window::Level::AlwaysOnTop
        } else {
            window::Level::Normal
        };
        let (position, known_point) = self.bubble_window_position();
        if let Some(pt) = known_point {
            self.record_programmatic_bubble_move(pt);
        }
        let settings = resident_window_settings(self.current_bubble_size(), position, level, true);
        let (id, task) = window::open(settings);
        self.bubble_window = Some(id);
        self.bubble_visible = true;
        self.bubble_shown_at = Some(Instant::now());
        let platform = self.platform.clone();
        Task::batch([
            task.then(move |opened_id| {
                Task::batch([
                    apply_resident_window_effects(opened_id, platform.clone(), true),
                    window::get_scale_factor(opened_id).map(Message::BubbleScaleFactorChanged),
                ])
            }),
            window::gain_focus(id),
        ])
    }

    fn open_configurator_window(&mut self) -> Task<Message> {
        if let Some(id) = self.configurator_window {
            let focus = window::gain_focus(id);
            if self.config_tab == ConfigTab::Blocks {
                return Task::batch([
                    focus,
                    self.spawn_refresh_open_windows(),
                    spawn_service_status_check(Arc::clone(&self.platform)),
                ]);
            }
            return focus;
        }
        let settings = resident_window_settings(
            Size::new(CONFIGURATOR_WIDTH, CONFIGURATOR_HEIGHT),
            window::Position::Centered,
            window::Level::Normal,
            false,
        );
        let (id, task) = window::open(settings);
        self.configurator_window = Some(id);
        let platform = self.platform.clone();
        let mut tasks = vec![
            task.then(move |opened_id| {
                apply_resident_window_effects(opened_id, platform.clone(), false)
            }),
            window::gain_focus(id),
        ];
        if self.config_tab == ConfigTab::Blocks {
            tasks.push(self.spawn_refresh_open_windows());
            tasks.push(spawn_service_status_check(Arc::clone(&self.platform)));
        }
        Task::batch(tasks)
    }

    fn open_friction_window(&mut self) -> Task<Message> {
        if let Some(id) = self.friction_window {
            return window::gain_focus(id);
        }
        let settings = resident_window_settings(
            Size::new(640.0, 420.0),
            window::Position::Centered,
            window::Level::AlwaysOnTop,
            false,
        );
        let (id, task) = window::open(settings);
        self.friction_window = Some(id);
        let platform = self.platform.clone();
        Task::batch([
            task.then(move |opened_id| {
                apply_resident_window_effects(opened_id, platform.clone(), false)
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
            false,
        );
        let (id, task) = window::open(settings);
        self.braindump_window = Some(id);
        let platform = self.platform.clone();
        Task::batch([
            task.then(move |opened_id| {
                apply_resident_window_effects(opened_id, platform.clone(), false)
            }),
            window::gain_focus(id),
            text_input::focus(views::braindump::input_id()),
        ])
    }

    fn open_onboarding_window(&mut self, mode: OnboardingMode) -> Task<Message> {
        if let Some(id) = self.onboarding_window {
            if let Some(state) = self.onboarding.as_mut() {
                if state.mode != mode {
                    *state = OnboardingState::new(mode, &self.config);
                }
            } else {
                self.onboarding = Some(OnboardingState::new(mode, &self.config));
            }
            return window::gain_focus(id);
        }
        self.onboarding = Some(OnboardingState::new(mode, &self.config));
        let settings = resident_window_settings(
            Size::new(ONBOARDING_WIDTH, ONBOARDING_HEIGHT),
            window::Position::Centered,
            window::Level::Normal,
            false,
        );
        let (id, task) = window::open(settings);
        self.onboarding_window = Some(id);
        let platform = self.platform.clone();
        Task::batch([
            task.then(move |opened_id| {
                apply_resident_window_effects(opened_id, platform.clone(), false)
            }),
            window::gain_focus(id),
            spawn_service_status_check(Arc::clone(&self.platform)),
        ])
    }

    fn complete_onboarding(&mut self, apply_step3: bool) -> Task<Message> {
        let Some(state) = self.onboarding.take() else {
            if let Some(id) = self.onboarding_window.take() {
                return window::close(id);
            }
            return Task::none();
        };
        if apply_step3 {
            apply_onboarding_presets_to_config(
                &mut self.config,
                state.mode,
                &state.selected_presets,
            );
            self.lock_guard
                .set_persistent_rules(self.config.block_rules.clone());
        }
        if state.mode == OnboardingMode::FirstRun {
            self.config.onboarding_completed = true;
            let _ = self.config.save();
        } else if apply_step3 {
            let _ = self.config.save();
        }
        let mut tasks = Vec::new();
        if let Some(id) = self.onboarding_window.take() {
            tasks.push(window::close(id));
        }
        if state.mode == OnboardingMode::FirstRun {
            tasks.push(self.open_bubble_window());
        }
        Task::batch(tasks)
    }

    fn open_whats_new(&mut self) -> Task<Message> {
        let url = current_release_tag_url();
        if let Err(err) = open_url_in_os(&url) {
            self.set_status_banner(err);
        }
        self.mark_current_version_seen();
        Task::none()
    }

    fn mark_current_version_seen(&mut self) {
        let current = env!("CARGO_PKG_VERSION").to_string();
        self.has_unseen_update = false;
        if self.config.last_seen_version.as_deref() != Some(current.as_str()) {
            self.config.last_seen_version = Some(current);
            let _ = self.config.save();
        }
    }

    fn start_update_download(&mut self, auto_install: bool) -> Task<Message> {
        let UpdateStatus::Available(info) = self.update_status.clone() else {
            return Task::none();
        };
        let (Some(url), Some(name)) = (info.asset_download_url.clone(), info.asset_name.clone())
        else {
            self.auto_install_on_download = false;
            let _ = open_url_in_os(&info.html_url);
            return Task::none();
        };
        self.auto_install_on_download = auto_install;
        self.update_status = UpdateStatus::Downloading(info);
        Task::perform(
            async move {
                match tokio::task::spawn_blocking(move || {
                    download_release_asset(&url, &name, env!("CARGO_PKG_VERSION"))
                })
                .await
                {
                    Ok(res) => res,
                    Err(e) => Err(format!("Error de descarga: {e}")),
                }
            },
            Message::UpdateDownloaded,
        )
    }

    fn launch_installer_and_exit(&mut self, saved_path: &std::path::Path) -> Task<Message> {
        self.reconcile_persistent_on_exit();
        match launch_update_installer(saved_path) {
            Ok(true) => iced::exit(),
            Ok(false) => {
                self.set_status_banner(strings(self.lang()).banner_installer_opened);
                Task::none()
            }
            Err(err) => {
                log_diagnostic("updater", &err);
                self.set_status_banner(err);
                Task::none()
            }
        }
    }

    fn update_status_summary(&self) -> String {
        match (self.lang(), &self.update_status) {
            (Lang::Es, UpdateStatus::Idle) => "Sin comprobar".to_string(),
            (Lang::En, UpdateStatus::Idle) => "Not checked".to_string(),
            (Lang::Es, UpdateStatus::Checking) => "Comprobando...".to_string(),
            (Lang::En, UpdateStatus::Checking) => "Checking...".to_string(),
            (Lang::Es, UpdateStatus::UpToDate) => "Al día".to_string(),
            (Lang::En, UpdateStatus::UpToDate) => "Up to date".to_string(),
            (Lang::Es, UpdateStatus::Available(info)) => format!("Disponible {}", info.tag),
            (Lang::En, UpdateStatus::Available(info)) => format!("Available {}", info.tag),
            (Lang::Es, UpdateStatus::Unavailable) => "No accesible".to_string(),
            (Lang::En, UpdateStatus::Unavailable) => "Unavailable".to_string(),
            (Lang::Es, UpdateStatus::Downloading(info)) => format!("Descargando {}", info.tag),
            (Lang::En, UpdateStatus::Downloading(info)) => format!("Downloading {}", info.tag),
            (Lang::Es, UpdateStatus::Downloaded { release, .. }) => {
                format!("Descargada {}", release.tag)
            }
            (Lang::En, UpdateStatus::Downloaded { release, .. }) => {
                format!("Downloaded {}", release.tag)
            }
        }
    }
}

fn spawn_update_check() -> Task<Message> {
    Task::perform(
        async {
            match tokio::task::spawn_blocking(move || {
                check_latest_release(env!("CARGO_PKG_VERSION"))
            })
            .await
            {
                Ok(status) => status,
                Err(_) => UpdateStatus::Unavailable,
            }
        },
        Message::UpdatesChecked,
    )
}

fn spawn_service_status_check(platform: Arc<dyn PlatformProvider>) -> Task<Message> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || platform.web_blocker_service_status())
                .await
                .unwrap_or_default()
        },
        Message::ServiceStatusRefreshed,
    )
}

fn spawn_startup_reconcile(
    guard: Arc<ActiveLockGuard>,
    startup_effective: EffectiveBlockSet,
) -> Task<Message> {
    let was_empty_expectation = startup_effective.domains.is_empty();
    Task::perform(
        async move {
            match tokio::task::spawn_blocking(move || {
                guard.reconcile_blocks(&startup_effective, false)
            })
            .await
            {
                Ok(Ok(changed)) => Ok(was_empty_expectation && changed),
                Ok(Err(err)) => Err(err),
                Err(err) => Err(format!("Error comprobando recuperación hosts: {err}")),
            }
        },
        Message::OrphanedHostsRecovered,
    )
}

fn spawn_completion_alert(
    platform: Arc<dyn PlatformProvider>,
    chime: Option<ChimeKind>,
    notification: Option<(String, String)>,
) -> Task<Message> {
    if chime.is_none() && notification.is_none() {
        return Task::none();
    }
    Task::perform(
        async move {
            let _ = tokio::task::spawn_blocking(move || {
                if let Some(kind) = chime {
                    if let Err(err) = platform.play_completion_chime(kind) {
                        eprintln!("[hyperlock] play_completion_chime failed: {err}");
                    }
                }
                if let Some((title, body)) = notification {
                    if let Err(err) = platform.send_completion_notification(&title, &body) {
                        eprintln!("[hyperlock] send_completion_notification failed: {err}");
                    }
                }
            })
            .await;
        },
        |()| Message::CompletionAlertDispatched,
    )
}

fn spawn_presence_poll(
    platform: Arc<dyn PlatformProvider>,
    max_reading_idle_mins: u32,
    extra_allowed_apps: Vec<String>,
) -> Task<Message> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                let idle_ms = platform.idle_duration_ms();
                let session_locked = platform.is_session_locked();
                let foreground_app = platform.active_foreground_app();
                classify_presence(
                    idle_ms,
                    session_locked,
                    foreground_app.as_deref(),
                    max_reading_idle_mins,
                    &extra_allowed_apps,
                )
            })
            .await
            .unwrap_or(UserPresence::Active)
        },
        Message::PresenceSampled,
    )
}

fn is_modifier_only_key(key: &keyboard::Key) -> bool {
    matches!(
        key,
        keyboard::Key::Named(
            keyboard::key::Named::Shift
                | keyboard::key::Named::Control
                | keyboard::key::Named::Alt
                | keyboard::key::Named::AltGraph
                | keyboard::key::Named::Super
                | keyboard::key::Named::Meta
                | keyboard::key::Named::Hyper
                | keyboard::key::Named::CapsLock
                | keyboard::key::Named::NumLock
                | keyboard::key::Named::ScrollLock
                | keyboard::key::Named::Fn
                | keyboard::key::Named::FnLock
        )
    )
}

fn hotkey_string_from_iced(key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Option<String> {
    let key_part = match key {
        keyboard::Key::Named(named) => match named {
            keyboard::key::Named::Space => "Space".to_string(),
            keyboard::key::Named::Enter => "Enter".to_string(),
            keyboard::key::Named::Tab => "Tab".to_string(),
            keyboard::key::Named::Backspace => "Backspace".to_string(),
            keyboard::key::Named::Delete => "Delete".to_string(),
            keyboard::key::Named::Insert => "Insert".to_string(),
            keyboard::key::Named::Home => "Home".to_string(),
            keyboard::key::Named::End => "End".to_string(),
            keyboard::key::Named::PageUp => "PageUp".to_string(),
            keyboard::key::Named::PageDown => "PageDown".to_string(),
            keyboard::key::Named::ArrowUp => "ArrowUp".to_string(),
            keyboard::key::Named::ArrowDown => "ArrowDown".to_string(),
            keyboard::key::Named::ArrowLeft => "ArrowLeft".to_string(),
            keyboard::key::Named::ArrowRight => "ArrowRight".to_string(),
            keyboard::key::Named::F1 => "F1".to_string(),
            keyboard::key::Named::F2 => "F2".to_string(),
            keyboard::key::Named::F3 => "F3".to_string(),
            keyboard::key::Named::F4 => "F4".to_string(),
            keyboard::key::Named::F5 => "F5".to_string(),
            keyboard::key::Named::F6 => "F6".to_string(),
            keyboard::key::Named::F7 => "F7".to_string(),
            keyboard::key::Named::F8 => "F8".to_string(),
            keyboard::key::Named::F9 => "F9".to_string(),
            keyboard::key::Named::F10 => "F10".to_string(),
            keyboard::key::Named::F11 => "F11".to_string(),
            keyboard::key::Named::F12 => "F12".to_string(),
            _ => return None,
        },
        keyboard::Key::Character(ch) => {
            let trimmed = ch.trim();
            if trimmed.chars().count() != 1 {
                return None;
            }
            let c = trimmed.chars().next()?;
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase().to_string()
            } else {
                return None;
            }
        }
        keyboard::Key::Unidentified => return None,
    };

    let has_primary_mod = modifiers.control() || modifiers.alt() || modifiers.logo();
    let is_function_key = key_part.starts_with('F') && key_part.len() >= 2;
    if !has_primary_mod && !(modifiers.shift() && is_function_key) {
        return None;
    }

    let mut parts = Vec::new();
    if modifiers.control() {
        parts.push("Control".to_string());
    }
    if modifiers.alt() {
        parts.push("Alt".to_string());
    }
    if modifiers.shift() {
        parts.push("Shift".to_string());
    }
    if modifiers.logo() {
        parts.push("Super".to_string());
    }
    parts.push(key_part);

    let candidate = parts.join("+");
    candidate.parse::<HotKey>().ok().map(|_| candidate)
}

fn load_window_icon() -> Option<window::Icon> {
    let rgba = include_bytes!(concat!(env!("OUT_DIR"), "/window_icon_64.rgba")).to_vec();
    window::icon::from_rgba(rgba, 64, 64).ok()
}

fn resident_window_settings(
    size: Size,
    position: window::Position,
    level: window::Level,
    transparent: bool,
) -> window::Settings {
    #[allow(unused_mut)]
    let mut settings = window::Settings {
        size,
        position,
        resizable: false,
        decorations: false,
        transparent,
        level,
        icon: load_window_icon(),
        exit_on_close_request: true,
        ..Default::default()
    };

    #[cfg(target_os = "windows")]
    {
        settings.platform_specific.skip_taskbar = true;
    }

    #[cfg(target_os = "linux")]
    {
        settings.platform_specific.application_id = "hyperlock".to_string();
    }

    settings
}

fn apply_resident_window_effects(
    id: window::Id,
    platform: Arc<dyn PlatformProvider>,
    rounded: bool,
) -> Task<Message> {
    window::run_with_handle(id, move |handle| {
        let _ = platform.configure_resident_app();
        let _ = platform.apply_skip_taskbar(&handle);

        if rounded {
            let _ = platform.apply_rounded_corners(&handle);
        }
    })
    .map(|_| Message::WindowPrepared)
}

fn timer_config_from_app(cfg: &AppConfig) -> TimerConfig {
    TimerConfig {
        focus_duration_mins: cfg.focus_duration_mins,
        short_break_mins: cfg.short_break_mins,
        long_break_mins: cfg.long_break_mins,
        max_flow_extension_mins: cfg.max_flow_extension_mins,
        end_of_focus: match cfg.end_of_focus {
            EndOfFocusAction::AskInPill => EndOfFocusMode::AskInPill,
            EndOfFocusAction::AutoBreak => EndOfFocusMode::AutoBreak,
            EndOfFocusAction::AutoFlow => EndOfFocusMode::AutoFlow,
        },
        strict_break_mode: cfg.strict_break_mode,
        strict_break_grace_secs: cfg.strict_break_grace_secs,
        long_break_interval: 4,
        proportional_break_enabled: cfg.proportional_break_enabled,
        flowtime_break_divisor: cfg.flowtime_break_divisor,
        max_proportional_break_minutes: cfg.max_proportional_break_minutes,
        flow_nudge_enabled: cfg.flow_nudge_enabled,
        flow_nudge_minutes: cfg.flow_nudge_minutes,
        strict_break_behavior: match cfg.strict_break_behavior {
            StrictBreakBehavior::ResetTimer => CoreStrictBreakBehavior::ResetTimer,
            StrictBreakBehavior::GentleReminder => CoreStrictBreakBehavior::GentleReminder,
        },
        passive_reading_auto_flow: cfg.passive_reading_auto_flow,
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

fn now_utc_secs() -> i64 {
    Utc::now().timestamp()
}

fn local_utc_offset_secs() -> i64 {
    i64::from(chrono::Local::now().offset().local_minus_utc())
}

fn extract_blacklist_targets(records: &[BlockRuleRecord]) -> (Vec<String>, Vec<String>) {
    let mut domains = Vec::new();
    let mut apps = Vec::new();
    for rec in records {
        if rec.list_mode != ListMode::Blacklist {
            continue;
        }
        match rec.rule_type {
            RuleType::Domain => domains.push(rec.pattern.clone()),
            RuleType::App => apps.push(rec.pattern.clone()),
        }
    }
    (domains, apps)
}

fn apply_step(current: u64, delta: i64, min: u64, max: u64) -> u64 {
    let next = (current as i64).saturating_add(delta);
    let clamped = next.clamp(min as i64, max as i64);
    u64::try_from(clamped).unwrap_or(min)
}

fn step_short_break_mins(current: u64, dir: i32) -> u64 {
    if dir >= 0 {
        if current < 5 {
            5
        } else {
            let next_mult = ((current / 5) + 1).saturating_mul(5);
            next_mult.min(60)
        }
    } else if current <= 5 {
        1
    } else if current.is_multiple_of(5) {
        current.saturating_sub(5).max(1)
    } else {
        (current / 5).saturating_mul(5).max(1)
    }
}

fn should_require_friction_on_stop(state: &TimerState) -> bool {
    matches!(state, TimerState::Focus { .. })
}

fn ease_out_cubic_point(start: Point, target: Point, step: u8, total_steps: u8) -> Point {
    let denom = f32::from(total_steps.max(1));
    let t = (f32::from(step) / denom).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powi(3);
    Point::new(
        start.x + (target.x - start.x) * eased,
        start.y + (target.y - start.y) * eased,
    )
}

fn compute_anchor_point_for_bounds(
    anchor: BubbleAnchor,
    area_x: f32,
    area_y: f32,
    area_w: f32,
    area_h: f32,
    win_w: f32,
    win_h: f32,
    margin_top: f32,
    margin_bottom: f32,
) -> Point {
    let x_left = area_x + BUBBLE_MARGIN;
    let x_center = area_x + ((area_w - win_w) / 2.0).max(BUBBLE_MARGIN);
    let x_right = (area_x + area_w - win_w - BUBBLE_MARGIN).max(x_left);

    let y_top = area_y + margin_top;
    let y_bottom = (area_y + area_h - win_h - margin_bottom).max(y_top);

    let (x, y) = match anchor {
        BubbleAnchor::TopLeft => (x_left, y_top),
        BubbleAnchor::TopCenter => (x_center, y_top),
        BubbleAnchor::TopRight => (x_right, y_top),
        BubbleAnchor::BottomLeft => (x_left, y_bottom),
        BubbleAnchor::BottomCenter => (x_center, y_bottom),
        BubbleAnchor::BottomRight => (x_right, y_bottom),
    };
    Point::new(x, y)
}

#[cfg(test)]
mod tests {
    use hyperlock_config::BubbleAnchor;

    use super::{compute_anchor_point_for_bounds, step_short_break_mins};

    #[test]
    fn short_break_stepping_snaps_to_1_5_10_15() {
        let mut val = 1;
        let mut up = Vec::new();
        for _ in 0..5 {
            val = step_short_break_mins(val, 1);
            up.push(val);
        }
        assert_eq!(up, vec![5, 10, 15, 20, 25]);

        let mut down = Vec::new();
        for _ in 0..5 {
            val = step_short_break_mins(val, -1);
            down.push(val);
        }
        assert_eq!(down, vec![20, 15, 10, 5, 1]);
        assert_eq!(step_short_break_mins(1, -1), 1);
        assert_eq!(step_short_break_mins(60, 1), 60);
    }

    #[test]
    fn anchor_coordinates_cover_all_6_positions() {
        let p = |a| {
            compute_anchor_point_for_bounds(a, 0.0, 0.0, 1920.0, 1040.0, 320.0, 52.0, 16.0, 16.0)
        };
        assert_eq!(p(BubbleAnchor::TopLeft), iced::Point::new(16.0, 16.0));
        assert_eq!(p(BubbleAnchor::TopCenter), iced::Point::new(800.0, 16.0));
        assert_eq!(p(BubbleAnchor::TopRight), iced::Point::new(1584.0, 16.0));
        assert_eq!(p(BubbleAnchor::BottomLeft), iced::Point::new(16.0, 972.0));
        assert_eq!(
            p(BubbleAnchor::BottomCenter),
            iced::Point::new(800.0, 972.0)
        );
        assert_eq!(
            p(BubbleAnchor::BottomRight),
            iced::Point::new(1584.0, 972.0)
        );
    }

    #[test]
    fn stop_requires_friction_only_during_base_focus_not_flow() {
        use super::{
            should_require_friction_on_stop, LockLevel, TimerCommand, TimerConfig, TimerEngine,
            TimerState,
        };

        let cfg = TimerConfig {
            focus_duration_mins: 1,
            max_flow_extension_mins: 1,
            ..TimerConfig::default()
        };
        let mut timer = TimerEngine::new(cfg, LockLevel::Level2);
        assert!(!should_require_friction_on_stop(timer.state()));

        timer.handle(TimerCommand::Start {
            focus_mins: 1,
            lock_level: LockLevel::Level2,
        });
        assert!(matches!(timer.state(), TimerState::Focus { .. }));
        assert!(should_require_friction_on_stop(timer.state()));

        for _ in 0..60 {
            timer.handle(TimerCommand::Tick {
                idle_duration_ms: None,
            });
        }
        assert!(matches!(timer.state(), TimerState::AwaitingDecision { .. }));
        assert!(!should_require_friction_on_stop(timer.state()));

        timer.handle(TimerCommand::ContinueFlow);
        assert!(matches!(timer.state(), TimerState::FlowExtension { .. }));
        assert!(!should_require_friction_on_stop(timer.state()));

        for _ in 0..60 {
            timer.handle(TimerCommand::Tick {
                idle_duration_ms: None,
            });
        }
        assert!(matches!(timer.state(), TimerState::CircuitBreaker { .. }));
        assert!(!should_require_friction_on_stop(timer.state()));

        let mut flow_timer = TimerEngine::new(TimerConfig::default(), LockLevel::Level3);
        flow_timer.handle(TimerCommand::StartFlow {
            lock_level: LockLevel::Level3,
        });
        assert!(matches!(
            flow_timer.state(),
            TimerState::FlowExtension { .. }
        ));
        assert!(!should_require_friction_on_stop(flow_timer.state()));
    }
}
