use super::{
    http_agent, now_ms, parse_claude, retry_after_secs, FetchError, Snapshot,
    EXPIRED_TOKEN_BACKOFF_SECS,
};
use serde_json::Value;
use std::{
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

const CLAUDE_USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const CREDENTIAL_CACHE_TTL: Duration = Duration::from_secs(60);

struct CachedCredentials {
    value: Value,
    loaded_at: Instant,
}

type CredentialCache = Mutex<HashMap<Option<PathBuf>, Arc<OnceLock<Option<CachedCredentials>>>>>;

fn credential_cache() -> &'static CredentialCache {
    static CACHE: OnceLock<CredentialCache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn invalidate_cached_credentials(config: Option<&Path>, rejected: Option<&Value>) {
    let key = config.map(Path::to_path_buf);
    if let Ok(mut guard) = credential_cache().lock() {
        // A late 401 must not evict a newer login or a refresh in progress.
        if rejected.is_none()
            || guard
                .get(&key)
                .and_then(|slot| slot.get())
                .and_then(Option::as_ref)
                .map(|c| &c.value)
                == rejected
        {
            guard.remove(&key);
        }
    }
}

pub(super) fn fetch_for(profile: &crate::accounts::Profile) -> Result<Snapshot, FetchError> {
    let config = profile
        .directory(crate::provider::Kind::Claude)
        .map_err(FetchError::failed)?
        .or_else(config_dir);
    let (credentials, from_cache) = load_credentials(config.as_deref(), read_credentials)
        .ok_or_else(|| {
            FetchError::unavailable("Sign in with claude auth login, then refresh usage.")
        })?;
    match fetch_with_credentials(&credentials, CLAUDE_USAGE_URL) {
        Ok(snapshot) => Ok(snapshot),
        Err(ClaudeAttemptError::Unauthorized) if from_cache => {
            invalidate_cached_credentials(config.as_deref(), Some(&credentials));
            let Some((fresh, _)) = load_credentials(config.as_deref(), read_credentials) else {
                return Err(FetchError::unavailable(
                    "Sign in with claude auth login, then refresh usage.",
                ));
            };
            let fresh_oauth = fresh.get("claudeAiOauth").unwrap_or(&fresh);
            let old_oauth = credentials.get("claudeAiOauth").unwrap_or(&credentials);
            if fresh_oauth["accessToken"] == old_oauth["accessToken"] {
                return Err(expired_error(fresh_oauth));
            }
            match fetch_with_credentials(&fresh, CLAUDE_USAGE_URL) {
                Ok(snapshot) => Ok(snapshot),
                Err(ClaudeAttemptError::Unauthorized) => Err(expired_error(fresh_oauth)),
                Err(ClaudeAttemptError::Fetch(error)) => Err(error),
            }
        }
        Err(ClaudeAttemptError::Unauthorized) => {
            invalidate_cached_credentials(config.as_deref(), Some(&credentials));
            let oauth = credentials.get("claudeAiOauth").unwrap_or(&credentials);
            Err(expired_error(oauth))
        }
        Err(ClaudeAttemptError::Fetch(error)) => Err(error),
    }
}

enum ClaudeAttemptError {
    Unauthorized,
    Fetch(FetchError),
}

fn fetch_with_credentials(credentials: &Value, url: &str) -> Result<Snapshot, ClaudeAttemptError> {
    let oauth = credentials.get("claudeAiOauth").unwrap_or(credentials);
    let token = oauth["accessToken"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            ClaudeAttemptError::Fetch(FetchError::unavailable("Claude is not signed in."))
        })?;
    let expiry = oauth["expiresAt"]
        .as_i64()
        .or_else(|| oauth["expiresAt"].as_str()?.parse::<i64>().ok());
    // The CLI owns its rotating refresh token. Never refresh or write it here.
    if expiry.is_some_and(|at| at <= now_ms()) {
        return Err(ClaudeAttemptError::Unauthorized);
    }
    let response = http_agent(url)
        .get(url)
        .set("Authorization", &format!("Bearer {token}"))
        .set("anthropic-beta", "oauth-2025-04-20")
        .set("User-Agent", &user_agent())
        .call()
        .map_err(|error| match error {
            ureq::Error::Status(401, _) => ClaudeAttemptError::Unauthorized,
            ureq::Error::Status(403, _) => ClaudeAttemptError::Fetch(FetchError::unavailable(
                "Claude usage is unavailable for this account.",
            )),
            ureq::Error::Status(429, response) => ClaudeAttemptError::Fetch(
                FetchError::failed("Claude usage request failed (429).")
                    .with_backoff(retry_after_secs(&response)),
            ),
            ureq::Error::Status(status, _) => ClaudeAttemptError::Fetch(FetchError::failed(
                format!("Claude usage request failed ({status})."),
            )),
            _ => ClaudeAttemptError::Fetch(FetchError::failed(
                "Could not reach Claude usage. Try refreshing again.",
            )),
        })?;
    let mut body = String::new();
    response
        .into_reader()
        .take(1024 * 1024)
        .read_to_string(&mut body)
        .map_err(|_| {
            ClaudeAttemptError::Fetch(FetchError::failed("Could not read Claude usage response."))
        })?;
    let value = serde_json::from_str(&body).map_err(|_| {
        ClaudeAttemptError::Fetch(FetchError::failed("Claude usage response was not JSON."))
    })?;
    parse_claude(&value).map_err(ClaudeAttemptError::Fetch)
}

