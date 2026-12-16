//! Fast subscription usage for Antigravity, matching AgentWidget:
//! 1. First queries a running local Antigravity LanguageServerService on
//!    127.0.0.1 (`RetrieveUserQuotaSummary`, discovered via
//!    `~/.gemini/antigravity/daemon/hub_*.json` or running process flags,
//!    never touching Pi's agy bridge port 47400).
//! 2. Falls back to the official zero-turn `agy --print=/usage --output-format json`
//!    CLI probe (with validated binary version cached in memory).
use super::{now_ms, timestamp, FetchError, Snapshot, Window};
use serde_json::Value;

const MISSING: &str =
    "Antigravity CLI (agy) was not found. Install version 1.1.11 or newer, then refresh.";
const OLD: &str = "Antigravity CLI is too old. Upgrade to version 1.1.11 or newer, then refresh.";
const LOGIN: &str = "Antigravity is not signed in. Run agy in a terminal to sign in, then refresh.";
const FAILED: &str = "Could not fetch Antigravity usage. Try refreshing again.";
const INVALID: &str = "Antigravity returned an invalid usage report.";
const EMPTY: &str = "No Antigravity subscription usage available for this account.";
const TIMEOUT: &str = "Antigravity usage request timed out or exited";

/// Pi's local agy bridge listens on 127.0.0.1:47400 and must never be probed.
const PI_AGY_BRIDGE_PORT: u16 = 47400;

#[cfg(unix)]
const LOCAL_SVC: &str = "/exa.language_server_pb.LanguageServerService/RetrieveUserQuotaSummary";
#[cfg(unix)]
const LOCAL_META: &str = r#"{"metadata":{"ideName":"antigravity","extensionName":"antigravity","locale":"en","ideVersion":"unknown"}}"#;

#[cfg(unix)]
#[derive(Clone, Debug, PartialEq, Eq)]
struct LocalEndpoint {
    pid: u32,
    port: u16,
    tls: bool,
    csrf_token: String,
}

#[cfg(unix)]
#[derive(Clone, Debug, PartialEq, Eq)]
struct LocalCandidate {
    pid: u32,
    ext_port: Option<u16>,
    csrf_token: String,
    hub: bool,
    ide: bool,
}

#[cfg(unix)]
fn local_cache() -> &'static std::sync::Mutex<Option<LocalEndpoint>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<Option<LocalEndpoint>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(None))
}

/// After local discovery found no language server, skip the `pgrep`/`lsof`/
/// `curl` sweep for this long and go straight to the CLI.
#[cfg(unix)]
const DISCOVERY_MISS_TTL: std::time::Duration = std::time::Duration::from_secs(5 * 60);

#[cfg(unix)]
fn discovery_miss() -> &'static std::sync::Mutex<Option<std::time::Instant>> {
    static MISS: std::sync::OnceLock<std::sync::Mutex<Option<std::time::Instant>>> =
        std::sync::OnceLock::new();
    MISS.get_or_init(|| std::sync::Mutex::new(None))
}

#[cfg(unix)]
fn discovery_suppressed(missed: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    missed.is_some_and(|at| now.saturating_duration_since(at) < DISCOVERY_MISS_TTL)
}

#[cfg(unix)]
fn verified_cli_cache(
) -> &'static std::sync::Mutex<Option<(std::path::PathBuf, Option<std::time::SystemTime>)>> {
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<Option<(std::path::PathBuf, Option<std::time::SystemTime>)>>,
    > = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(None))
}

#[cfg(unix)]
pub(super) fn fetch() -> Result<Snapshot, FetchError> {
    if let Some(snapshot) = fetch_local() {
        return Ok(snapshot);
    }
    fetch_via_cli()
}

#[cfg(not(unix))]
pub(super) fn fetch() -> Result<Snapshot, FetchError> {
    Err(FetchError::unavailable(
        "No subscription usage is available for Antigravity.",
    ))
}

