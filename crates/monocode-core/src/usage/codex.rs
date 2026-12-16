//! Fast direct HTTP subscription usage for Codex, matching AgentWidget:
//! reads Codex's local OAuth access token (read-only, never writes or rotates)
//! and queries `chatgpt.com/backend-api/wham/usage`, falling back to the
//! `codex app-server` RPC only when no local OAuth access token is available.
use super::{
    http_agent, now_ms, number, parse_codex, parse_reset_credits, retry_after_secs, timestamp,
    FetchError, Snapshot, Window, EXPIRED_TOKEN_BACKOFF_SECS, RATE_LIMIT_BACKOFF_SECS,
};
use crate::{catalog, provider::Kind};
use serde_json::Value;
use std::{io::Read, time::Duration};
#[cfg(target_os = "macos")]
use std::{
    sync::{Mutex, OnceLock},
    time::Instant,
};

const MAX_BYTES: u64 = 1024 * 1024;
const WHAM_USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
#[cfg(target_os = "macos")]
const KEYCHAIN_CACHE_TTL: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq)]
struct CodexAuth {
    access_token: String,
    account_id: Option<String>,
    has_refresh_token: bool,
    from_keychain: bool,
}

#[cfg(target_os = "macos")]
struct CachedKeychain {
    auth: Option<CodexAuth>,
    loaded_at: Instant,
}

#[cfg(target_os = "macos")]
fn keychain_cache() -> &'static Mutex<Option<CachedKeychain>> {
    static CACHE: OnceLock<Mutex<Option<CachedKeychain>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

#[cfg(target_os = "macos")]
fn invalidate_keychain_cache() {
    if let Ok(mut guard) = keychain_cache().lock() {
        *guard = None;
    }
}

pub(super) fn fetch_for(profile: &crate::accounts::Profile) -> Result<Snapshot, FetchError> {
    if let Some(auth) = load_auth(profile, false) {
        return fetch_reloading(auth, WHAM_USAGE_URL, || {
            #[cfg(target_os = "macos")]
            invalidate_keychain_cache();
            load_auth(profile, true)
        });
    }
    fetch_via_rpc(profile)
}

/// A 401 may only mean the token read a moment ago was just rotated by the
/// CLI: re-read `auth.json` (or the Keychain) once and retry with a changed
/// token before reporting it.
fn fetch_reloading(
    auth: CodexAuth,
    url: &str,
    reload: impl FnOnce() -> Option<CodexAuth>,
) -> Result<Snapshot, FetchError> {
    match fetch_wham(&auth, url) {
        Ok(snapshot) => Ok(snapshot),
        Err(WhamError::Unauthorized) => {
            if let Some(fresh) = reload().filter(|fresh| fresh.access_token != auth.access_token) {
                return match fetch_wham(&fresh, url) {
                    Ok(snapshot) => Ok(snapshot),
                    Err(WhamError::Unauthorized) => Err(unauthorized_error(&fresh)),
                    Err(WhamError::Fetch(error)) => Err(error),
                };
            }
            Err(unauthorized_error(&auth))
        }
        Err(WhamError::Fetch(error)) => Err(error),
    }
}

fn unauthorized_error(auth: &CodexAuth) -> FetchError {
    if auth.has_refresh_token {
        FetchError::failed("Codex usage updates after your next Codex message.")
            .with_backoff(EXPIRED_TOKEN_BACKOFF_SECS)
            .after_turn()
    } else {
        FetchError::unavailable("Sign in with codex login, then refresh usage.")
            .with_backoff(RATE_LIMIT_BACKOFF_SECS)
    }
}

enum WhamError {
    Unauthorized,
    Fetch(FetchError),
}