/// Claude Code's User-Agent with the installed CLI version, read once from
/// the native installer's version store or the npm package (no process is
/// spawned). The fallback is used only when no installation is found.
fn user_agent() -> String {
    static AGENT: OnceLock<String> = OnceLock::new();
    AGENT
        .get_or_init(|| {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            format!(
                "claude-code/{}",
                installed_version(home.as_deref()).unwrap_or_else(|| "2.1.0".into())
            )
        })
        .clone()
}

fn installed_version(home: Option<&Path>) -> Option<String> {
    let parse = |text: &str| semver::Version::parse(text.trim()).ok();
    // Native installer: ~/.local/share/claude/versions/<version>
    let native = home
        .map(|home| home.join(".local/share/claude/versions"))
        .and_then(|dir| std::fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| parse(&entry.file_name().to_string_lossy()))
        .max();
    if let Some(version) = native {
        return Some(version.to_string());
    }
    // npm global installs.
    let mut prefixes = vec![PathBuf::from("/opt/homebrew"), PathBuf::from("/usr/local")];
    if let Some(home) = home {
        prefixes.push(home.join(".npm-global"));
    }
    prefixes
        .into_iter()
        .map(|prefix| prefix.join("lib/node_modules/@anthropic-ai/claude-code/package.json"))
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
        .filter_map(|package| parse(package["version"].as_str()?))
        .max()
        .map(|version| version.to_string())
}

/// The access token lasts about 8 hours. While a refresh token is present the
/// CLI renews it on its next run, so that is not a sign-out: a failed (not
/// unavailable) result keeps the last usage and hides the sign-in panel. The
/// short backoff is cleared early when a Claude turn finishes.
fn expired_error(oauth: &Value) -> FetchError {
    if oauth["refreshToken"]
        .as_str()
        .is_some_and(|s| !s.trim().is_empty())
    {
        FetchError::failed("Claude usage updates after your next Claude message.")
            .with_backoff(EXPIRED_TOKEN_BACKOFF_SECS)
            .after_turn()
    } else {
        FetchError::unavailable("Claude sign-in expired. Run claude auth login, then refresh.")
            .with_backoff(EXPIRED_TOKEN_BACKOFF_SECS)
    }
}

/// The CLI's config dir: the app's own `CLAUDE_CONFIG_DIR`, else the login
/// shell's (a Finder launch hands that one to the CLI it starts).
fn config_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            crate::scm::shell::cached_login_shell_var("CLAUDE_CONFIG_DIR").map(PathBuf::from)
        })
}