#[cfg(unix)]
fn fetch_local() -> Option<Snapshot> {
    let cached = local_cache().lock().ok().and_then(|g| g.clone());
    if let Some(endpoint) = cached {
        if endpoint.port != PI_AGY_BRIDGE_PORT && (endpoint.pid == 0 || pid_alive(endpoint.pid)) {
            if let Some(snapshot) = query_local(&endpoint) {
                return Some(snapshot);
            }
        }
        if let Ok(mut guard) = local_cache().lock() {
            *guard = None;
        }
    }

    let now = std::time::Instant::now();
    if discovery_suppressed(discovery_miss().lock().ok().and_then(|g| *g), now) {
        return None;
    }
    let mut candidates = hub_candidates();
    candidates.extend(process_candidates());
    for candidate in candidates {
        let mut ports = if candidate.pid > 0 {
            listening_ports(candidate.pid)
        } else {
            Vec::new()
        };
        if let Some(ext) = candidate.ext_port {
            ports.retain(|p| *p != ext);
            ports.insert(0, ext);
        }
        let ports = filter_candidate_ports(ports);
        let tls_order = if candidate.hub {
            [false, true]
        } else {
            [true, false]
        };
        for port in ports {
            for tls in tls_order {
                let endpoint = LocalEndpoint {
                    pid: candidate.pid,
                    port,
                    tls,
                    csrf_token: candidate.csrf_token.clone(),
                };
                if let Some(snapshot) = query_local(&endpoint) {
                    if let Ok(mut guard) = local_cache().lock() {
                        *guard = Some(endpoint);
                    }
                    if let Ok(mut guard) = discovery_miss().lock() {
                        *guard = None;
                    }
                    return Some(snapshot);
                }
            }
        }
    }
    if let Ok(mut guard) = discovery_miss().lock() {
        *guard = Some(now);
    }
    None
}

#[cfg(unix)]
fn pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
    if rc == 0 {
        return true;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(unix)]
fn daemon_dir() -> Option<std::path::PathBuf> {
    crate::accounts::home().map(|home| home.join(".gemini/antigravity/daemon"))
}

#[cfg(unix)]
fn hub_candidates() -> Vec<LocalCandidate> {
    let Some(dir) = daemon_dir() else {
        return Vec::new();
    };
    hub_candidates_in(&dir, pid_alive)
}

#[cfg(unix)]
fn hub_candidates_in(dir: &std::path::Path, is_alive: impl Fn(u32) -> bool) -> Vec<LocalCandidate> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<(std::time::SystemTime, u16, std::path::PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(port) = name
            .strip_prefix("hub_")
            .and_then(|s| s.strip_suffix(".json"))
            .and_then(|s| s.parse::<u16>().ok())
        else {
            continue;
        };
        if port == PI_AGY_BRIDGE_PORT {
            continue;
        }
        let mtime = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .unwrap_or(std::time::UNIX_EPOCH);
        files.push((mtime, port, entry.path()));
    }
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out = Vec::new();
    for (_, port, path) in files {
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let Some(token) = value["csrfToken"].as_str().filter(|s| valid_token(s)) else {
            continue;
        };
        let pid = value["pid"].as_u64().unwrap_or(0) as u32;
        if pid > 0 && !is_alive(pid) {
            continue;
        }
        out.push(LocalCandidate {
            pid,
            ext_port: Some(port),
            csrf_token: token.to_owned(),
            hub: true,
            ide: true,
        });
    }
    out
}

#[cfg(unix)]
fn process_candidates() -> Vec<LocalCandidate> {
    use std::{process::Command, time::Duration};
    let mut command = Command::new("/usr/bin/pgrep");
    command
        .args(["-fl", "(agy|language_server)"])
        .env("LC_ALL", "C");
    let Ok((status, out, _)) =
        crate::cli::command_output_with_stdin(command, None, Duration::from_secs(3), 512 * 1024)
    else {
        return Vec::new();
    };
    if !status.success() {
        return Vec::new();
    }
    let daemon = daemon_dir();
    parse_process_candidates(&out, daemon.as_deref())
}

