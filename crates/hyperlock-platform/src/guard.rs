use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::{SystemTime, UNIX_EPOCH};

use hyperlock_core::blocking::{
    compute_persistent_block_set, normalize_domain_target, BlockRule, EffectiveBlockSet,
};

use crate::pipe_client::effective_domains;
use crate::{invoke_helper_elevated, PlatformProvider};

pub trait HostsApplier: Send + Sync {
    fn apply(&self, domains: &[String]) -> Result<(), String>;
    fn restore(&self) -> Result<(), String>;
    fn probe_applied_domains(&self) -> Option<BTreeSet<String>> {
        None
    }
}

#[derive(Debug, Default)]
pub struct HelperHostsApplier;

impl HostsApplier for HelperHostsApplier {
    fn apply(&self, domains: &[String]) -> Result<(), String> {
        let clean = effective_domains(domains);
        if clean.is_empty() {
            return Ok(());
        }

        #[cfg(target_os = "windows")]
        {
            use crate::pipe_client::{win_pipe, PipeRequest, PIPE_TIMEOUT_MS};
            match win_pipe::send_pipe_request(
                &PipeRequest::Apply {
                    domains: clean.clone(),
                },
                PIPE_TIMEOUT_MS,
            ) {
                Ok(_) => return Ok(()),
                Err(pipe_err) => {
                    eprintln!(
                        "hyperlock: Named Pipe apply unavailable ({pipe_err}), falling back to elevated helper"
                    );
                }
            }
        }

        let joined = clean.join(",");
        invoke_helper_elevated(&["apply", "--domains", &joined])
    }

    fn restore(&self) -> Result<(), String> {
        #[cfg(target_os = "windows")]
        {
            use crate::pipe_client::{win_pipe, PipeRequest, PIPE_TIMEOUT_MS};
            match win_pipe::send_pipe_request(&PipeRequest::Restore, PIPE_TIMEOUT_MS) {
                Ok(_) => return Ok(()),
                Err(pipe_err) => {
                    eprintln!(
                        "hyperlock: Named Pipe restore unavailable ({pipe_err}), falling back to elevated helper"
                    );
                }
            }
        }

        invoke_helper_elevated(&["restore"])
    }

    fn probe_applied_domains(&self) -> Option<BTreeSet<String>> {
        read_applied_hosts_domains_in(&default_os_hosts_path())
    }
}

fn current_utc_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// RAII guard guaranteeing that `hosts` modifications and OS Do-Not-Disturb
/// are reconciled cleanly both on `Drop` and on process termination signals (`SIGINT`/`SIGTERM`).
pub struct ActiveLockGuard {
    active: AtomicBool,
    hosts_modified: AtomicBool,
    dnd_active: AtomicBool,
    op_mutex: Mutex<()>,
    last_applied_domains: Mutex<Option<BTreeSet<String>>>,
    persistent_rules: Mutex<Option<Vec<BlockRule>>>,
    platform: Arc<dyn PlatformProvider>,
    hosts_applier: Arc<dyn HostsApplier>,
}

impl ActiveLockGuard {
    pub fn new(platform: Arc<dyn PlatformProvider>) -> Self {
        Self::with_hosts_applier(platform, Arc::new(HelperHostsApplier))
    }