fn load_credentials(
    config: Option<&Path>,
    read: impl FnOnce(Option<PathBuf>) -> Option<Value>,
) -> Option<(Value, bool)> {
    let key = config.map(Path::to_path_buf);
    // Share a cold read per profile, never holding the global lock during I/O.
    // Removing a slot also detaches any in-flight read from the cache.
    let slot = {
        let mut cache = credential_cache().lock().ok()?;
        let slot = cache.entry(key.clone()).or_default();
        if let Some(value) = slot.get() {
            if let Some(cached) = value
                .as_ref()
                .filter(|c| c.loaded_at.elapsed() < CREDENTIAL_CACHE_TTL)
            {
                return Some((cached.value.clone(), true));
            }
            *slot = Arc::default();
        }
        slot.clone()
    };
    let cached = slot
        .get_or_init(|| {
            read(key).map(|value| CachedCredentials {
                value,
                loaded_at: Instant::now(),
            })
        })
        .as_ref()?;
    Some((cached.value.clone(), false))
}

fn read_credentials(config: Option<PathBuf>) -> Option<Value> {
    // On macOS the CLI keeps its login in Keychain only. An item that is there
    // but blank (the CLI clears it when a refresh fails) means signed out; an
    // old .credentials.json must not stand in for it, or the footer would
    // promise a renewal with a long-dead refresh token and hide Sign in.
    #[cfg(target_os = "macos")]
    {
        if let Some(raw) = keychain(config.as_deref()) {
            return credential_blob(&raw);
        }
    }
    let dir = config.or_else(|| {
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(|home| PathBuf::from(home).join(".claude"))
    })?;
    let raw = std::fs::read_to_string(dir.join(".credentials.json")).ok()?;
    credential_blob(&raw)
}
fn credential_blob(raw: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(raw.trim()).ok()?;
    value.get("claudeAiOauth").unwrap_or(&value)["accessToken"]
        .as_str()
        .filter(|s| !s.trim().is_empty())?;
    Some(value)
}

