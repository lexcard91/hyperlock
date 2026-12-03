#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use serde::{Deserialize, Serialize};

pub const PIPE_NAME: &str = r"\\.\pipe\hyperlock-helper";
pub const SERVICE_NAME: &str = "HyperlockHelper";
pub const PIPE_TIMEOUT_MS: u32 = 1500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum PipeRequest {
    Ping,
    Apply { domains: Vec<String> },
    Restore,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PipeResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub fn effective_domains(domains: &[String]) -> Vec<String> {
    domains
        .iter()
        .map(|d| d.trim().to_string())
        .filter(|d| !d.is_empty())
        .collect()
}

pub fn serialize_pipe_request(req: &PipeRequest) -> Result<String, String> {
    let mut s = serde_json::to_string(req).map_err(|e| format!("JSON serialize error: {e}"))?;
    s.push('\n');
    Ok(s)
}

pub fn parse_pipe_response(raw: &str) -> Result<PipeResponse, String> {
    let line = raw
        .lines()
        .find(|l| !l.trim().is_empty())
        .ok_or_else(|| "empty response from helper pipe".to_string())?;
    serde_json::from_str::<PipeResponse>(line.trim())
        .map_err(|e| format!("invalid JSON response from helper pipe: {e}"))
}

#[cfg(target_os = "windows")]
pub mod win_pipe {
    use std::mem::size_of;
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_SERVICE_DOES_NOT_EXIST, GENERIC_READ, GENERIC_WRITE,
        HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FlushFileBuffers, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Pipes::WaitNamedPipeW;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT,
        SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_STATUS,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, WaitForSingleObject, INFINITE,
    };
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    use super::{
        parse_pipe_response, serialize_pipe_request, PipeRequest, PipeResponse, PIPE_NAME,
        SERVICE_NAME,
    };
    use crate::ServiceStatus;

    fn to_utf16_nul(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn send_pipe_request(req: &PipeRequest, timeout_ms: u32) -> Result<PipeResponse, String> {
        let pipe_w = to_utf16_nul(PIPE_NAME);
        let payload = serialize_pipe_request(req)?;

        // SAFETY: `pipe_w` is NUL-terminated UTF-16.
        let wait_ok = unsafe { WaitNamedPipeW(pipe_w.as_ptr(), timeout_ms) };
        if wait_ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(format!("WaitNamedPipeW failed with Win32 error {err}"));
        }

        // SAFETY: Opening existing client end of `\\.\pipe\hyperlock-helper`.
        let handle: HANDLE = unsafe {
            CreateFileW(
                pipe_w.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            let err = unsafe { GetLastError() };
            return Err(format!("CreateFileW on pipe failed with Win32 error {err}"));
        }

        let res = write_and_read_pipe(handle, payload.as_bytes());
        unsafe {
            let _ = CloseHandle(handle);
        }

        let raw = res?;
        let resp = parse_pipe_response(&raw)?;
        if resp.ok {
            Ok(resp)
        } else {
            Err(resp
                .error
                .unwrap_or_else(|| "hyperlock-helper pipe returned failure".to_string()))
        }
    }

    fn write_and_read_pipe(handle: HANDLE, payload: &[u8]) -> Result<String, String> {
        let mut written: u32 = 0;
        let write_ok = unsafe {
            WriteFile(
                handle,
                payload.as_ptr(),
                payload.len() as u32,
                &raw mut written,
                null_mut(),
            )
        };
        if write_ok == 0 || written as usize != payload.len() {
            let err = unsafe { GetLastError() };
            return Err(format!("WriteFile to pipe failed with Win32 error {err}"));
        }
        unsafe {
            let _ = FlushFileBuffers(handle);
        }

        let mut response_bytes = Vec::with_capacity(512);
        let mut chunk = [0u8; 512];
        loop {
            let mut bytes_read: u32 = 0;
            let read_ok = unsafe {
                ReadFile(
                    handle,
                    chunk.as_mut_ptr(),
                    chunk.len() as u32,
                    &raw mut bytes_read,
                    null_mut(),
                )
            };
            if bytes_read > 0 {
                response_bytes.extend_from_slice(&chunk[..bytes_read as usize]);
                if response_bytes.contains(&b'\n') || response_bytes.len() >= 16 * 1024 {
                    break;
                }
            }
            if read_ok == 0 || bytes_read == 0 {
                break;
            }
        }

        Ok(String::from_utf8_lossy(&response_bytes).into_owned())
    }

    pub fn query_web_blocker_service_status() -> ServiceStatus {
        if let Ok(resp) = send_pipe_request(&PipeRequest::Ping, 350) {
            if resp.ok {
                return ServiceStatus::Active;
            }
        }

        let scm = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT) };
        if scm.is_null() {
            return ServiceStatus::NotInstalled;
        }

        let service_name_w = to_utf16_nul(SERVICE_NAME);
        let svc = unsafe { OpenServiceW(scm, service_name_w.as_ptr(), SERVICE_QUERY_STATUS) };
        if svc.is_null() {
            let err = unsafe { GetLastError() };
            unsafe {
                let _ = CloseServiceHandle(scm);
            }
            if err == ERROR_SERVICE_DOES_NOT_EXIST {
                return ServiceStatus::NotInstalled;
            }
            return ServiceStatus::NotInstalled;
        }

        let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
        let ok = unsafe { QueryServiceStatus(svc, &raw mut status) };
        unsafe {
            let _ = CloseServiceHandle(svc);
            let _ = CloseServiceHandle(scm);
        }

        if ok != 0 && status.dwCurrentState == SERVICE_RUNNING {
            ServiceStatus::Active
        } else {
            ServiceStatus::InstalledStopped
        }
    }

    pub fn locate_sibling_helper_exe() -> Result<PathBuf, String> {
        let exe = std::env::current_exe()
            .map_err(|e| format!("failed to locate current executable: {e}"))?;
        let dir = exe
            .parent()
            .ok_or_else(|| "current executable has no parent directory".to_string())?;
        let candidate = dir.join("hyperlock-helper.exe");
        if candidate.exists() {
            Ok(candidate)
        } else {
            Err(format!(
                "No se encontró hyperlock-helper.exe junto al ejecutable ({})",
                candidate.display()
            ))
        }
    }

    pub fn run_elevated_shell_execute(exe: &Path, args: &[&str]) -> Result<(), String> {
        let verb_w = to_utf16_nul("runas");
        let exe_str = exe.to_string_lossy();
        let file_w = to_utf16_nul(&exe_str);
        let joined_args = args
            .iter()
            .map(|a| quote_windows_arg(a))
            .collect::<Vec<_>>()
            .join(" ");
        let params_w = to_utf16_nul(&joined_args);

        let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS;
        sei.lpVerb = verb_w.as_ptr();
        sei.lpFile = file_w.as_ptr();
        sei.lpParameters = if args.is_empty() {
            null()
        } else {
            params_w.as_ptr()
        };
        sei.nShow = SW_HIDE;

        // SAFETY: All pointers inside `sei` outlive `ShellExecuteExW` and `WaitForSingleObject`.
        let ok = unsafe { ShellExecuteExW(&raw mut sei) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(format!(
                "UAC / ShellExecuteExW failed with Win32 error {err}"
            ));
        }

        if !sei.hProcess.is_null() {
            unsafe {
                let _ = WaitForSingleObject(sei.hProcess, INFINITE);
            }
            let mut exit_code: u32 = 1;
            let got_code = unsafe { GetExitCodeProcess(sei.hProcess, &raw mut exit_code) };
            unsafe {
                let _ = CloseHandle(sei.hProcess);
            }
            if got_code == 0 || exit_code != 0 {
                return Err(format!(
                    "elevated hyperlock-helper exited with code {exit_code}"
                ));
            }
        }
        Ok(())
    }

    fn quote_windows_arg(arg: &str) -> String {
        if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
            arg.to_string()
        } else {
            let escaped = arg.replace('"', "\\\"");
            format!("\"{escaped}\"")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipe_client_serialization_and_effective_domains_work() {
        assert!(effective_domains(&[]).is_empty());
        assert!(effective_domains(&["  ".to_string(), "".to_string()]).is_empty());
        assert_eq!(
            effective_domains(&[" youtube.com ".to_string(), "".to_string()]),
            vec!["youtube.com".to_string()]
        );

        let req_line = serialize_pipe_request(&PipeRequest::Apply {
            domains: vec!["youtube.com".to_string(), "x.com".to_string()],
        })
        .expect("serialize apply");
        assert!(req_line.ends_with('\n'));
        assert!(req_line.contains(r#""cmd":"apply""#));

        let ok_resp = parse_pipe_response("{\"ok\":true,\"version\":\"0.1.1\"}\n")
            .expect("parse pong response");
        assert!(ok_resp.ok);
        assert_eq!(ok_resp.version.as_deref(), Some("0.1.1"));

        let err_resp = parse_pipe_response("{\"ok\":false,\"error\":\"invalid domain\"}\n")
            .expect("parse err response");
        assert!(!err_resp.ok);
        assert_eq!(err_resp.error.as_deref(), Some("invalid domain"));

        assert!(parse_pipe_response("   ").is_err());
        assert!(parse_pipe_response("not json").is_err());
    }
}