#[cfg(unix)]
fn parse_process_candidates(
    pgrep_output: &str,
    daemon_dir: Option<&std::path::Path>,
) -> Vec<LocalCandidate> {
    static CSRF_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static HUB_PORT_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static EXT_PORT_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static HUB_FLAG_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let csrf_re =
        CSRF_RE.get_or_init(|| regex::Regex::new(r"--csrf_token[=\s]+([A-Za-z0-9-]+)").unwrap());
    let hub_port_re =
        HUB_PORT_RE.get_or_init(|| regex::Regex::new(r"--hub-port[=\s]+(\d+)").unwrap());
    let ext_port_re = EXT_PORT_RE.get_or_init(|| {
        regex::Regex::new(r"--(?:extension_server_port|hub-port)[=\s]+(\d+)").unwrap()
    });
    let hub_flag_re =
        HUB_FLAG_RE.get_or_init(|| regex::Regex::new(r"(?:^|\s)--hub(?:\s|=|$)").unwrap());

    let mut cands = Vec::new();
    for line in pgrep_output.lines() {
        let trimmed = line.trim();
        let Some((pid_str, cmd)) = trimmed.split_once(char::is_whitespace) else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        let cmd = cmd.trim_start();
        let low = cmd.to_ascii_lowercase();
        if !["--extension_server_port", "--hub-port", "--csrf_token"]
            .iter()
            .any(|flag| cmd.contains(flag))
        {
            continue;
        }
        if !low.contains("antigravity") && !(low.contains("agy") && low.contains("--hub")) {
            continue;
        }
        let mut token = csrf_re
            .captures(cmd)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_owned());
        if token.is_none() {
            let hub_port = hub_port_re
                .captures(cmd)
                .and_then(|c| c.get(1))
                .and_then(|m| m.as_str().parse::<u16>().ok())
                .filter(|p| *p != PI_AGY_BRIDGE_PORT);
            if let (Some(hub_port), Some(dir)) = (hub_port, daemon_dir) {
                if let Ok(raw) = std::fs::read_to_string(dir.join(format!("hub_{hub_port}.json"))) {
                    if let Ok(value) = serde_json::from_str::<Value>(&raw) {
                        if value["pid"].as_u64() == Some(pid as u64) {
                            token = value["csrfToken"]
                                .as_str()
                                .filter(|s| valid_token(s))
                                .map(str::to_owned);
                        }
                    }
                }
            }
        }
        let Some(csrf_token) = token.filter(|s| valid_token(s)) else {
            continue;
        };
        let ext_port = ext_port_re
            .captures(cmd)
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse::<u16>().ok())
            .filter(|p| *p != PI_AGY_BRIDGE_PORT);
        let hub = hub_flag_re.is_match(cmd);
        let ide = low.contains("antigravity.app") || low.contains("--app_data_dir");
        cands.push(LocalCandidate {
            pid,
            ext_port,
            csrf_token,
            hub,
            ide,
        });
    }
    cands.sort_by_key(|c| !c.ide);
    cands
}

#[cfg(unix)]
fn listening_ports(pid: u32) -> Vec<u16> {
    use std::{process::Command, time::Duration};
    let mut command = Command::new("/usr/sbin/lsof");
    command.args(["-nP", "-a", "-iTCP", "-sTCP:LISTEN", "-p", &pid.to_string()]);
    let Ok((status, out, _)) =
        crate::cli::command_output_with_stdin(command, None, Duration::from_secs(3), 256 * 1024)
    else {
        return Vec::new();
    };
    if !status.success() {
        return Vec::new();
    }
    parse_listening_ports(&out)
}

fn parse_listening_ports(lsof_output: &str) -> Vec<u16> {
    static PORT_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = PORT_RE.get_or_init(|| regex::Regex::new(r":(\d+) \(LISTEN\)").unwrap());
    let mut ports: Vec<u16> = re
        .captures_iter(lsof_output)
        .filter_map(|c| c.get(1)?.as_str().parse::<u16>().ok())
        .collect();
    ports.sort_unstable();
    ports.dedup();
    filter_candidate_ports(ports)
}