#[cfg(target_os = "macos")]
pub(crate) fn delete_keychain(config: &std::path::Path) -> Result<(), String> {
    use crate::process;
    use std::{
        process::{Command, Stdio},
        time::Instant,
    };
    invalidate_cached_credentials(Some(config), None);
    let service = keychain_service(Some(config));
    let mut command = Command::new("/usr/bin/security");
    command
        .args(["delete-generic-password", "-s", &service])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    process::isolate(&mut command);
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let _registration = process::register(child.id());
    let deadline = Instant::now() + Duration::from_secs(5);
    let result = loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() || status.code() == Some(44) => break Ok(()),
            Ok(Some(_)) => {
                break Err("Could not remove the account's Claude Keychain credentials".into());
            }
            Err(e) => break Err(e.to_string()),
            Ok(None) if Instant::now() >= deadline => {
                break Err("Removing Claude credentials timed out".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    process::terminate(&mut child);
    invalidate_cached_credentials(Some(config), None);
    result
}

#[cfg(target_os = "macos")]
fn keychain_service(config: Option<&std::path::Path>) -> String {
    use sha2::{Digest, Sha256};
    use unicode_normalization::UnicodeNormalization;
    config
        .map(|dir| {
            let selector: String = dir.to_string_lossy().nfc().collect();
            let digest = format!("{:x}", Sha256::digest(selector.as_bytes()));
            format!("Claude Code-credentials-{}", &digest[..8])
        })
        .unwrap_or_else(|| "Claude Code-credentials".into())
}

#[cfg(target_os = "macos")]
/// The raw Keychain secret, or None when there is no item (or it cannot be read).
/// Claude Code writes this item through `/usr/bin/security`, and every token
/// refresh resets its access list to that tool alone, so an in-process read
/// asked the user again after each refresh. Reading through `security`, as
/// the CLI does, never prompts.
fn keychain(config: Option<&std::path::Path>) -> Option<String> {
    crate::keychain::security_tool_password(&keychain_service(config))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concurrent_reads_share_a_profile_and_a_late_401_cannot_evict_its_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let config = Some(dir.path());
        let reads = std::sync::atomic::AtomicUsize::new(0);
        let start = std::sync::Barrier::new(4);
        let first = Value::from("fixture-1");
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    start.wait();
                    let value = load_credentials(config, |_| {
                        reads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        std::thread::sleep(Duration::from_millis(20));
                        Some(first.clone())
                    });
                    assert_eq!(value.unwrap().0, first);
                });
            }
        });
        assert_eq!(reads.into_inner(), 1);
        invalidate_cached_credentials(config, Some(&first));
        assert!(load_credentials(config, |_| None).is_none());
        let second = Value::from("fixture-2");
        assert_eq!(
            load_credentials(config, |_| Some(second.clone())),
            Some((second.clone(), false))
        );
        invalidate_cached_credentials(config, Some(&first));
        assert_eq!(
            load_credentials(config, |_| panic!("unexpected read")),
            Some((second, true))
        );
        invalidate_cached_credentials(config, None);
    }

    #[test]
    fn an_expired_access_token_with_a_refresh_token_is_not_a_sign_out() {
        let renewable = serde_json::json!({"accessToken":"a","refreshToken":"r","expiresAt":1});
        assert!(!expired_error(&renewable).unavailable);
        // Claude Code blanks both tokens when a refresh fails.
        let wiped = serde_json::json!({"accessToken":"","refreshToken":"","expiresAt":0});
        assert!(expired_error(&wiped).unavailable);
        assert!(expired_error(&serde_json::json!({"accessToken":"a"})).unavailable);
    }
    #[test]
    fn accepts_nested_and_legacy_credentials_without_logging_secrets() {
        assert!(
            credential_blob(r#"{"claudeAiOauth":{"accessToken":"test","expiresAt":123}}"#)
                .is_some()
        );
        assert!(credential_blob(r#"{"accessToken":"test"}"#).is_some());
        assert!(credential_blob(r#"{"accessToken":" "}"#).is_none());
        assert!(credential_blob("invalid").is_none());
    }
    #[test]
    fn rate_limit_429_returns_backoff_without_clearing_cached_usage() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/usage", listener.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() {
                    break;
                }
            }
            let _ = stream.write_all(
                b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 240\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        });
        let creds = serde_json::json!({
            "claudeAiOauth": {"accessToken": "synthetic", "expiresAt": 9999999999999_i64}
        });
        match fetch_with_credentials(&creds, &url) {
            Err(ClaudeAttemptError::Fetch(error)) => {
                assert!(!error.unavailable);
                assert_eq!(error.backoff_secs, Some(240));
            }
            _ => panic!("expected 429 fetch error"),
        }
        worker.join().unwrap();
    }
    #[test]
    fn expired_tokens_back_off_briefly_and_clear_after_a_turn() {
        let renewable = serde_json::json!({"accessToken":"a","refreshToken":"r","expiresAt":1});
        let error = expired_error(&renewable);
        assert!(error.after_turn);
        assert!(error.backoff_secs.is_some_and(|secs| secs <= 60));
        let wiped = serde_json::json!({"accessToken":"","refreshToken":""});
        assert!(!expired_error(&wiped).after_turn);
    }
    #[test]
    fn user_agent_uses_the_installed_claude_version() {
        let home = tempfile::tempdir().unwrap();
        let versions = home.path().join(".local/share/claude/versions");
        std::fs::create_dir_all(&versions).unwrap();
        for name in ["2.0.9", "2.1.12", "not-a-version", "2.1.3"] {
            std::fs::write(versions.join(name), "").unwrap();
        }
        assert_eq!(
            installed_version(Some(home.path())).as_deref(),
            Some("2.1.12")
        );
        assert!(user_agent().starts_with("claude-code/"));
    }
}
