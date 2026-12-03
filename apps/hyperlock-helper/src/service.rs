#![cfg(target_os = "windows")]

use std::env;
use std::ffi::c_void;
use std::fs;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_PIPE_CONNECTED, ERROR_SERVICE_DOES_NOT_EXIST,
    GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, NO_ERROR,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FlushFileBuffers, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL, OPEN_EXISTING,
    PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, WaitNamedPipeW, PIPE_READMODE_BYTE,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_sys::Win32::System::Services::{
    ChangeServiceConfigW, CloseServiceHandle, ControlService, CreateServiceW, DeleteService,
    OpenSCManagerW, OpenServiceW, QueryServiceStatus, RegisterServiceCtrlHandlerExW,
    SetServiceStatus, StartServiceCtrlDispatcherW, StartServiceW, SC_HANDLE, SC_MANAGER_ALL_ACCESS,
    SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP, SERVICE_ALL_ACCESS, SERVICE_AUTO_START,
    SERVICE_CONTROL_INTERROGATE, SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP,
    SERVICE_ERROR_NORMAL, SERVICE_RUNNING, SERVICE_START_PENDING, SERVICE_STATUS,
    SERVICE_STATUS_CURRENT_STATE, SERVICE_STATUS_HANDLE, SERVICE_STOPPED, SERVICE_STOP_PENDING,
    SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS,
};

use crate::pipe::{
    parse_pipe_request, validate_pipe_domains, PipeRequest, PipeResponse, PIPE_NAME, SERVICE_NAME,
};
use crate::{apply_to_file, default_hosts_path, flush_dns_cache, restore_file, HelperError};

const SERVICE_DISPLAY_NAME: &str = "Hyperlock Web Blocker Helper";
/// SDDL allowing System (SY), Built-in Administrators (BA) full access and Interactive Users (IU) Read/Write.
const PIPE_SDDL: &str = "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)";
const MAX_PIPE_REQUEST_BYTES: usize = 64 * 1024;

static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);
static STATUS_HANDLE: AtomicUsize = AtomicUsize::new(0);

fn to_utf16_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn installed_binary_path() -> PathBuf {
    let base = env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    base.join("Hyperlock").join("hyperlock-helper.exe")
}

pub fn run_service_dispatcher() -> Result<(), HelperError> {
    let mut name_w = to_utf16_nul(SERVICE_NAME);
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: name_w.as_mut_ptr(),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: null_mut(),
            lpServiceProc: None,
        },
    ];

    // SAFETY: `table` is NULL-terminated and lives for the duration of `StartServiceCtrlDispatcherW`.
    let ok = unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) };
    if ok == 0 {
        let err = unsafe { GetLastError() };
        return Err(HelperError::Service(format!(
            "StartServiceCtrlDispatcherW failed with Win32 error {err}"
        )));
    }
    Ok(())
}

pub fn install_and_start_service() -> Result<(), HelperError> {
    let current_exe = env::current_exe().map_err(HelperError::Io)?;
    let target_exe = installed_binary_path();
    let Some(target_dir) = target_exe.parent() else {
        return Err(HelperError::Service(
            "failed to resolve ProgramData\\Hyperlock directory".to_string(),
        ));
    };
    fs::create_dir_all(target_dir)?;

    let command_line = format!("\"{}\" --service", target_exe.to_string_lossy());
    let scm_handle = ScHandleGuard::open_scm(SC_MANAGER_ALL_ACCESS)?;

    let service_name_w = to_utf16_nul(SERVICE_NAME);
    let display_name_w = to_utf16_nul(SERVICE_DISPLAY_NAME);
    let bin_path_w = to_utf16_nul(&command_line);

    // SAFETY: `scm_handle` is a valid SCM handle and UTF-16 buffers are NUL-terminated.
    let existing =
        unsafe { OpenServiceW(scm_handle.0, service_name_w.as_ptr(), SERVICE_ALL_ACCESS) };
    if !existing.is_null() {
        let svc = ScHandleGuard(existing);
        stop_service_and_wait(svc.0)?;
        copy_executable_if_different(&current_exe, &target_exe)?;

        let changed = unsafe {
            ChangeServiceConfigW(
                svc.0,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_AUTO_START,
                SERVICE_ERROR_NORMAL,
                bin_path_w.as_ptr(),
                null(),
                null_mut(),
                null(),
                null(),
                null(),
                display_name_w.as_ptr(),
            )
        };
        if changed == 0 {
            let err = unsafe { GetLastError() };
            return Err(HelperError::Service(format!(
                "ChangeServiceConfigW failed with Win32 error {err}"
            )));
        }
        start_service_and_wait(svc.0)
    } else {
        let last_err = unsafe { GetLastError() };
        if last_err != ERROR_SERVICE_DOES_NOT_EXIST {
            return Err(HelperError::Service(format!(
                "OpenServiceW failed with Win32 error {last_err}"
            )));
        }

        copy_executable_if_different(&current_exe, &target_exe)?;

        // SAFETY: Valid SCM handle and NUL-terminated UTF-16 arguments; LocalSystem (`null`) by default.
        let created = unsafe {
            CreateServiceW(
                scm_handle.0,
                service_name_w.as_ptr(),
                display_name_w.as_ptr(),
                SERVICE_ALL_ACCESS,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_AUTO_START,
                SERVICE_ERROR_NORMAL,
                bin_path_w.as_ptr(),
                null(),
                null_mut(),
                null(),
                null(),
                null(),
            )
        };
        if created.is_null() {
            let err = unsafe { GetLastError() };
            return Err(HelperError::Service(format!(
                "CreateServiceW failed with Win32 error {err}"
            )));
        }
        let svc = ScHandleGuard(created);
        start_service_and_wait(svc.0)
    }
}