fn filter_candidate_ports(ports: Vec<u16>) -> Vec<u16> {
    let mut out = Vec::with_capacity(ports.len());
    for port in ports {
        if port == 0 || port == PI_AGY_BRIDGE_PORT || out.contains(&port) {
            continue;
        }
        out.push(port);
    }
    out
}

fn valid_token(token: &str) -> bool {
    !token.is_empty() && token.bytes().all(|b| (0x21..=0x7e).contains(&b))
}

#[cfg(unix)]
fn query_local(endpoint: &LocalEndpoint) -> Option<Snapshot> {
    use std::{process::Command, time::Duration};
    if endpoint.port == 0
        || endpoint.port == PI_AGY_BRIDGE_PORT
        || !valid_token(&endpoint.csrf_token)
    {
        return None;
    }
    let scheme = if endpoint.tls { "https" } else { "http" };
    let url = format!("{scheme}://127.0.0.1:{}{LOCAL_SVC}", endpoint.port);
    let mut command = Command::new("/usr/bin/curl");
    command.arg("-sS");
    if endpoint.tls {
        command.arg("-k");
    } else {
        command.arg("--http2-prior-knowledge");
    }
    command.args([
        "--max-time",
        "3",
        "-X",
        "POST",
        "-H",
        "@-",
        "--data-binary",
        LOCAL_META,
        "-w",
        "\n%{http_code}",
        &url,
    ]);
    // Pass CSRF token via stdin so it never appears in process argument lists.
    let headers = format!(
        "Content-Type: application/json\nConnect-Protocol-Version: 1\nX-Codeium-Csrf-Token: {}\n",
        endpoint.csrf_token
    );
    let (status, out, _) = crate::cli::command_output_with_stdin(
        command,
        Some(headers.as_bytes()),
        Duration::from_secs(5),
        512 * 1024,
    )
    .ok()?;
    if !status.success() {
        return None;
    }
    let (body, code) = out.rsplit_once('\n')?;
    if code.trim() != "200" {
        return None;
    }
    let value: Value = serde_json::from_str(body).ok()?;
    parse_local_summary(&value)
}

fn infer_group_name(group: &Value, buckets: &[Value]) -> Option<String> {
    for key in ["name", "displayName", "display_name", "title", "label"] {
        if let Some(name) = group[key].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            return Some(name.to_owned());
        }
    }
    for bucket in buckets {
        let bid = bucket["bucketId"]
            .as_str()
            .or_else(|| bucket["bucket_id"].as_str())
            .or_else(|| bucket["id"].as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if bid.starts_with("gemini") {
            return Some("Gemini Models".into());
        }
        if bid.starts_with("3p") || bid.contains("claude") || bid.contains("gpt") {
            return Some("Claude and GPT models".into());
        }
    }
    None
}

fn infer_bucket_minutes(bucket: &Value) -> Option<u64> {
    if let Some(window) = bucket["window"].as_str() {
        return match window.to_ascii_lowercase().as_str() {
            "5h" | "five_hour" | "five-hour" => Some(300),
            "daily" | "1d" => Some(1_440),
            "weekly" | "7d" => Some(10_080),
            "monthly" | "30d" => Some(43_200),
            _ => None,
        };
    }
    for key in ["bucketId", "bucket_id", "id", "name", "displayName"] {
        let Some(text) = bucket[key].as_str() else {
            continue;
        };
        let low = text.to_ascii_lowercase();
        if low.ends_with("-5h")
            || low.contains("five hour")
            || low.contains("5-hour")
            || low.contains("5h")
        {
            return Some(300);
        }
        if low.ends_with("-weekly") || low.contains("weekly") {
            return Some(10_080);
        }
        if low.ends_with("-daily") || low.contains("daily") {
            return Some(1_440);
        }
        if low.ends_with("-monthly") || low.contains("monthly") {
            return Some(43_200);
        }
    }
    None
}