fn fetch_wham(auth: &CodexAuth, url: &str) -> Result<Snapshot, WhamError> {
    let mut request = http_agent(url)
        .get(url)
        .set("Authorization", &format!("Bearer {}", auth.access_token))
        .set("User-Agent", "codex-cli")
        .set("Accept", "application/json");
    if let Some(account_id) = &auth.account_id {
        request = request.set("ChatGPT-Account-Id", account_id);
    }
    let response = request.call().map_err(|error| match error {
        ureq::Error::Status(401, _) => WhamError::Unauthorized,
        ureq::Error::Status(403, _) => WhamError::Fetch(FetchError::unavailable(
            "No Codex subscription usage available for this account.",
        )),
        ureq::Error::Status(429, response) => WhamError::Fetch(
            FetchError::failed("Codex usage request failed (429).")
                .with_backoff(retry_after_secs(&response)),
        ),
        ureq::Error::Status(status, _) => WhamError::Fetch(FetchError::failed(format!(
            "Codex usage request failed ({status})."
        ))),
        _ => WhamError::Fetch(FetchError::failed(
            "Could not reach Codex usage. Try refreshing again.",
        )),
    })?;
    if response.status() != 200 {
        return Err(WhamError::Fetch(FetchError::failed(format!(
            "Codex usage request failed ({}).",
            response.status()
        ))));
    }
    let mut body = String::new();
    response
        .into_reader()
        .take(MAX_BYTES + 1)
        .read_to_string(&mut body)
        .map_err(|_| {
            WhamError::Fetch(FetchError::failed("Could not read Codex usage response."))
        })?;
    if body.len() as u64 > MAX_BYTES {
        return Err(WhamError::Fetch(FetchError::failed(
            "Codex usage response was too large.",
        )));
    }
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| WhamError::Fetch(FetchError::failed("Codex usage response was not JSON.")))?;
    let snapshot = parse_wham(&value, now_ms());
    if snapshot.windows.is_empty() && snapshot.reset_credits.is_none() {
        return Err(WhamError::Fetch(FetchError::unavailable(
            "No Codex subscription usage available for this account.",
        )));
    }
    Ok(snapshot)
}

fn fetch_via_rpc(profile: &crate::accounts::Profile) -> Result<Snapshot, FetchError> {
    let value = catalog::codex_request(profile, "account/rateLimits/read", serde_json::json!({}))
        .map_err(|message| {
        let lower = message.to_lowercase();
        if [
            "not installed",
            "not signed in",
            "not authenticated",
            "authentication required",
        ]
        .iter()
        .any(|s| lower.contains(s))
        {
            FetchError::unavailable("Sign in with codex login, then refresh usage.")
        } else {
            FetchError::failed(message)
        }
    })?;
    let snapshot = parse_codex(&value);
    if snapshot.windows.is_empty() && snapshot.reset_credits.is_none() {
        return Err(FetchError::unavailable(
            "No Codex subscription usage available for this account.",
        ));
    }
    Ok(snapshot)
}