pub fn uninstall_service() -> Result<(), HelperError> {
    let hosts_path = default_hosts_path();
    let _ = restore_file(&hosts_path);
    let _ = flush_dns_cache();

    let scm_handle = ScHandleGuard::open_scm(SC_MANAGER_ALL_ACCESS)?;
    let service_name_w = to_utf16_nul(SERVICE_NAME);

    // SAFETY: Valid SCM handle and NUL-terminated service name.
    let existing =
        unsafe { OpenServiceW(scm_handle.0, service_name_w.as_ptr(), SERVICE_ALL_ACCESS) };
    if !existing.is_null() {
        let svc = ScHandleGuard(existing);
        stop_service_and_wait(svc.0)?;
        let del_ok = unsafe { DeleteService(svc.0) };
        if del_ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(HelperError::Service(format!(
                "DeleteService failed with Win32 error {err}"
            )));
        }
    } else {
        let last_err = unsafe { GetLastError() };
        if last_err != ERROR_SERVICE_DOES_NOT_EXIST {
            return Err(HelperError::Service(format!(
                "OpenServiceW failed with Win32 error {last_err}"
            )));
        }
    }

    let target_exe = installed_binary_path();
    if target_exe.exists() {
        let _ = fs::remove_file(&target_exe);
    }
    if let Some(dir) = target_exe.parent() {
        let _ = fs::remove_dir(dir);
    }
    Ok(())
}

pub fn query_service_running() -> Option<bool> {
    let scm =
        ScHandleGuard::open_scm(windows_sys::Win32::System::Services::SC_MANAGER_CONNECT).ok()?;
    let service_name_w = to_utf16_nul(SERVICE_NAME);
    let existing = unsafe {
        OpenServiceW(
            scm.0,
            service_name_w.as_ptr(),
            windows_sys::Win32::System::Services::SERVICE_QUERY_STATUS,
        )
    };
    if existing.is_null() {
        return None;
    }
    let svc = ScHandleGuard(existing);
    let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    let ok = unsafe { QueryServiceStatus(svc.0, &raw mut status) };
    if ok == 0 {
        return Some(false);
    }
    Some(status.dwCurrentState == SERVICE_RUNNING)
}