fn parse_local_summary(value: &Value) -> Option<Snapshot> {
    let groups = value
        .get("response")
        .and_then(|r| r.get("groups"))
        .or_else(|| value.get("groups"))
        .and_then(Value::as_array)?;
    let mut windows = Vec::new();
    for group in groups {
        let Some(buckets) = group["buckets"].as_array() else {
            continue;
        };
        let group_name = infer_group_name(group, buckets);
        let mut group_windows: Vec<Window> = Vec::new();
        for bucket in buckets {
            if bucket["disabled"] == true {
                continue;
            }
            let Some(minutes) = infer_bucket_minutes(bucket) else {
                continue;
            };
            let resets_at =
                timestamp(&bucket["resetTime"]).or_else(|| timestamp(&bucket["reset_time"]));
            // Proto3 omits zero-valued floats: missing remainingFraction with a
            // reset timestamp means exhausted (0.0); without one means full (1.0).
            let remaining = bucket
                .get("remainingFraction")
                .or_else(|| bucket.get("remaining_fraction"))
                .and_then(Value::as_f64)
                .filter(|f| f.is_finite())
                .unwrap_or_else(|| if resets_at.is_some() { 0. } else { 1. })
                .clamp(0., 1.);
            if !group_windows.iter().any(|w| w.minutes == minutes) {
                group_windows.push(Window {
                    used_percent: ((1. - remaining) * 100.).clamp(0., 100.),
                    group: group_name.clone(),
                    minutes,
                    resets_at,
                });
            }
        }
        group_windows.sort_by_key(|w| w.minutes);
        windows.extend(group_windows);
    }
    if windows.is_empty() {
        return None;
    }
    Some(Snapshot {
        windows,
        updated_at: now_ms(),
        ..Default::default()
    })
}

#[cfg(unix)]
fn resolve_agy_binary() -> Option<std::path::PathBuf> {
    if let Some(path) = crate::scm::resolve_gui_binary("agy") {
        return Some(path);
    }
    let mut candidates = Vec::new();
    if let Some(home) = crate::accounts::home() {
        candidates.push(home.join(".local/bin/agy"));
    }
    candidates.push(std::path::PathBuf::from(
        "/Applications/Gemini.app/Contents/Helpers/agy",
    ));
    candidates.push(std::path::PathBuf::from("/opt/homebrew/bin/agy"));
    candidates.push(std::path::PathBuf::from("/usr/local/bin/agy"));
    candidates.into_iter().find(|p| p.is_file())
}