fn load_auth(profile: &crate::accounts::Profile, bypass_cache: bool) -> Option<CodexAuth> {
    let home = profile.home(Kind::Codex).ok()?;
    let auth_path = home.join("auth.json");
    if let Ok(file) = std::fs::File::open(&auth_path) {
        let mut raw = String::new();
        if file.take(MAX_BYTES + 1).read_to_string(&mut raw).is_ok()
            && (raw.len() as u64) <= MAX_BYTES
        {
            if let Some(auth) = parse_auth_blob(&raw, false) {
                return Some(auth);
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if profile.id == crate::accounts::DEFAULT {
            return read_keychain_cached(bypass_cache);
        }
    }
    let _ = bypass_cache;
    None
}

fn valid_header(value: &str) -> bool {
    !value.trim().is_empty() && value.bytes().all(|c| (0x21..=0x7e).contains(&c))
}

fn parse_auth_blob(raw: &str, from_keychain: bool) -> Option<CodexAuth> {
    let value: Value = serde_json::from_str(raw.trim()).ok()?;
    let tokens = value.get("tokens")?.as_object()?;
    let access_token = tokens
        .get("access_token")
        .or_else(|| tokens.get("accessToken"))
        .and_then(Value::as_str)
        .filter(|s| valid_header(s))?
        .to_owned();
    let account_id = tokens
        .get("account_id")
        .or_else(|| tokens.get("accountId"))
        .and_then(Value::as_str)
        .filter(|s| valid_header(s))
        .map(str::to_owned);
    let has_refresh_token = tokens
        .get("refresh_token")
        .or_else(|| tokens.get("refreshToken"))
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty());
    Some(CodexAuth {
        access_token,
        account_id,
        has_refresh_token,
        from_keychain,
    })
}

#[cfg(target_os = "macos")]
fn read_keychain_cached(bypass_cache: bool) -> Option<CodexAuth> {
    if !bypass_cache {
        if let Ok(guard) = keychain_cache().lock() {
            if let Some(cached) = guard.as_ref() {
                if cached.loaded_at.elapsed() < KEYCHAIN_CACHE_TTL {
                    return cached.auth.clone();
                }
            }
        }
    }
    let auth = read_keychain_raw().and_then(|raw| parse_auth_blob(&raw, true));
    if let Ok(mut guard) = keychain_cache().lock() {
        *guard = Some(CachedKeychain {
            auth: auth.clone(),
            loaded_at: Instant::now(),
        });
    }
    auth
}

#[cfg(target_os = "macos")]
/// Codex writes this item in-process, so only Codex is trusted to read it.
/// Read in-process with prompts disabled: unless this build was already
/// allowed, the read fails quietly and usage falls back to the Codex RPC.
fn read_keychain_raw() -> Option<String> {
    crate::keychain::generic_password("Codex Auth")
}

fn parse_wham(value: &Value, now: i64) -> Snapshot {
    let rate_limit = value
        .get("rate_limit")
        .or_else(|| value.get("rateLimit"))
        .unwrap_or(&Value::Null);
    let mut windows: Vec<Window> = Vec::new();
    for (key, fallback_minutes) in [
        ("primary_window", 300_u64),
        ("secondary_window", 10_080_u64),
    ] {
        let raw = &rate_limit[key];
        if !raw.is_object() {
            continue;
        }
        let Some(used_percent) = number(raw, &["used_percent", "usedPercent"]) else {
            continue;
        };
        let seconds = number(raw, &["limit_window_seconds", "limitWindowSeconds"]);
        let minutes = seconds
            .filter(|s| *s > 0.)
            .map(|s| ((s / 60.).round() as u64).max(1))
            .unwrap_or(fallback_minutes);
        let resets_at = timestamp(&raw["reset_at"])
            .or_else(|| timestamp(&raw["resets_at"]))
            .or_else(|| timestamp(&raw["resetsAt"]))
            .or_else(|| {
                number(raw, &["reset_after_seconds", "resetAfterSeconds"])
                    .filter(|s| *s >= 0.)
                    .map(|s| now.saturating_add((s * 1000.).round() as i64))
            });
        if !windows.iter().any(|w| w.minutes == minutes) {
            windows.push(Window {
                used_percent: used_percent.clamp(0., 100.),
                group: None,
                minutes,
                resets_at,
            });
        }
    }
    windows.sort_by_key(|w| w.minutes);
    Snapshot {
        windows,
        updated_at: now,
        reset_credits: parse_reset_credits(value),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_wham_windows_reset_after_and_reset_credits() {
        let payload = json!({
            "plan_type": "plus",
            "rate_limit": {
                "primary_window": {
                    "used_percent": 12.5,
                    "limit_window_seconds": 18000,
                    "reset_at": 1797149300
                },
                "secondary_window": {
                    "used_percent": 48,
                    "limit_window_seconds": 604800,
                    "reset_after_seconds": 3600
                }
            },
            "rate_limit_reset_credits": {
                "available_count": 2,
                "credits": []
            }
        });
        let snapshot = parse_wham(&payload, 1_700_000_000_000);
        assert_eq!(snapshot.windows.len(), 2);
        assert_eq!(snapshot.windows[0].minutes, 300);
        assert_eq!(snapshot.windows[0].used_percent, 12.5);
        assert_eq!(snapshot.windows[0].resets_at, Some(1_797_149_300_000));
        assert_eq!(snapshot.windows[0].group, None);
        assert_eq!(snapshot.windows[1].minutes, 10_080);
        assert_eq!(snapshot.windows[1].used_percent, 48.);
        assert_eq!(
            snapshot.windows[1].resets_at,
            Some(1_700_000_000_000 + 3_600_000)
        );
        assert_eq!(snapshot.reset_credits.unwrap().available_count, 2);
    }

    #[test]
    fn parses_free_plan_monthly_wham_window() {
        let payload = json!({
            "plan_type": "free",
            "rate_limit": {
                "primary_window": {
                    "used_percent": 1,
                    "limit_window_seconds": 2592000,
                    "reset_at": 1799555427
                },
                "secondary_window": null
            }
        });
        let snapshot = parse_wham(&payload, 1_700_000_000_000);
        assert_eq!(snapshot.windows.len(), 1);
        assert_eq!(snapshot.windows[0].minutes, 43_200);
        assert_eq!(snapshot.windows[0].label(), "mo");
    }

    #[test]
    fn parses_auth_blob_without_accepting_invalid_headers() {
        let auth = parse_auth_blob(
            r#"{"tokens":{"access_token":"tok-1","account_id":"acc-1","refresh_token":"ref-1"}}"#,
            false,
        )
        .unwrap();
        assert_eq!(auth.access_token, "tok-1");
        assert_eq!(auth.account_id.as_deref(), Some("acc-1"));
        assert!(auth.has_refresh_token);
        assert!(parse_auth_blob(r#"{"tokens":{"id_token":"only-id"}}"#, false).is_none());
        assert!(parse_auth_blob(r#"{"tokens":{"access_token":"bad\r\nvalue"}}"#, false).is_none());
    }

    fn serve(
        status: &str,
        headers: &str,
        body: String,
    ) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/wham/usage", listener.local_addr().unwrap());
        let response = format!(
            "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                request.push_str(&line);
            }
            let _ = stream.write_all(response.as_bytes());
            request
        });
        (url, worker)
    }

    #[test]
    fn direct_http_sends_bearer_and_account_header_and_applies_backoff_on_429() {
        let auth = CodexAuth {
            access_token: "synthetic-codex-token".into(),
            account_id: Some("synthetic-account".into()),
            has_refresh_token: true,
            from_keychain: false,
        };
        let (url, worker) = serve(
            "200 OK",
            "",
            r#"{"rate_limit":{"primary_window":{"used_percent":7,"limit_window_seconds":18000,"reset_at":1797149300}}}"#
                .into(),
        );
        let snapshot = match fetch_wham(&auth, &url) {
            Ok(snapshot) => snapshot,
            Err(_) => panic!("expected ok snapshot"),
        };
        assert_eq!(snapshot.windows[0].used_percent, 7.);
        let req = worker.join().unwrap().to_lowercase();
        assert!(req.contains("authorization: bearer synthetic-codex-token\r\n"));
        assert!(req.contains("chatgpt-account-id: synthetic-account\r\n"));

        let (url, worker) = serve("429 Too Many Requests", "Retry-After: 180\r\n", "".into());
        match fetch_wham(&auth, &url) {
            Err(WhamError::Fetch(error)) => {
                assert!(!error.unavailable);
                assert_eq!(error.backoff_secs, Some(180));
            }
            _ => panic!("expected 429 fetch error"),
        }
        worker.join().unwrap();

        let err = unauthorized_error(&auth);
        assert!(!err.unavailable);
        assert!(err.after_turn);
        assert!(err.backoff_secs.is_some_and(|secs| secs <= 60));
    }

    #[test]
    fn a_401_rereads_auth_and_retries_with_a_rotated_token() {
        let stale = CodexAuth {
            access_token: "stale-token".into(),
            account_id: None,
            has_refresh_token: true,
            from_keychain: false,
        };
        let fresh = CodexAuth {
            access_token: "fresh-token".into(),
            ..stale.clone()
        };
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/wham/usage", listener.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write};
            let mut seen = Vec::new();
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    request.push_str(&line);
                }
                let body = r#"{"rate_limit":{"primary_window":{"used_percent":3,"limit_window_seconds":18000}}}"#;
                let response = if request.contains("stale-token") {
                    "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .to_string()
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                };
                let _ = stream.write_all(response.as_bytes());
                seen.push(request);
            }
            seen
        });
        let mut reloaded = false;
        let snapshot = fetch_reloading(stale, &url, || {
            reloaded = true;
            Some(fresh)
        })
        .unwrap();
        assert!(reloaded);
        assert_eq!(snapshot.windows[0].used_percent, 3.);
        assert_eq!(worker.join().unwrap().len(), 2);
    }
}
