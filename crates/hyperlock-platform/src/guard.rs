use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};

use crate::pipe_client::effective_domains;
use crate::{invoke_helper_elevated, PlatformProvider};

pub trait HostsApplier: Send + Sync {
    fn apply(&self, domains: &[String]) -> Result<(), String>;
    fn restore(&self) -> Result<(), String>;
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
}

/// RAII guard guaranteeing that `hosts` modifications and OS Do-Not-Disturb
/// are reverted both on `Drop` and on process termination signals (`SIGINT`/`SIGTERM`).
pub struct ActiveLockGuard {
    active: AtomicBool,
    hosts_modified: AtomicBool,
    op_mutex: Mutex<()>,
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
            op_mutex: Mutex::new(()),
            platform,
            hosts_applier,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    pub fn activate(&self, blocked_domains: &[String]) -> Result<(), String> {
        let _lock = self.op_mutex.lock();
        self.active.store(true, Ordering::SeqCst);
        let dnd_res = self.platform.set_do_not_disturb(true);

        let clean_domains = effective_domains(blocked_domains);
        if !clean_domains.is_empty() {
            self.hosts_modified.store(true, Ordering::SeqCst);
            if let Err(err) = self.hosts_applier.apply(&clean_domains) {
                self.hosts_modified.store(false, Ordering::SeqCst);
                let _ = self.platform.set_do_not_disturb(false);
                self.active.store(false, Ordering::SeqCst);
                return Err(err);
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
            }
        }
        if let Err(err) = self.platform.set_do_not_disturb(false) {
            errors.push(err);
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    /// Registers a `ctrlc` handler once per process that safely deactivates the guard.
    pub fn install_ctrlc_handler(guard: &Arc<Self>) -> Result<(), String> {
        static HANDLER_REGISTERED: Once = Once::new();
        let weak = Arc::downgrade(guard);
        let mut init_result: Result<(), String> = Ok(());

        HANDLER_REGISTERED.call_once(|| {
            if let Err(err) = ctrlc::set_handler(move || {
                if let Some(active_guard) = weak.upgrade() {
                    let _ = active_guard.deactivate();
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
        let _ = self.deactivate();
    }
}

pub const HOSTS_START_MARKER: &str = "# >>> HYPERLOCK-START";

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
}