#[cfg(unix)]
fn fetch_via_cli() -> Result<Snapshot, FetchError> {
    use std::{fs, os::unix::fs::PermissionsExt, process::Command, time::Duration};

    // agy is a separate executable from the Antigravity ACP server.
    let binary = require_cli(resolve_agy_binary())?;
    let dir = tempfile::tempdir().map_err(|_| FetchError::failed(FAILED))?;
    for name in ["open", "xdg-open"] {
        let path = dir.path().join(name);
        fs::write(&path, "#!/bin/sh\nexit 1\n")
            .and_then(|()| fs::set_permissions(&path, fs::Permissions::from_mode(0o700)))
            .map_err(|_| FetchError::failed(FAILED))?;
    }
    let path = std::env::join_paths([
        dir.path(),
        "/usr/bin".as_ref(),
        "/bin".as_ref(),
        "/usr/sbin".as_ref(),
        "/sbin".as_ref(),
    ])
    .map_err(|_| FetchError::failed(FAILED))?;
    let command = || {
        let mut command = Command::new(&binary);
        command.env_clear();
        for key in ["HOME", "USER", "LOGNAME", "TMPDIR", "LANG", "LC_ALL"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        command
            .current_dir(dir.path())
            .env("PATH", &path)
            .env("BROWSER", dir.path().join("open"))
            .env("AGY_CLI_DISABLE_AUTO_UPDATE", "true")
            .env("NO_COLOR", "1")
            .env("TERM", "dumb");
        command
    };

    let mtime = fs::metadata(&binary).ok().and_then(|m| m.modified().ok());
    let already_verified = verified_cli_cache()
        .lock()
        .ok()
        .is_some_and(|guard| guard.as_ref() == Some(&(binary.clone(), mtime)));
    if !already_verified {
        let mut version = command();
        version.arg("--version");
        let (status, version, _) = crate::cli::command_output(version, Duration::from_secs(5))
            .map_err(|_| FetchError::failed(FAILED))?;
        if !status.success() {
            return Err(FetchError::failed(FAILED));
        }
        check_version(&version)?;
        if let Ok(mut guard) = verified_cli_cache().lock() {
            *guard = Some((binary.clone(), mtime));
        }
    }

    let mut query = command();
    query.args([
        "--print=/usage",
        "--output-format",
        "json",
        "--disable-slash-commands=false",
    ]);
    let (status, out, err) = crate::cli::command_output(query, Duration::from_secs(15))
        .map_err(|_| FetchError::failed(TIMEOUT))?;
    parse(status.success(), &out, &err)
}

fn require_cli<T>(binary: Option<T>) -> Result<T, FetchError> {
    binary.ok_or_else(|| FetchError::unavailable(MISSING))
}

fn check_version(output: &str) -> Result<(), FetchError> {
    let version = output
        .split_whitespace()
        .find_map(|word| word.trim_start_matches('v').parse::<semver::Version>().ok())
        .ok_or_else(|| FetchError::failed(OLD))?;
    if version < semver::Version::new(1, 1, 11) {
        return Err(FetchError::unavailable(OLD));
    }
    Ok(())
}

fn parse(success: bool, out: &str, err: &str) -> Result<Snapshot, FetchError> {
    let report = serde_json::from_str::<Value>(out).unwrap_or_default();
    let command = &report["command"];
    if !success
        || report["status"] != "SUCCESS"
        || report["num_turns"].as_u64() != Some(0)
        || command["name"] != "usage"
    {
        let auth_required = [out, err].into_iter().any(|text| {
            let text = text.to_ascii_lowercase();
            [
                "authentication required",
                "authentication_required",
                "not authenticated",
                "not signed in",
                "login required",
                "login_required",
                "please sign in",
                "please log in",
                "invalid_grant",
                "user interaction is not allowed",
            ]
            .iter()
            .any(|phrase| text.contains(phrase))
        });
        return Err(if auth_required {
            FetchError::unavailable(LOGIN)
        } else if !success {
            FetchError::failed(FAILED)
        } else {
            FetchError::failed(INVALID)
        });
    }

    let groups = command["data"]["groups"]
        .as_array()
        .ok_or_else(|| FetchError::failed(INVALID))?;
    let mut windows = Vec::new();
    for group in groups {
        let name = group["name"]
            .as_str()
            .filter(|name| !name.trim().is_empty())
            .ok_or_else(|| FetchError::failed(INVALID))?;
        let buckets = group["buckets"]
            .as_array()
            .ok_or_else(|| FetchError::failed(INVALID))?;
        for (period, minutes) in [("5h", 300), ("weekly", 10_080)] {
            let Some(bucket) = buckets.iter().find(|bucket| bucket["window"] == period) else {
                continue;
            };
            if bucket["disabled"] == true {
                continue;
            }
            // Like the local proto3 summary, a missing fraction means nothing
            // remains; a present but malformed one is still an invalid report.
            let remaining = match bucket
                .get("remaining_fraction")
                .or_else(|| bucket.get("remainingFraction"))
            {
                None | Some(Value::Null) => 0.0,
                Some(value) => value
                    .as_f64()
                    .filter(|fraction| (0. ..=1.).contains(fraction))
                    .ok_or_else(|| FetchError::failed(INVALID))?,
            };
            windows.push(Window {
                used_percent: (1. - remaining) * 100.,
                group: Some(name.into()),
                minutes,
                resets_at: timestamp(&bucket["reset_time"]),
            });
        }
    }
    if windows.is_empty() {
        return Err(FetchError::unavailable(EMPTY));
    }
    Ok(Snapshot {
        windows,
        updated_at: now_ms(),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_both_groups_in_window_order_and_skips_disabled_quota() {
        let report = json!({
            "status": "SUCCESS", "num_turns": 0, "command": {"name": "usage", "data": {"groups": [
                {"name": "Gemini Models", "buckets": [
                    {"window": "weekly", "remaining_fraction": 0.25},
                    {"window": "5h", "remaining_fraction": 0.75, "reset_time": "2026-12-12T17:54:56Z"}
                ]},
                {"name": "Claude and GPT models", "buckets": [
                    {"window": "weekly", "remaining_fraction": 0.0},
                    {"window": "5h", "remaining_fraction": 0.0, "disabled": true}
                ]}
            ]}}
        });
        let snapshot = parse(true, &report.to_string(), "").unwrap();
        assert_eq!(snapshot.windows.len(), 3);
        assert_eq!(snapshot.windows[0].group.as_deref(), Some("Gemini Models"));
        assert_eq!(snapshot.windows[0].minutes, 300);
        assert_eq!(snapshot.windows[0].used_percent, 25.);
        assert_eq!(snapshot.windows[0].resets_at, Some(1_797_098_096_000));
        assert_eq!(snapshot.windows[1].minutes, 10_080);
        assert_eq!(snapshot.windows[1].used_percent, 75.);
        assert_eq!(
            snapshot.windows[2].group.as_deref(),
            Some("Claude and GPT models")
        );
        assert_eq!(snapshot.windows[2].used_percent, 100.);
    }

    #[test]
    fn parses_local_language_server_summary_with_proto3_omitted_zero() {
        let payload = json!({
            "response": {
                "groups": [
                    {
                        "name": "Gemini Models",
                        "buckets": [
                            {"bucketId": "gemini-weekly", "remainingFraction": 0.9, "resetTime": "2026-12-19T21:57:33Z"},
                            {"bucketId": "gemini-5h", "remainingFraction": 0.6, "resetTime": "2026-12-13T03:54:56Z"}
                        ]
                    },
                    {
                        "displayName": "Claude and GPT models",
                        "buckets": [
                            {"bucketId": "3p-weekly", "resetTime": "2026-12-15T08:20:38Z"},
                            {"bucketId": "3p-5h", "disabled": true}
                        ]
                    }
                ]
            }
        });
        let snapshot = parse_local_summary(&payload).unwrap();
        assert_eq!(snapshot.windows.len(), 3);
        assert_eq!(snapshot.windows[0].group.as_deref(), Some("Gemini Models"));
        assert_eq!(snapshot.windows[0].minutes, 300);
        assert!((snapshot.windows[0].used_percent - 40.).abs() < 1e-6);
        assert_eq!(snapshot.windows[1].minutes, 10_080);
        assert!((snapshot.windows[1].used_percent - 10.).abs() < 1e-6);
        assert_eq!(
            snapshot.windows[2].group.as_deref(),
            Some("Claude and GPT models")
        );
        assert_eq!(snapshot.windows[2].minutes, 10_080);
        assert_eq!(snapshot.windows[2].used_percent, 100.);
    }

    #[test]
    fn never_probes_pi_agy_bridge_port_47400() {
        assert_eq!(
            filter_candidate_ports(vec![47400, 51234, 47400, 0, 51234, 55000]),
            vec![51234, 55000]
        );
        let lsof = "agy 123 user 10u IPv4 0x1 0t0 TCP 127.0.0.1:47400 (LISTEN)\n\
                    agy 123 user 11u IPv4 0x2 0t0 TCP 127.0.0.1:52001 (LISTEN)\n";
        assert_eq!(parse_listening_ports(lsof), vec![52001]);
    }

    #[cfg(unix)]
    #[test]
    fn discovers_hub_files_and_skips_dead_pids_and_bridge_port() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("hub_47400.json"),
            r#"{"pid":10,"csrfToken":"secret-bridge"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("hub_51000.json"),
            r#"{"pid":20,"csrfToken":"dead-token"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("hub_52000.json"),
            r#"{"pid":30,"csrfToken":"live-token"}"#,
        )
        .unwrap();
        let found = hub_candidates_in(dir.path(), |pid| pid == 30 || pid == 10);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].pid, 30);
        assert_eq!(found[0].ext_port, Some(52000));
        assert_eq!(found[0].csrf_token, "live-token");
    }

    #[cfg(unix)]
    #[test]
    fn parses_process_candidates_preferring_ide_over_hub() {
        let pgrep = "\
101 /Users/x/.local/bin/agy --hub --hub-port=53000 --csrf_token=hub-tok\n\
202 /Applications/Antigravity.app/Contents/MacOS/language_server --extension_server_port 54000 --csrf_token ide-tok\n\
303 /Users/x/.local/bin/agy acp\n";
        let found = parse_process_candidates(pgrep, None);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].pid, 202);
        assert!(found[0].ide);
        assert_eq!(found[0].ext_port, Some(54000));
        assert_eq!(found[1].pid, 101);
        assert!(found[1].hub);
    }

    #[test]
    fn rejects_failed_or_non_usage_reports() {
        for report in [
            json!({"status": "FAILURE", "num_turns": 0, "command": {"name": "usage"}}),
            json!({"status": "SUCCESS", "num_turns": 1, "command": {"name": "usage"}}),
            json!({"status": "SUCCESS", "num_turns": 0, "command": {"name": "models"}}),
        ] {
            let error = parse(true, &report.to_string(), "").unwrap_err();
            assert_eq!(error.message, INVALID);
            assert!(!error.unavailable);
        }
        assert_eq!(
            parse(false, "", "network error").unwrap_err().message,
            FAILED
        );
    }

    #[test]
    fn reports_missing_login_without_exposing_cli_output() {
        for (success, out, err) in [
            (false, "", "Authentication required"),
            (true, r#"{"status":"FAILURE","error":"LOGIN_REQUIRED"}"#, ""),
        ] {
            let error = parse(success, out, err).unwrap_err();
            assert_eq!(error.message, LOGIN);
            assert!(error.unavailable);
        }
    }

    #[test]
    fn reports_missing_or_old_cli() {
        assert_eq!(require_cli::<()>(None).unwrap_err().message, MISSING);
        assert_eq!(check_version("1.1.10").unwrap_err().message, OLD);
        assert!(check_version("agy v1.1.11").is_ok());
        assert!(check_version("1.5.30").is_ok());
    }

    #[test]
    fn cli_report_without_remaining_fraction_is_exhausted_like_the_local_summary() {
        let out = r#"{"status":"SUCCESS","num_turns":0,"command":{"name":"usage","data":{"groups":[
            {"name":"Gemini","buckets":[
                {"window":"5h","reset_time":"2026-12-12T17:54:56Z"},
                {"window":"weekly","remaining_fraction":0.5}
            ]}
        ]}}}"#;
        let snapshot = parse(true, out, "").unwrap();
        assert_eq!(snapshot.windows.len(), 2);
        assert_eq!(snapshot.windows[0].minutes, 300);
        assert_eq!(snapshot.windows[0].used_percent, 100.);
        assert_eq!(snapshot.windows[1].used_percent, 50.);
        // Present but malformed is still rejected.
        let bad = out.replace(
            r#""remaining_fraction":0.5"#,
            r#""remaining_fraction":"half""#,
        );
        assert_eq!(parse(true, &bad, "").unwrap_err().message, INVALID);
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_local_discovery_is_not_retried_for_five_minutes() {
        let now = std::time::Instant::now();
        assert!(!discovery_suppressed(None, now));
        assert!(discovery_suppressed(Some(now), now));
        assert!(discovery_suppressed(
            Some(now),
            now + DISCOVERY_MISS_TTL - std::time::Duration::from_secs(1)
        ));
        assert!(!discovery_suppressed(Some(now), now + DISCOVERY_MISS_TTL));
    }
}
