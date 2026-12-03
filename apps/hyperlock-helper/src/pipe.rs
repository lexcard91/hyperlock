#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use serde::{Deserialize, Serialize};

pub const PIPE_NAME: &str = r"\\.\pipe\hyperlock-helper";
pub const SERVICE_NAME: &str = "HyperlockHelper";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum PipeRequest {
    Ping,
    Apply { domains: Vec<String> },
    Restore,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct PipeResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl PipeResponse {
    pub fn success() -> Self {
        Self {
            ok: true,
            version: None,
            error: None,
        }
    }

    pub fn pong(version: impl Into<String>) -> Self {
        Self {
            ok: true,
            version: Some(version.into()),
            error: None,
        }
    }

    pub fn failure(err: impl Into<String>) -> Self {
        Self {
            ok: false,
            version: None,
            error: Some(err.into()),
        }
    }

    pub fn to_json_line(&self) -> String {
        match serde_json::to_string(self) {
            Ok(mut s) => {
                s.push('\n');
                s
            }
            Err(_) => "{\"ok\":false,\"error\":\"serialization failure\"}\n".to_string(),
        }
    }
}

pub fn parse_pipe_request(line: &str) -> Result<PipeRequest, String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err("empty request".to_string());
    }
    serde_json::from_str::<PipeRequest>(trimmed).map_err(|e| format!("invalid JSON request: {e}"))
}

/// Validates a domain received over the Named Pipe before touching the OS `hosts` file.
/// Allows strictly ASCII hostname characters `[a-z0-9.-]`, max length 253, no spaces, `#`, or newlines.
pub fn validate_pipe_domain(raw: &str) -> Result<String, String> {
    if raw.is_empty() || raw.len() > 253 {
        return Err(format!("invalid domain length: '{raw}'"));
    }
    if raw
        .chars()
        .any(|c| c.is_whitespace() || c == '#' || c.is_control())
    {
        return Err(format!(
            "domain contains forbidden characters (whitespace/#/control): '{raw}'"
        ));
    }

    let lower = raw.to_ascii_lowercase();
    let cleaned = lower.trim_start_matches("www.").trim_end_matches('.');
    if cleaned.is_empty()
        || cleaned.len() > 253
        || !cleaned.contains('.')
        || cleaned.starts_with('.')
        || cleaned.ends_with('.')
        || cleaned.contains("..")
        || !cleaned
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err(format!("invalid hostname format: '{raw}'"));
    }

    for label in cleaned.split('.') {
        if label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-') {
            return Err(format!("invalid hostname label in '{raw}'"));
        }
    }

    Ok(cleaned.to_string())
}

pub fn validate_pipe_domains(domains: &[String]) -> Result<Vec<String>, String> {
    let mut validated = Vec::with_capacity(domains.len());
    for d in domains {
        validated.push(validate_pipe_domain(d)?);
    }
    Ok(validated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_pipe_domain_validation_rejects_injections() {
        assert_eq!(
            validate_pipe_domain("YouTube.com").expect("valid"),
            "youtube.com"
        );
        assert_eq!(
            validate_pipe_domain("sub.reddit.com").expect("valid subdomain"),
            "sub.reddit.com"
        );
        assert_eq!(
            validate_pipe_domain("www.x.com").expect("strip www"),
            "x.com"
        );
        assert_eq!(
            validate_pipe_domains(&["x.com".to_string(), "reddit.com".to_string()])
                .expect("validate batch"),
            vec!["x.com".to_string(), "reddit.com".to_string()]
        );

        assert!(validate_pipe_domain("").is_err());
        assert!(validate_pipe_domain("localhost").is_err());
        assert!(validate_pipe_domain("youtube.com # evil").is_err());
        assert!(validate_pipe_domain("youtube.com\n127.0.0.1 bank.com").is_err());
        assert!(validate_pipe_domain("youtube.com\r\n").is_err());
        assert!(validate_pipe_domain("evil host.com").is_err());
        assert!(validate_pipe_domain("https://youtube.com/path").is_err());
        assert!(validate_pipe_domain("-bad.com").is_err());
        assert!(validate_pipe_domain("bad-.com").is_err());
        assert!(validate_pipe_domain("bad..com").is_err());
        assert!(validate_pipe_domain(&format!("{}.com", "a".repeat(250))).is_err());
    }

    #[test]
    fn pipe_json_protocol_roundtrips() {
        assert_eq!(PIPE_NAME, r"\\.\pipe\hyperlock-helper");
        assert_eq!(SERVICE_NAME, "HyperlockHelper");

        let ping = parse_pipe_request(r#"{"cmd":"ping"}"#).expect("parse ping");
        assert_eq!(ping, PipeRequest::Ping);

        let apply = parse_pipe_request(r#"{"cmd":"apply","domains":["youtube.com","x.com"]}"#)
            .expect("parse apply");
        assert_eq!(
            apply,
            PipeRequest::Apply {
                domains: vec!["youtube.com".to_string(), "x.com".to_string()]
            }
        );

        let restore = parse_pipe_request(r#"{"cmd":"restore"}"#).expect("parse restore");
        assert_eq!(restore, PipeRequest::Restore);

        assert!(parse_pipe_request("").is_err());
        assert!(parse_pipe_request(r#"{"cmd":"unknown"}"#).is_err());

        let pong = PipeResponse::pong("0.1.1").to_json_line();
        assert!(pong.contains(r#""ok":true"#));
        assert!(pong.contains(r#""version":"0.1.1""#));

        assert_eq!(PipeResponse::success().to_json_line(), "{\"ok\":true}\n");
        let fail = PipeResponse::failure("bad domain").to_json_line();
        assert!(fail.contains(r#""ok":false"#));
        assert!(fail.contains(r#""error":"bad domain""#));
    }
}