fn copy_executable_if_different(src: &Path, dst: &Path) -> Result<(), HelperError> {
    let same_path = match (fs::canonicalize(src), fs::canonicalize(dst)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if same_path {
        return Ok(());
    }
    fs::copy(src, dst)?;
    Ok(())
}

fn stop_service_and_wait(svc: SC_HANDLE) -> Result<(), HelperError> {
    let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { QueryServiceStatus(svc, &raw mut status) } == 0 {
        let err = unsafe { GetLastError() };
        return Err(HelperError::Service(format!(
            "QueryServiceStatus failed with Win32 error {err}"
        )));
    }
    if status.dwCurrentState == SERVICE_STOPPED {
        return Ok(());
    }

    let mut ctrl_status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    let _ = unsafe { ControlService(svc, SERVICE_CONTROL_STOP, &raw mut ctrl_status) };

    let deadline = Instant::now() + Duration::from_secs(6);
    while Instant::now() < deadline {
        if unsafe { QueryServiceStatus(svc, &raw mut status) } == 0 {
            break;
        }
        if status.dwCurrentState == SERVICE_STOPPED {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }

    Err(HelperError::Service(
        "timed out waiting for HyperlockHelper service to stop".to_string(),
    ))
}

fn start_service_and_wait(svc: SC_HANDLE) -> Result<(), HelperError> {
    let started = unsafe { StartServiceW(svc, 0, null()) };
    if started == 0 {
        let err = unsafe { GetLastError() };
        // ERROR_SERVICE_ALREADY_RUNNING (1056) is acceptable.
        if err != 1056 {
            return Err(HelperError::Service(format!(
                "StartServiceW failed with Win32 error {err}"
            )));
        }
    }

    let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    let deadline = Instant::now() + Duration::from_secs(6);
    while Instant::now() < deadline {
        if unsafe { QueryServiceStatus(svc, &raw mut status) } == 0 {
            break;
        }
        if status.dwCurrentState == SERVICE_RUNNING {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }

    Err(HelperError::Service(
        "timed out waiting for HyperlockHelper service to reach RUNNING state".to_string(),
    ))
}

struct ScHandleGuard(SC_HANDLE);

impl ScHandleGuard {
    fn open_scm(access: u32) -> Result<Self, HelperError> {
        let h = unsafe { OpenSCManagerW(null(), null(), access) };
        if h.is_null() {
            let err = unsafe { GetLastError() };
            return Err(HelperError::Service(format!(
                "OpenSCManagerW failed with Win32 error {err}"
            )));
        }
        Ok(Self(h))
    }
}

impl Drop for ScHandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = CloseServiceHandle(self.0);
            }
        }
    }
}

unsafe extern "system" fn service_main(_argc: u32, _argv: *mut *mut u16) {
    STOP_REQUESTED.store(false, Ordering::SeqCst);

    let service_name_w = to_utf16_nul(SERVICE_NAME);
    let handle = unsafe {
        RegisterServiceCtrlHandlerExW(service_name_w.as_ptr(), Some(service_ctrl_handler), null())
    };
    if handle.is_null() {
        return;
    }
    STATUS_HANDLE.store(handle as usize, Ordering::SeqCst);

    report_service_status(SERVICE_START_PENDING, NO_ERROR, 2000);
    report_service_status(SERVICE_RUNNING, NO_ERROR, 0);

    run_pipe_server_loop();

    // Ensure hosts file and DNS cache are always restored cleanly on stop/shutdown.
    let hosts_path = default_hosts_path();
    let _ = restore_file(&hosts_path);
    let _ = flush_dns_cache();

    report_service_status(SERVICE_STOPPED, NO_ERROR, 0);
}

unsafe extern "system" fn service_ctrl_handler(
    control: u32,
    _event_type: u32,
    _event_data: *mut c_void,
    _context: *mut c_void,
) -> u32 {
    match control {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            STOP_REQUESTED.store(true, Ordering::SeqCst);
            report_service_status(SERVICE_STOP_PENDING, NO_ERROR, 3000);
            thread::spawn(wake_pipe_server);
            NO_ERROR
        }
        SERVICE_CONTROL_INTERROGATE => NO_ERROR,
        _ => NO_ERROR,
    }
}

fn report_service_status(
    state: SERVICE_STATUS_CURRENT_STATE,
    win32_exit_code: u32,
    wait_hint: u32,
) {
    let raw = STATUS_HANDLE.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let handle = raw as SERVICE_STATUS_HANDLE;
    let controls_accepted = if state == SERVICE_RUNNING {
        SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN
    } else {
        0
    };
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: controls_accepted,
        dwWin32ExitCode: win32_exit_code,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        dwWaitHint: wait_hint,
    };
    // SAFETY: `handle` is registered for this service process and `status` is initialized.
    unsafe {
        let _ = SetServiceStatus(handle, &raw const status);
    }
}