    pub fn with_hosts_applier(
        platform: Arc<dyn PlatformProvider>,
        hosts_applier: Arc<dyn HostsApplier>,
    ) -> Self {
        Self {
            active: AtomicBool::new(false),
            hosts_modified: AtomicBool::new(false),
            dnd_active: AtomicBool::new(false),
            op_mutex: Mutex::new(()),
            last_applied_domains: Mutex::new(None),
            persistent_rules: Mutex::new(None),
            platform,
            hosts_applier,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    pub fn set_persistent_rules(&self, rules: Vec<BlockRule>) {
        if let Ok(mut guard) = self.persistent_rules.lock() {
            *guard = Some(rules);
        }
    }

    pub fn last_applied_domains(&self) -> Option<BTreeSet<String>> {
        self.last_applied_domains
            .lock()
            .ok()
            .and_then(|g| g.clone())
    }

    fn reconcile_hosts_locked(&self, effective_set: &EffectiveBlockSet) -> Result<bool, String> {
        let mut cached = self
            .last_applied_domains
            .lock()
            .map_err(|_| "failed to lock last_applied_domains".to_string())?;

        if cached.is_none() {
            *cached = self.hosts_applier.probe_applied_domains();
        }

        if let Some(prev) = cached.as_ref() {
            if prev == &effective_set.domains {
                return Ok(false);
            }
        }

        if effective_set.domains.is_empty() {
            let needs_restore = cached.as_ref().is_some_and(|prev| !prev.is_empty());
            if needs_restore {
                self.hosts_applier.restore()?;
                *cached = Some(BTreeSet::new());
                self.hosts_modified.store(false, Ordering::SeqCst);
                return Ok(true);
            }
            *cached = Some(BTreeSet::new());
            self.hosts_modified.store(false, Ordering::SeqCst);
            return Ok(false);
        }

        let domains = effective_set.domains_vec();
        self.hosts_applier.apply(&domains)?;
        *cached = Some(effective_set.domains.clone());
        self.hosts_modified.store(true, Ordering::SeqCst);
        Ok(true)
    }

    /// Declaratively synchronizes the Hyperlock-managed `hosts` block with `effective_set`.
    /// Returns `Ok(true)` if `hosts` changed, or `Ok(false)` if it already matched.
    pub fn reconcile_hosts(&self, effective_set: &EffectiveBlockSet) -> Result<bool, String> {
        let _lock = self.op_mutex.lock();
        self.reconcile_hosts_locked(effective_set)
    }

    /// Synchronizes Do-Not-Disturb and the declarative `hosts` block atomically.
    pub fn reconcile_blocks(
        &self,
        effective_set: &EffectiveBlockSet,
        dnd_enabled: bool,
    ) -> Result<bool, String> {
        let _lock = self.op_mutex.lock();
        self.active.store(dnd_enabled, Ordering::SeqCst);

        let mut dnd_err: Option<String> = None;
        let prev_dnd = self.dnd_active.swap(dnd_enabled, Ordering::SeqCst);
        if prev_dnd != dnd_enabled {
            if let Err(err) = self.platform.set_do_not_disturb(dnd_enabled) {
                if dnd_enabled {
                    self.dnd_active.store(false, Ordering::SeqCst);
                }
                dnd_err = Some(err);
            }
        }

        let hosts_changed = self.reconcile_hosts_locked(effective_set)?;
        if let Some(err) = dnd_err {
            return Err(err);
        }
        Ok(hosts_changed)
    }

    /// Reconciles `hosts` on application exit against `compute_persistent_block_set` so
    /// `Always`, active `Detox`, and `Quota` rules survive shutdown while `DuringFocus` and DND clear.
    pub fn shutdown_persistent_blocks(&self, now_utc: i64) -> Result<bool, String> {
        let persistent_rules = self
            .persistent_rules
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        match persistent_rules {
            Some(rules) => {
                let persistent_set = compute_persistent_block_set(&rules, now_utc);
                self.reconcile_blocks(&persistent_set, false)
            }
            None => self.deactivate().map(|_| false),
        }
    }

    pub fn activate(&self, blocked_domains: &[String]) -> Result<(), String> {
        let _lock = self.op_mutex.lock();
        self.active.store(true, Ordering::SeqCst);
        self.dnd_active.store(true, Ordering::SeqCst);
        let dnd_res = self.platform.set_do_not_disturb(true);

        let clean_domains = effective_domains(blocked_domains);
        if !clean_domains.is_empty() {
            self.hosts_modified.store(true, Ordering::SeqCst);
            if let Err(err) = self.hosts_applier.apply(&clean_domains) {
                self.hosts_modified.store(false, Ordering::SeqCst);
                self.dnd_active.store(false, Ordering::SeqCst);
                let _ = self.platform.set_do_not_disturb(false);
                self.active.store(false, Ordering::SeqCst);
                return Err(err);
            }
            if let Ok(mut cached) = self.last_applied_domains.lock() {
                let set: BTreeSet<String> = clean_domains
                    .iter()
                    .filter_map(|d| normalize_domain_target(d))
                    .collect();
                *cached = Some(set);
            }
        }

        if let Err(err) = dnd_res {
            // Keep guard marked active so deactivate/Drop still restores any partial state cleanly.
            return Err(err);
        }
        Ok(())
    }

    pub fn deactivate(&self) -> Result<(), String> {
        let _lock = self.op_mutex.lock();
        if !self.active.swap(false, Ordering::SeqCst) {
            return Ok(());
        }

        let mut errors = Vec::new();
        if self.hosts_modified.swap(false, Ordering::SeqCst) {
            if let Err(err) = self.hosts_applier.restore() {
                errors.push(err);
            } else if let Ok(mut cached) = self.last_applied_domains.lock() {
                *cached = Some(BTreeSet::new());
            }
        }
        self.dnd_active.store(false, Ordering::SeqCst);
        if let Err(err) = self.platform.set_do_not_disturb(false) {
            errors.push(err);
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    /// Registers a `ctrlc` handler once per process that safely shuts down or preserves persistent rules.
    pub fn install_ctrlc_handler(guard: &Arc<Self>) -> Result<(), String> {
        static HANDLER_REGISTERED: Once = Once::new();
        let weak = Arc::downgrade(guard);
        let mut init_result: Result<(), String> = Ok(());

        HANDLER_REGISTERED.call_once(|| {
            if let Err(err) = ctrlc::set_handler(move || {
                if let Some(active_guard) = weak.upgrade() {
                    let _ = active_guard.shutdown_persistent_blocks(current_utc_secs());
                }
                std::process::exit(0);
            }) {
                init_result = Err(format!("failed to register ctrlc handler: {err}"));
            }
        });

        init_result
    }
}

impl Drop for ActiveLockGuard {
    fn drop(&mut self) {
        let _ = self.shutdown_persistent_blocks(current_utc_secs());
    }
}

pub const HOSTS_START_MARKER: &str = "# >>> HYPERLOCK-START";
pub const HOSTS_END_MARKER: &str = "# <<< HYPERLOCK-END";

pub fn default_os_hosts_path() -> std::path::PathBuf {
    #[cfg(target_os = "windows")]
    {
        let system_root = std::env::var_os("SystemRoot")
            .unwrap_or_else(|| std::ffi::OsString::from(r"C:\Windows"));
        std::path::PathBuf::from(system_root)
            .join("System32")
            .join("drivers")
            .join("etc")
            .join("hosts")
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::path::PathBuf::from("/etc/hosts")
    }
}

pub fn read_applied_hosts_domains_in(path: &std::path::Path) -> Option<BTreeSet<String>> {
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Some(BTreeSet::new()),
        Err(_) => return None,
    };

    let mut domains = BTreeSet::new();
    let mut inside = false;
    let mut found_start = false;
    let mut found_end = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == HOSTS_START_MARKER {
            inside = true;
            found_start = true;
            continue;
        }
        if trimmed == HOSTS_END_MARKER && inside {
            inside = false;
            found_end = true;
            continue;
        }
        if inside {
            let mut parts = trimmed.split_whitespace();
            let _ip = parts.next();
            if let Some(host) = parts.next() {
                if let Some(norm) = normalize_domain_target(host) {
                    domains.insert(norm);
                }
            }
        }
    }

    if !found_start {
        Some(BTreeSet::new())
    } else if found_end {
        Some(domains)
    } else {
        None
    }
}

pub fn has_orphaned_hosts_block_in(path: &std::path::Path) -> bool {
    std::fs::read_to_string(path)
        .map(|content| {
            content
                .lines()
                .any(|line| line.trim() == HOSTS_START_MARKER)
        })
        .unwrap_or(false)
}

pub fn has_orphaned_hosts_block() -> bool {
    has_orphaned_hosts_block_in(&default_os_hosts_path())
}

/// Checks if an abrupt termination left a `# >>> HYPERLOCK-START` block in the OS `hosts` file
/// and restores it only when needed (zero work and zero prompts on normal startups).
pub fn recover_orphaned_hosts_if_present() -> Result<bool, String> {
    if !has_orphaned_hosts_block() {
        return Ok(false);
    }
    HelperHostsApplier.restore()?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ActiveWindowInfo;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MockPlatform {
        dnd_calls: Mutex<Vec<bool>>,
    }

    impl PlatformProvider for MockPlatform {
        fn get_active_window(&self) -> Option<ActiveWindowInfo> {
            None
        }

        fn idle_duration_ms(&self) -> Option<u64> {
            None
        }

        fn list_open_windows(&self) -> Vec<crate::OpenAppInfo> {
            Vec::new()
        }

        fn minimize_active_window(&self) -> Result<(), String> {
            Ok(())
        }

        fn set_do_not_disturb(&self, enabled: bool) -> Result<(), String> {
            if let Ok(mut calls) = self.dnd_calls.lock() {
                calls.push(enabled);
            }
            Ok(())
        }

        fn play_completion_chime(&self, _kind: crate::ChimeKind) -> Result<(), String> {
            Ok(())
        }

        fn send_completion_notification(&self, _title: &str, _body: &str) -> Result<(), String> {
            Ok(())
        }

        fn configure_resident_app(&self) -> Result<(), String> {
            Ok(())
        }

        fn apply_skip_taskbar(
            &self,
            _window: &dyn raw_window_handle::HasWindowHandle,
        ) -> Result<(), String> {
            Ok(())
        }

        fn apply_rounded_corners(
            &self,
            _window: &dyn raw_window_handle::HasWindowHandle,
        ) -> Result<(), String> {
            Ok(())
        }

        fn primary_work_area(&self) -> Option<crate::WorkArea> {
            None
        }

        fn system_accent_color(&self) -> Option<(u8, u8, u8)> {
            Some((0, 120, 212))
        }
    }

    #[derive(Default)]
    struct MockHostsApplier {
        applied: Mutex<Vec<Vec<String>>>,
        restored_count: Mutex<u32>,
    }

    impl HostsApplier for MockHostsApplier {
        fn apply(&self, domains: &[String]) -> Result<(), String> {
            if let Ok(mut list) = self.applied.lock() {
                list.push(domains.to_vec());
            }
            Ok(())
        }

        fn restore(&self) -> Result<(), String> {
            if let Ok(mut count) = self.restored_count.lock() {
                *count += 1;
            }
            Ok(())
        }
    }

    #[test]
    fn drop_automatically_restores_hosts_and_dnd_once() {
        let platform = Arc::new(MockPlatform::default());
        let applier = Arc::new(MockHostsApplier::default());

        {
            let guard = ActiveLockGuard::with_hosts_applier(platform.clone(), applier.clone());
            guard
                .activate(&["youtube.com".to_string(), "x.com".to_string()])
                .expect("activate guard");
            assert!(guard.is_active());
        } // Drop runs here

        let dnd = platform.dnd_calls.lock().expect("lock dnd");
        assert_eq!(*dnd, vec![true, false]);

        let applied = applier.applied.lock().expect("lock applied");
        assert_eq!(applied.len(), 1);

        let restored = *applier.restored_count.lock().expect("lock restored");
        assert_eq!(restored, 1);
    }

    #[test]
    fn explicit_deactivate_then_drop_is_idempotent() {
        let platform = Arc::new(MockPlatform::default());
        let applier = Arc::new(MockHostsApplier::default());

        {
            let guard = ActiveLockGuard::with_hosts_applier(platform.clone(), applier.clone());
            guard
                .activate(&["reddit.com".to_string()])
                .expect("activate");
            guard.deactivate().expect("first deactivate");
            guard.deactivate().expect("second deactivate is no-op");
        }

        let dnd = platform.dnd_calls.lock().expect("lock dnd");
        assert_eq!(*dnd, vec![true, false]);
        assert_eq!(*applier.restored_count.lock().expect("lock restored"), 1);
    }

    #[derive(Default)]
    struct FailingEnableDndPlatform {
        calls: Mutex<Vec<bool>>,
    }

    impl PlatformProvider for FailingEnableDndPlatform {
        fn get_active_window(&self) -> Option<ActiveWindowInfo> {
            None
        }
        fn idle_duration_ms(&self) -> Option<u64> {
            None
        }
        fn list_open_windows(&self) -> Vec<crate::OpenAppInfo> {
            Vec::new()
        }
        fn minimize_active_window(&self) -> Result<(), String> {
            Ok(())
        }
        fn set_do_not_disturb(&self, enabled: bool) -> Result<(), String> {
            if let Ok(mut calls) = self.calls.lock() {
                calls.push(enabled);
            }
            if enabled {
                Err("simulated Core Audio failure".to_string())
            } else {
                Ok(())
            }
        }
        fn play_completion_chime(&self, _kind: crate::ChimeKind) -> Result<(), String> {
            Ok(())
        }
        fn send_completion_notification(&self, _title: &str, _body: &str) -> Result<(), String> {
            Ok(())
        }
        fn configure_resident_app(&self) -> Result<(), String> {
            Ok(())
        }
        fn apply_skip_taskbar(
            &self,
            _window: &dyn raw_window_handle::HasWindowHandle,
        ) -> Result<(), String> {
            Ok(())
        }
        fn apply_rounded_corners(
            &self,
            _window: &dyn raw_window_handle::HasWindowHandle,
        ) -> Result<(), String> {
            Ok(())
        }
        fn primary_work_area(&self) -> Option<crate::WorkArea> {
            None
        }
        fn system_accent_color(&self) -> Option<(u8, u8, u8)> {
            None
        }
    }

    #[test]
    fn partial_dnd_failure_on_activate_still_restores_on_deactivate() {
        let platform = Arc::new(FailingEnableDndPlatform::default());
        let applier = Arc::new(MockHostsApplier::default());

        {
            let guard = ActiveLockGuard::with_hosts_applier(platform.clone(), applier.clone());
            let err = guard
                .activate(&["x.com".to_string()])
                .expect_err("returns DND diagnostic");
            assert!(err.contains("simulated"));
            assert!(guard.is_active());
        } // Drop deactivates

        let calls = platform.calls.lock().expect("lock calls");
        assert_eq!(*calls, vec![true, false]);
        assert_eq!(*applier.restored_count.lock().expect("lock restored"), 1);
    }

    #[test]
    fn empty_domains_skip_hosts_apply_and_restore() {
        let platform = Arc::new(MockPlatform::default());
        let applier = Arc::new(MockHostsApplier::default());

        {
            let guard = ActiveLockGuard::with_hosts_applier(platform.clone(), applier.clone());
            guard
                .activate(&["".to_string(), "   ".to_string()])
                .expect("activate with no web domains");
            guard.deactivate().expect("deactivate with no web domains");
        }

        assert!(applier.applied.lock().expect("lock applied").is_empty());
        assert_eq!(*applier.restored_count.lock().expect("lock restored"), 0);
        let dnd = platform.dnd_calls.lock().expect("lock dnd");
        assert_eq!(*dnd, vec![true, false]);
    }

    #[test]
    fn orphaned_hosts_block_detector_identifies_stale_marker_safely() {
        let dir =
            std::env::temp_dir().join(format!("hyperlock_orphan_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let hosts_path = dir.join("hosts");

        assert!(!has_orphaned_hosts_block_in(&hosts_path));

        std::fs::write(&hosts_path, "127.0.0.1 localhost\n# user comment\n")
            .expect("write clean hosts");
        assert!(!has_orphaned_hosts_block_in(&hosts_path));

        std::fs::write(
            &hosts_path,
            "127.0.0.1 localhost\n# >>> HYPERLOCK-START\n0.0.0.0 youtube.com\n# <<< HYPERLOCK-END\n",
        )
        .expect("write dirty hosts");
        assert!(has_orphaned_hosts_block_in(&hosts_path));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn concurrent_activate_deactivate_stress_maintains_consistency() {
        let platform = Arc::new(MockPlatform::default());
        let applier = Arc::new(MockHostsApplier::default());
        let guard = Arc::new(ActiveLockGuard::with_hosts_applier(
            platform.clone(),
            applier.clone(),
        ));

        let mut handles = Vec::new();
        for _ in 0..8 {
            let g = Arc::clone(&guard);
            handles.push(std::thread::spawn(move || {
                for _ in 0..25 {
                    g.activate(&["youtube.com".to_string()]).expect("activate");
                    g.deactivate().expect("deactivate");
                }
            }));
        }
        for handle in handles {
            handle.join().expect("thread join");
        }

        let _ = guard.deactivate();
        assert!(!guard.is_active());
        assert!(!guard.hosts_modified.load(Ordering::SeqCst));
    }

    struct ProbingMockHostsApplier {
        applied: Mutex<Vec<Vec<String>>>,
        restored_count: Mutex<u32>,
        initial_domains: Mutex<Option<BTreeSet<String>>>,
    }

    impl ProbingMockHostsApplier {
        fn with_initial(domains: Option<BTreeSet<String>>) -> Self {
            Self {
                applied: Mutex::new(Vec::new()),
                restored_count: Mutex::new(0),
                initial_domains: Mutex::new(domains),
            }
        }
    }

    impl HostsApplier for ProbingMockHostsApplier {
        fn apply(&self, domains: &[String]) -> Result<(), String> {
            if let Ok(mut list) = self.applied.lock() {
                list.push(domains.to_vec());
            }
            Ok(())
        }

        fn restore(&self) -> Result<(), String> {
            if let Ok(mut count) = self.restored_count.lock() {
                *count += 1;
            }
            Ok(())
        }

        fn probe_applied_domains(&self) -> Option<BTreeSet<String>> {
            self.initial_domains.lock().ok().and_then(|g| g.clone())
        }
    }

    #[test]
    fn reconcile_hosts_is_idempotent_and_skips_unchanged_domain_sets() {
        let platform = Arc::new(MockPlatform::default());
        let applier = Arc::new(MockHostsApplier::default());
        let guard = ActiveLockGuard::with_hosts_applier(platform, applier.clone());

        let empty = EffectiveBlockSet::default();
        assert!(!guard.reconcile_hosts(&empty).expect("empty no-op"));
        assert!(applier.applied.lock().expect("applied").is_empty());
        assert_eq!(*applier.restored_count.lock().expect("restored"), 0);

        let mut set1 = EffectiveBlockSet::default();
        set1.domains.insert("youtube.com".to_string());
        set1.domains.insert("x.com".to_string());
        assert!(guard.reconcile_hosts(&set1).expect("first apply"));
        assert!(!guard
            .reconcile_hosts(&set1)
            .expect("second identical reconcile is cached no-op"));
        assert_eq!(applier.applied.lock().expect("applied").len(), 1);

        let mut set2 = EffectiveBlockSet::default();
        set2.domains.insert("x.com".to_string());
        assert!(guard
            .reconcile_hosts(&set2)
            .expect("shrunk set applies updated domains without calling restore"));
        assert_eq!(applier.applied.lock().expect("applied").len(), 2);
        assert_eq!(*applier.restored_count.lock().expect("restored"), 0);

        assert!(guard
            .reconcile_hosts(&empty)
            .expect("empty set restores once"));
        assert!(!guard
            .reconcile_hosts(&empty)
            .expect("repeated empty set skips restore"));
        assert_eq!(*applier.restored_count.lock().expect("restored"), 1);
    }

    #[test]
    fn reconcile_hosts_uses_startup_probe_and_drop_preserves_persistent_rules() {
        use hyperlock_core::blocking::{BlockRule, RuleMode};
        use hyperlock_core::LockLevel;

        let dir = std::env::temp_dir().join(format!("hyperlock_probe_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let hosts_path = dir.join("hosts");
        std::fs::write(
            &hosts_path,
            "127.0.0.1 localhost\n# >>> HYPERLOCK-START\n0.0.0.0 youtube.com\n0.0.0.0 www.youtube.com\n# <<< HYPERLOCK-END\n",
        )
        .expect("write hosts");
        let probed = read_applied_hosts_domains_in(&hosts_path).expect("probe");
        assert_eq!(probed, BTreeSet::from(["youtube.com".to_string()]));
        let _ = std::fs::remove_dir_all(&dir);

        // If hosts already has {"youtube.com"} matching an Always rule, reconcile_blocks skips write!
        let platform = Arc::new(MockPlatform::default());
        let applier = Arc::new(ProbingMockHostsApplier::with_initial(Some(probed)));

        let always_rule = BlockRule {
            id: "always".to_string(),
            name: "Always".to_string(),
            enabled: true,
            mode: RuleMode::Always,
            lock_level: LockLevel::Level3,
            domains: vec!["youtube.com".to_string()],
            apps: vec![],
            preset_ids: Vec::new(),
            excluded_domains: Vec::new(),
            excluded_apps: Vec::new(),
            pending_unlock: None,
        };
        let focus_rule = BlockRule {
            id: "default-focus".to_string(),
            name: "Focus".to_string(),
            enabled: true,
            mode: RuleMode::DuringFocus {
                include_breaks: false,
            },
            lock_level: LockLevel::Level1,
            domains: vec!["reddit.com".to_string()],
            apps: vec![],
            preset_ids: Vec::new(),
            excluded_domains: Vec::new(),
            excluded_apps: Vec::new(),
            pending_unlock: None,
        };

        {
            let guard = ActiveLockGuard::with_hosts_applier(platform.clone(), applier.clone());
            guard.set_persistent_rules(vec![always_rule, focus_rule]);

            let idle_set = EffectiveBlockSet {
                domains: BTreeSet::from(["youtube.com".to_string()]),
                apps: BTreeSet::new(),
            };
            assert!(!guard
                .reconcile_blocks(&idle_set, false)
                .expect("idle startup matches existing hosts block"));
            assert!(applier.applied.lock().expect("applied").is_empty());

            // Focus starts -> adds reddit.com and turns DND on
            let focus_set = EffectiveBlockSet {
                domains: BTreeSet::from(["reddit.com".to_string(), "youtube.com".to_string()]),
                apps: BTreeSet::new(),
            };
            assert!(guard
                .reconcile_blocks(&focus_set, true)
                .expect("focus apply"));
        } // Drop triggers shutdown_persistent_blocks -> drops reddit.com & DND, keeps youtube.com!

        let applied = applier.applied.lock().expect("applied");
        assert_eq!(
            *applied,
            vec![
                vec!["reddit.com".to_string(), "youtube.com".to_string()],
                vec!["youtube.com".to_string()],
            ]
        );
        assert_eq!(*applier.restored_count.lock().expect("restored"), 0);
        let dnd = platform.dnd_calls.lock().expect("dnd");
        assert_eq!(*dnd, vec![true, false]);
    }

    struct TempFileHostsApplier {
        path: std::path::PathBuf,
        apply_writes: Mutex<usize>,
        restore_writes: Mutex<usize>,
    }

    impl TempFileHostsApplier {
        fn new(path: std::path::PathBuf) -> Self {
            Self {
                path,
                apply_writes: Mutex::new(0),
                restore_writes: Mutex::new(0),
            }
        }

        fn assemble_hosts_content(existing: &str, domains: &[String]) -> String {
            let line_ending = if existing.contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            let base = Self::strip_hyperlock_block(existing, line_ending);

            let mut expanded = BTreeSet::new();
            for raw in domains {
                if let Some(root) = normalize_domain_target(raw) {
                    expanded.insert(format!("www.{root}"));
                    expanded.insert(root);
                }
            }

            if expanded.is_empty() {
                return base;
            }

            let block_capacity: usize = HOSTS_START_MARKER.len()
                + HOSTS_END_MARKER.len()
                + line_ending.len() * 3
                + expanded
                    .iter()
                    .map(|h| 8 + h.len() + line_ending.len())
                    .sum::<usize>();
            let mut out = String::with_capacity(base.len() + block_capacity);
            out.push_str(&base);
            if !out.is_empty() && !out.ends_with('\n') {
                out.push_str(line_ending);
            }
            out.push_str(HOSTS_START_MARKER);
            out.push_str(line_ending);
            for host in expanded {
                out.push_str("0.0.0.0 ");
                out.push_str(&host);
                out.push_str(line_ending);
            }
            out.push_str(HOSTS_END_MARKER);
            out.push_str(line_ending);
            out
        }

        fn strip_hyperlock_block(existing: &str, line_ending: &str) -> String {
            let had_trailing = existing.ends_with('\n');
            let mut kept = Vec::new();
            let mut inside = false;
            for line in existing.lines() {
                let trimmed = line.trim();
                if !inside {
                    if trimmed == HOSTS_START_MARKER {
                        inside = true;
                    } else {
                        kept.push(line);
                    }
                } else if trimmed == HOSTS_END_MARKER {
                    inside = false;
                }
            }
            let mut out = kept.join(line_ending);
            if had_trailing && !out.is_empty() {
                out.push_str(line_ending);
            }
            out
        }

        fn atomic_write(&self, content: &str) -> Result<(), String> {
            let tmp = self.path.with_extension("tmp");
            std::fs::write(&tmp, content.as_bytes()).map_err(|e| format!("{e}"))?;
            std::fs::rename(&tmp, &self.path).map_err(|e| format!("{e}"))
        }
    }

    impl HostsApplier for TempFileHostsApplier {
        fn apply(&self, domains: &[String]) -> Result<(), String> {
            let existing = std::fs::read_to_string(&self.path).unwrap_or_default();
            let rendered = Self::assemble_hosts_content(&existing, domains);
            self.atomic_write(&rendered)?;
            *self.apply_writes.lock().expect("apply writes") += 1;
            Ok(())
        }

        fn restore(&self) -> Result<(), String> {
            let existing = std::fs::read_to_string(&self.path).unwrap_or_default();
            let line_ending = if existing.contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            let cleaned = Self::strip_hyperlock_block(&existing, line_ending);
            self.atomic_write(&cleaned)?;
            *self.restore_writes.lock().expect("restore writes") += 1;
            Ok(())
        }

        fn probe_applied_domains(&self) -> Option<BTreeSet<String>> {
            read_applied_hosts_domains_in(&self.path)
        }
    }

    #[test]
    fn reconcile_hosts_1000_domains_single_atomic_write_no_duplicates_and_clean_restore() {
        let dir = std::env::temp_dir().join(format!(
            "hyperlock_1000_domains_test_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let hosts_path = dir.join("hosts");
        let original = "127.0.0.1 localhost\n::1 localhost\n";
        std::fs::write(&hosts_path, original).expect("seed hosts");

        let platform = Arc::new(MockPlatform::default());
        let applier = Arc::new(TempFileHostsApplier::new(hosts_path.clone()));
        let guard = ActiveLockGuard::with_hosts_applier(platform, applier.clone());

        let mut large_set = EffectiveBlockSet::default();
        for i in 0..1_000 {
            large_set.domains.insert(format!("site-{i:04}.example"));
        }

        assert!(guard.reconcile_hosts(&large_set).expect("apply 1000"));
        assert_eq!(*applier.apply_writes.lock().expect("writes"), 1);

        let written = std::fs::read_to_string(&hosts_path).expect("read written hosts");
        let mut inside = false;
        let mut host_lines = std::collections::HashSet::new();
        let mut line_count = 0usize;
        for line in written.lines() {
            if line == HOSTS_START_MARKER {
                inside = true;
                continue;
            }
            if line == HOSTS_END_MARKER {
                inside = false;
                continue;
            }
            if inside {
                line_count += 1;
                assert!(line.starts_with("0.0.0.0 "));
                assert!(
                    host_lines.insert(line.to_string()),
                    "duplicate line: {line}"
                );
            }
        }
        // 1,000 root domains + 1,000 www. aliases = 2,000 unique lines.
        assert_eq!(line_count, 2_000);
        assert_eq!(host_lines.len(), 2_000);
        assert!(written.starts_with(original));
        assert_eq!(
            read_applied_hosts_domains_in(&hosts_path).expect("probe"),
            large_set.domains
        );

        // Restoring returns original hosts verbatim in a single write.
        assert!(guard
            .reconcile_hosts(&EffectiveBlockSet::default())
            .expect("restore"));
        assert_eq!(*applier.restore_writes.lock().expect("restores"), 1);
        let restored = std::fs::read_to_string(&hosts_path).expect("read restored");
        assert_eq!(restored, original);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