fn wake_pipe_server() {
    let pipe_w = to_utf16_nul(PIPE_NAME);
    for _ in 0..8 {
        unsafe {
            let _ = WaitNamedPipeW(pipe_w.as_ptr(), 100);
            let h = CreateFileW(
                pipe_w.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
            );
            if h != INVALID_HANDLE_VALUE && !h.is_null() {
                let _ = CloseHandle(h);
                return;
            }
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn create_pipe_with_sddl() -> Option<HANDLE> {
    let pipe_w = to_utf16_nul(PIPE_NAME);
    let sddl_w = to_utf16_nul(PIPE_SDDL);
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();

    // SAFETY: `sddl_w` is NUL-terminated UTF-16; `sd` is freed below with `LocalFree`.
    let sd_ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl_w.as_ptr(),
            SDDL_REVISION_1,
            &raw mut sd,
            null_mut(),
        )
    };
    if sd_ok == 0 || sd.is_null() {
        return None;
    }

    let sa = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };

    // SAFETY: `pipe_w` is NUL-terminated UTF-16 and `sa` points to a valid security descriptor.
    let handle = unsafe {
        CreateNamedPipeW(
            pipe_w.as_ptr(),
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
            PIPE_UNLIMITED_INSTANCES,
            4096,
            4096,
            1500,
            &raw const sa,
        )
    };

    unsafe {
        let _ = LocalFree(sd);
    }

    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        None
    } else {
        Some(handle)
    }
}

fn run_pipe_server_loop() {
    while !STOP_REQUESTED.load(Ordering::SeqCst) {
        let Some(pipe) = create_pipe_with_sddl() else {
            thread::sleep(Duration::from_millis(200));
            continue;
        };

        let connected = unsafe {
            let ok = ConnectNamedPipe(pipe, null_mut());
            ok != 0 || GetLastError() == ERROR_PIPE_CONNECTED
        };

        if STOP_REQUESTED.load(Ordering::SeqCst) {
            unsafe {
                if connected {
                    let _ = DisconnectNamedPipe(pipe);
                }
                let _ = CloseHandle(pipe);
            }
            break;
        }

        if connected {
            handle_pipe_client(pipe);
            unsafe {
                let _ = FlushFileBuffers(pipe);
                let _ = DisconnectNamedPipe(pipe);
            }
        }

        unsafe {
            let _ = CloseHandle(pipe);
        }
    }
}

fn handle_pipe_client(pipe: HANDLE) {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];

    loop {
        let mut bytes_read: u32 = 0;
        let ok = unsafe {
            ReadFile(
                pipe,
                chunk.as_mut_ptr(),
                chunk.len() as u32,
                &raw mut bytes_read,
                null_mut(),
            )
        };
        if ok == 0 || bytes_read == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..bytes_read as usize]);
        if buf.contains(&b'\n') || buf.len() >= MAX_PIPE_REQUEST_BYTES {
            break;
        }
    }

    if buf.is_empty() {
        return;
    }

    let line = String::from_utf8_lossy(&buf);
    let response = process_pipe_line(&line);
    let out_bytes = response.to_json_line().into_bytes();
    let mut written: u32 = 0;
    unsafe {
        let _ = WriteFile(
            pipe,
            out_bytes.as_ptr(),
            out_bytes.len() as u32,
            &raw mut written,
            null_mut(),
        );
    }
}

fn process_pipe_line(line: &str) -> PipeResponse {
    let req = match parse_pipe_request(line) {
        Ok(r) => r,
        Err(err) => return PipeResponse::failure(err),
    };

    let hosts_path = default_hosts_path();
    match req {
        PipeRequest::Ping => PipeResponse::pong(env!("CARGO_PKG_VERSION")),
        PipeRequest::Apply { domains } => {
            let validated = match validate_pipe_domains(&domains) {
                Ok(v) => v,
                Err(err) => return PipeResponse::failure(err),
            };
            if validated.is_empty() {
                if let Err(err) = restore_file(&hosts_path) {
                    return PipeResponse::failure(err.to_string());
                }
                if let Err(err) = flush_dns_cache() {
                    return PipeResponse::failure(err.to_string());
                }
                return PipeResponse::success();
            }
            if let Err(err) = apply_to_file(&hosts_path, &validated) {
                return PipeResponse::failure(err.to_string());
            }
            if let Err(err) = flush_dns_cache() {
                return PipeResponse::failure(err.to_string());
            }
            PipeResponse::success()
        }
        PipeRequest::Restore => {
            if let Err(err) = restore_file(&hosts_path) {
                return PipeResponse::failure(err.to_string());
            }
            if let Err(err) = flush_dns_cache() {
                return PipeResponse::failure(err.to_string());
            }
            PipeResponse::success()
        }
    }
}
