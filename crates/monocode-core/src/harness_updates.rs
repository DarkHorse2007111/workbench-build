//! Launch-only harness update detection. All I/O runs on a worker; installation
//! occurs only when the user chooses Update. Nothing is persisted.
use crate::{
    catalog, cli,
    provider::{self, Kind},
};
use std::{
    cmp::Ordering,
    path::{Component, Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering as AtomicOrdering},
    time::Duration,
};

const UPDATE_MAX_BYTES: usize = 256 * 1024;
const WRAPPER_INSPECT_MAX_BYTES: u64 = 64 * 1024;
const WRAPPER_TARGET_LIMIT: usize = 8;
const WRAPPER_MAX_DEPTH: usize = 2;

static CLAIMED: AtomicBool = AtomicBool::new(false);
pub fn claim_launch_check() -> bool {
    !CLAIMED.swap(true, AtomicOrdering::SeqCst)
}
#[derive(Clone, Debug)]
pub struct Update {
    pub harness: Kind,
    pub installed: String,
    pub latest: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UpdateFeed {
    Npm(&'static str),
    HomebrewCask(&'static str),
}
impl UpdateFeed {
    fn url(self) -> String {
        match self {
            Self::Npm(package) => format!("https://registry.npmjs.org/{package}/latest"),
            Self::HomebrewCask(cask) => format!("https://formulae.brew.sh/api/cask/{cask}.json"),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Npm(_) => "npm registry",
            Self::HomebrewCask(_) => "Homebrew Cask API",
        }
    }
}
fn package(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Claude => Some("@anthropic-ai/claude-code"),
        Kind::Codex => Some("@openai/codex"),
        Kind::OpenCode => Some("opencode-ai"),
        Kind::Pi => Some("@earendil-works/pi-coding-agent"),
        _ => None,
    }
}
fn homebrew_cask(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Codex => Some("codex"),
        _ => None,
    }
}
fn path_in_caskroom(path: &Path, cask: &str) -> bool {
    let mut prev_caskroom = false;
    for component in path.components() {
        let Component::Normal(name) = component else {
            prev_caskroom = false;
            continue;
        };
        let name = name.to_string_lossy();
        if prev_caskroom && name.eq_ignore_ascii_case(cask) {
            return true;
        }
        prev_caskroom = name.eq_ignore_ascii_case("Caskroom");
    }
    false
}
fn canonical_in_caskroom(path: &Path, cask: &str) -> bool {
    std::fs::canonicalize(path)
        .map(|resolved| path_in_caskroom(&resolved, cask))
        .unwrap_or(false)
}
fn resolves_to_caskroom(path: &Path, cask: &str) -> bool {
    path_in_caskroom(path, cask) || canonical_in_caskroom(path, cask)
}
fn strip_script_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    for (idx, &byte) in bytes.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if byte == b'\\' && quote != Some(b'\'') {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if byte == q {
                quote = None;
            }
            continue;
        }
        match byte {
            b'\'' | b'"' => quote = Some(byte),
            b'#' if idx == 0 || bytes[idx - 1].is_ascii_whitespace() => {
                return &line[..idx];
            }
            _ => {}
        }
    }
    line
}
fn push_wrapper_target(targets: &mut Vec<PathBuf>, candidate: PathBuf) {
    if targets.len() < WRAPPER_TARGET_LIMIT && !targets.contains(&candidate) {
        targets.push(candidate);
    }
}
fn quoted_wrapper_targets(line: &str, binary_name: &str, targets: &mut Vec<PathBuf>) {
    let suffix = format!("/{binary_name}");
    let bytes = line.as_bytes();
    let mut idx = 0;
    while idx < bytes.len() && targets.len() < WRAPPER_TARGET_LIMIT {
        let quote = bytes[idx];
        if quote != b'"' && quote != b'\'' {
            idx += 1;
            continue;
        }
        let start = idx + 1;
        idx = start;
        let mut escaped = false;
        while idx < bytes.len() {
            let b = bytes[idx];
            if escaped {
                escaped = false;
                idx += 1;
                continue;
            }
            if b == b'\\' && quote == b'"' {
                escaped = true;
                idx += 1;
                continue;
            }
            if b == quote {
                let inner = &line[start..idx];
                if inner.starts_with('/')
                    && inner.len() > suffix.len()
                    && inner.ends_with(&suffix)
                    && !inner.contains("://")
                    && !inner.starts_with("//")
                {
                    push_wrapper_target(targets, PathBuf::from(inner));
                }
                idx += 1;
                break;
            }
            idx += 1;
        }
    }
}
fn wrapper_targets(script: &str, binary_name: &str) -> Vec<PathBuf> {
    let Ok(pattern) = regex::Regex::new(&format!(
        r"(?:^|[^A-Za-z0-9._@+\-:/])((?:/[A-Za-z0-9._@+\-]+)+/{})(?:$|[^A-Za-z0-9._@+\-])",
        regex::escape(binary_name)
    )) else {
        return Vec::new();
    };
    let mut targets = Vec::new();
    for raw_line in script.lines() {
        let line = strip_script_comment(raw_line);
        if line.trim().is_empty() {
            continue;
        }
        quoted_wrapper_targets(line, binary_name, &mut targets);
        if targets.len() >= WRAPPER_TARGET_LIMIT {
            break;
        }
        for captures in pattern.captures_iter(line) {
            let Some(matched) = captures.get(1) else {
                continue;
            };
            push_wrapper_target(&mut targets, PathBuf::from(matched.as_str()));
            if targets.len() >= WRAPPER_TARGET_LIMIT {
                break;
            }
        }
        if targets.len() >= WRAPPER_TARGET_LIMIT {
            break;
        }
    }
    targets
}
fn wrapper_resolves_to_caskroom(
    binary: &Path,
    binary_name: &str,
    cask: &str,
    depth: usize,
    visited: &mut std::collections::HashSet<PathBuf>,
) -> bool {
    if depth >= WRAPPER_MAX_DEPTH {
        return false;
    }
    let Ok(meta) = std::fs::metadata(binary) else {
        return false;
    };
    if !meta.is_file() || meta.len() > WRAPPER_INSPECT_MAX_BYTES {
        return false;
    }
    let Ok(bytes) = std::fs::read(binary) else {
        return false;
    };
    if !bytes.starts_with(b"#!") {
        return false;
    }
    let script = String::from_utf8_lossy(&bytes);
    for target in wrapper_targets(&script, binary_name) {
        let Ok(resolved) = std::fs::canonicalize(&target) else {
            continue;
        };
        if path_in_caskroom(&resolved, cask) {
            return true;
        }
        if visited.insert(resolved.clone())
            && wrapper_resolves_to_caskroom(&resolved, binary_name, cask, depth + 1, visited)
        {
            return true;
        }
    }
    false
}
fn is_homebrew_cask_install(kind: Kind, binary: &Path) -> Option<&'static str> {
    let cask = homebrew_cask(kind)?;
    if resolves_to_caskroom(binary, cask) {
        return Some(cask);
    }
    // Wrapper scripts (e.g. ~/.local/bin/codex delegating to /opt/homebrew/bin/codex)
    // still self-update via the wrapped Homebrew cask rather than npm.
    let mut visited = std::collections::HashSet::new();
    if let Ok(self_canonical) = std::fs::canonicalize(binary) {
        visited.insert(self_canonical);
    }
    wrapper_resolves_to_caskroom(binary, kind.binary_name(), cask, 0, &mut visited)
        .then_some(cask)
}
fn feed_for(kind: Kind, binary: Option<&Path>) -> Option<UpdateFeed> {
    if let Some(cask) = binary.and_then(|path| is_homebrew_cask_install(kind, path)) {
        return Some(UpdateFeed::HomebrewCask(cask));
    }
    package(kind).map(UpdateFeed::Npm)
}
pub fn parse_version(text: &str) -> Option<String> {
    regex::Regex::new(r"\d+\.\d+\.\d+")
        .ok()?
        .find(text)
        .map(|m| m.as_str().to_owned())
}
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let parts = |s: &str| {
        s.split('.')
            .map(|n| n.parse::<u64>().unwrap_or(0))
            .take(3)
            .collect::<Vec<_>>()
    };
    parts(a).cmp(&parts(b))
}
fn cwd() -> PathBuf {
    crate::accounts::home().unwrap_or_else(|| PathBuf::from("/"))
}
fn installed_at(path: &Path) -> Result<String, String> {
    let output = cli::output(path, &["--version".into()], &cwd(), Duration::from_secs(10))?;
    parse_version(&output).ok_or_else(|| "CLI returned no version".to_owned())
}
fn parse_latest_version(body: &serde_json::Value, feed: UpdateFeed) -> Result<String, String> {
    parse_version(body["version"].as_str().unwrap_or(""))
        .ok_or_else(|| format!("{} returned no version", feed.label()))
}
fn latest_version_for(kind: Kind, binary: Option<&Path>) -> Result<String, String> {
    let feed = feed_for(kind, binary).ok_or("No update feed for harness")?;
    let text = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .build()
        .get(&feed.url())
        .set("User-Agent", "MonoCode")
        .set("Accept", "application/json")
        .call()
        .map_err(|e| e.to_string())?
        .into_string()
        .map_err(|e| e.to_string())?;
    let body: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    parse_latest_version(&body, feed)
}
pub fn latest_version(kind: Kind) -> Result<String, String> {
    latest_version_for(kind, provider::resolve(kind).as_deref())
}
/// Hidden and unresolved providers are excluded; failures are deliberately silent.
pub fn find_updates(hidden: &[String]) -> Vec<Update> {
    std::thread::scope(|scope| {
        let jobs = Kind::ALL
            .into_iter()
            .filter(|k| {
                (package(*k).is_some() || homebrew_cask(*k).is_some())
                    && !hidden.iter().any(|id| id == k.id())
            })
            .map(|harness| {
                scope.spawn(move || {
                    let path = provider::resolve(harness)?;
                    let installed = installed_at(&path).ok()?;
                    let latest = latest_version_for(harness, Some(&path)).ok()?;
                    (compare_versions(&latest, &installed).is_gt()).then_some(Update {
                        harness,
                        installed,
                        latest,
                    })
                })
            })
            .collect::<Vec<_>>();
        jobs.into_iter()
            .filter_map(|job| job.join().ok().flatten())
            .collect()
    })
}
fn build_update_command(
    path: &Path,
    args: &[&str],
    cwd: &Path,
    feed: Option<UpdateFeed>,
) -> Command {
    let mut command = Command::new(path);
    crate::scm::shell::apply_gui_env(&mut command);
    command.args(args).current_dir(cwd);
    if matches!(feed, Some(UpdateFeed::HomebrewCask(_))) {
        // Ensure `brew upgrade --cask` refreshes its local API cache instead of
        // exiting 0 with "already installed" against a stale cache.
        command.env_remove("HOMEBREW_NO_AUTO_UPDATE");
        command.env("HOMEBREW_API_AUTO_UPDATE_SECS", "0");
    }
    command
}
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\x1b' {
            out.push(ch);
            continue;
        }
        match chars.peek().copied() {
            Some('[') => {
                chars.next();
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            Some(']') => {
                chars.next();
                while let Some(next) = chars.next() {
                    if next == '\x07' {
                        break;
                    }
                    if next == '\x1b' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}
fn update_failure_reason(stdout: &str, stderr: &str) -> String {
    [stderr, stdout]
        .into_iter()
        .find_map(|stream| {
            let clean = strip_ansi(stream);
            clean
                .split(['\n', '\r'])
                .map(str::trim)
                .rfind(|l| !l.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "Update failed".to_owned())
}
fn verify_updated_version(
    installed_after: &str,
    expected_latest: &str,
    feed: Option<UpdateFeed>,
    updater_output: &str,
) -> Result<(), String> {
    if compare_versions(installed_after, expected_latest).is_lt() {
        if matches!(feed, Some(UpdateFeed::HomebrewCask(_))) {
            let clean = strip_ansi(updater_output).to_ascii_lowercase();
            if clean.contains("not upgrading")
                || clean.contains("already installed")
                || clean.contains("already up-to-date")
            {
                return Err(format!(
                    "Still on {installed_after} after updating (local Homebrew Cask index does not have {expected_latest} yet)."
                ));
            }
        }
        return Err(format!("Still on {installed_after} after updating."));
    }
    Ok(())
}
/// Use exactly the resolved CLI's own updater, then verify its actual version
/// and refresh models before reporting success (exit status alone is insufficient).
pub fn run_update(update: &Update) -> Result<String, String> {
    let args: &[&str] = match update.harness {
        Kind::Claude | Kind::Codex => &["update"],
        Kind::OpenCode => &["upgrade"],
        Kind::Pi => &["update", "--self"],
        _ => return Err("No updater for harness".into()),
    };
    let path = provider::resolve(update.harness).ok_or("CLI could not be resolved")?;
    let feed = feed_for(update.harness, Some(&path));
    let command = build_update_command(&path, args, &cwd(), feed);
    let (status, out, err) =
        cli::command_output_tail(command, Duration::from_secs(300), UPDATE_MAX_BYTES)?;
    if !status.success() {
        return Err(update_failure_reason(&out, &err));
    }
    let version = installed_at(&path).unwrap_or_else(|_| update.installed.clone());
    let combined = format!("{err}\n{out}");
    verify_updated_version(&version, &update.latest, feed, &combined)?;
    catalog::invalidate_all(update.harness);
    // Claude reloads its catalog lazily for the account in use. Probing the
    // default account here would start a cold CLI on an account that may not
    // be in use, and that start may refresh (and rotate) its OAuth token.
    if update.harness != Kind::Claude {
        catalog::models(update.harness)?;
    }
    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::ffi::OsStr;

    #[cfg(unix)]
    #[test]
    fn codex_caskroom_symlink_uses_homebrew_cask_feed() {
        let dir = tempfile::tempdir().unwrap();
        let cask_bin = dir
            .path()
            .join("Caskroom")
            .join("codex")
            .join("0.177.4")
            .join("bin")
            .join("codex");
        std::fs::create_dir_all(cask_bin.parent().unwrap()).unwrap();
        std::fs::write(&cask_bin, b"\x7fELF").unwrap();

        let brew_bin = dir.path().join("bin").join("codex");
        std::fs::create_dir_all(brew_bin.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&cask_bin, &brew_bin).unwrap();

        let feed = feed_for(Kind::Codex, Some(&brew_bin));
        assert_eq!(feed, Some(UpdateFeed::HomebrewCask("codex")));
        assert_eq!(
            feed.unwrap().url(),
            "https://formulae.brew.sh/api/cask/codex.json"
        );
    }

    #[cfg(unix)]
    #[test]
    fn codex_wrapper_targeting_homebrew_symlink_uses_homebrew_cask_feed() {
        let dir = tempfile::tempdir().unwrap();
        let cask_bin = dir
            .path()
            .join("Caskroom")
            .join("codex")
            .join("0.177.4")
            .join("bin")
            .join("codex");
        std::fs::create_dir_all(cask_bin.parent().unwrap()).unwrap();
        std::fs::write(&cask_bin, b"\x7fELF").unwrap();

        let brew_bin = dir.path().join("homebrew").join("bin").join("codex");
        std::fs::create_dir_all(brew_bin.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&cask_bin, &brew_bin).unwrap();

        let wrapper = dir.path().join("local").join("bin").join("codex");
        std::fs::create_dir_all(wrapper.parent().unwrap()).unwrap();
        std::fs::write(
            &wrapper,
            format!(
                "#!/usr/bin/python3\nREAL_CODEX = \"{}\"\n",
                brew_bin.display()
            ),
        )
        .unwrap();

        assert_eq!(
            feed_for(Kind::Codex, Some(&wrapper)),
            Some(UpdateFeed::HomebrewCask("codex"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn codex_non_homebrew_install_uses_npm_feed() {
        let dir = tempfile::tempdir().unwrap();
        let npm_bin = dir
            .path()
            .join("lib")
            .join("node_modules")
            .join("@openai")
            .join("codex")
            .join("bin")
            .join("codex.js");
        std::fs::create_dir_all(npm_bin.parent().unwrap()).unwrap();
        std::fs::write(&npm_bin, "#!/usr/bin/env node\nconsole.log('codex')\n").unwrap();

        let wrapper = dir.path().join("local").join("bin").join("codex");
        std::fs::create_dir_all(wrapper.parent().unwrap()).unwrap();
        std::fs::write(
            &wrapper,
            format!(
                "#!/bin/sh\n# /opt/homebrew/bin/codex-other\nexec \"{}\" \"$@\"\n",
                npm_bin.display()
            ),
        )
        .unwrap();

        assert_eq!(
            feed_for(Kind::Codex, Some(&npm_bin)),
            Some(UpdateFeed::Npm("@openai/codex"))
        );
        assert_eq!(
            feed_for(Kind::Codex, Some(&wrapper)),
            Some(UpdateFeed::Npm("@openai/codex"))
        );
    }

    #[test]
    fn homebrew_cask_update_command_forces_fresh_api_cache() {
        let brew_cmd = build_update_command(
            Path::new("/opt/homebrew/bin/codex"),
            &["update"],
            Path::new("/"),
            Some(UpdateFeed::HomebrewCask("codex")),
        );
        assert!(brew_cmd
            .get_envs()
            .any(|(k, v)| k == "HOMEBREW_API_AUTO_UPDATE_SECS" && v == Some(OsStr::new("0"))));
        assert!(brew_cmd
            .get_envs()
            .any(|(k, v)| k == "HOMEBREW_NO_AUTO_UPDATE" && v.is_none()));

        let npm_cmd = build_update_command(
            Path::new("/usr/local/bin/codex"),
            &["update"],
            Path::new("/"),
            Some(UpdateFeed::Npm("@openai/codex")),
        );
        assert!(!npm_cmd
            .get_envs()
            .any(|(k, _)| k == "HOMEBREW_API_AUTO_UPDATE_SECS"));
    }

    #[test]
    fn parses_version_from_homebrew_cask_and_npm_payloads() {
        assert_eq!(
            parse_latest_version(
                &json!({ "token": "codex", "version": "0.178.0" }),
                UpdateFeed::HomebrewCask("codex")
            )
            .unwrap(),
            "0.178.0"
        );
        assert_eq!(
            parse_latest_version(
                &json!({ "name": "@openai/codex", "version": "0.178.0" }),
                UpdateFeed::Npm("@openai/codex")
            )
            .unwrap(),
            "0.178.0"
        );
        assert!(
            parse_latest_version(&json!({}), UpdateFeed::HomebrewCask("codex"))
                .unwrap_err()
                .contains("Homebrew Cask API")
        );
    }

    #[cfg(unix)]
    #[test]
    fn codex_wrapper_ignores_comments_urls_and_nonexistent_cask_paths() {
        let dir = tempfile::tempdir().unwrap();
        let cask_bin = dir
            .path()
            .join("Caskroom")
            .join("codex")
            .join("0.178.0")
            .join("bin")
            .join("codex");
        std::fs::create_dir_all(cask_bin.parent().unwrap()).unwrap();
        std::fs::write(&cask_bin, b"\x7fELF").unwrap();

        let brew_bin = dir.path().join("homebrew").join("bin").join("codex");
        std::fs::create_dir_all(brew_bin.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&cask_bin, &brew_bin).unwrap();

        let npm_bin = dir
            .path()
            .join("lib")
            .join("node_modules")
            .join("@openai")
            .join("codex")
            .join("bin")
            .join("codex.js");
        std::fs::create_dir_all(npm_bin.parent().unwrap()).unwrap();
        std::fs::write(&npm_bin, "#!/usr/bin/env node\nconsole.log('codex')\n").unwrap();

        let wrapper = dir.path().join("local").join("bin").join("codex");
        std::fs::create_dir_all(wrapper.parent().unwrap()).unwrap();
        std::fs::write(
            &wrapper,
            format!(
                "#!/bin/sh\n# Replaces {}\nDOC=\"https://example.com/Caskroom/codex\"\nMISSING=\"/nonexistent/Caskroom/codex/0.178.0/bin/codex\"\nexec \"{}\" \"$@\" # fallback {}\n",
                brew_bin.display(),
                npm_bin.display(),
                brew_bin.display()
            ),
        )
        .unwrap();

        assert_eq!(
            feed_for(Kind::Codex, Some(&wrapper)),
            Some(UpdateFeed::Npm("@openai/codex"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn codex_chained_and_spaced_wrapper_resolves_homebrew_and_breaks_cycles() {
        let dir = tempfile::tempdir().unwrap();
        let cask_bin = dir
            .path()
            .join("Caskroom")
            .join("codex")
            .join("0.178.0")
            .join("bin")
            .join("codex");
        std::fs::create_dir_all(cask_bin.parent().unwrap()).unwrap();
        std::fs::write(&cask_bin, b"\x7fELF").unwrap();

        let brew_bin = dir.path().join("homebrew").join("bin").join("codex");
        std::fs::create_dir_all(brew_bin.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&cask_bin, &brew_bin).unwrap();

        let inner = dir.path().join("my wrappers").join("codex");
        std::fs::create_dir_all(inner.parent().unwrap()).unwrap();
        std::fs::write(
            &inner,
            format!("#!/bin/sh\nexec \"{}\" \"$@\"\n", brew_bin.display()),
        )
        .unwrap();

        let outer = dir.path().join("local").join("bin").join("codex");
        std::fs::create_dir_all(outer.parent().unwrap()).unwrap();
        std::fs::write(
            &outer,
            format!("#!/bin/sh\nexec \"{}\" \"$@\"\n", inner.display()),
        )
        .unwrap();

        assert_eq!(
            feed_for(Kind::Codex, Some(&outer)),
            Some(UpdateFeed::HomebrewCask("codex"))
        );

        let cycle_a = dir.path().join("cycle-a").join("codex");
        let cycle_b = dir.path().join("cycle-b").join("codex");
        std::fs::create_dir_all(cycle_a.parent().unwrap()).unwrap();
        std::fs::create_dir_all(cycle_b.parent().unwrap()).unwrap();
        std::fs::write(
            &cycle_a,
            format!("#!/bin/sh\nexec \"{}\" \"$@\"\n", cycle_b.display()),
        )
        .unwrap();
        std::fs::write(
            &cycle_b,
            format!("#!/bin/sh\nexec \"{}\" \"$@\"\n", cycle_a.display()),
        )
        .unwrap();
        assert_eq!(
            feed_for(Kind::Codex, Some(&cycle_a)),
            Some(UpdateFeed::Npm("@openai/codex"))
        );
    }

    #[test]
    fn update_failure_reason_strips_ansi_and_progress_carriage_returns() {
        assert_eq!(
            update_failure_reason(
                "stdout fallback",
                "\x1b[31mError:\x1b[0m download failed\n\x1b[0m"
            ),
            "Error: download failed"
        );
        assert_eq!(
            update_failure_reason("stdout error\n", "\x1b[0m  \n"),
            "stdout error"
        );
        assert_eq!(
            update_failure_reason("", "#### 100.0%\rError: checksum mismatch\r"),
            "Error: checksum mismatch"
        );
        assert_eq!(update_failure_reason("", ""), "Update failed");
    }

    #[test]
    fn verify_updated_version_surfaces_homebrew_lag_and_accepts_upgrade() {
        let lag = verify_updated_version(
            "0.177.4",
            "0.178.0",
            Some(UpdateFeed::HomebrewCask("codex")),
            "\x1b[33mWarning:\x1b[0m Not upgrading codex, the latest version is already installed",
        )
        .unwrap_err();
        assert_eq!(
            lag,
            "Still on 0.177.4 after updating (local Homebrew Cask index does not have 0.178.0 yet)."
        );

        let generic = verify_updated_version(
            "0.177.4",
            "0.178.0",
            Some(UpdateFeed::Npm("@openai/codex")),
            "",
        )
        .unwrap_err();
        assert_eq!(generic, "Still on 0.177.4 after updating.");

        assert!(verify_updated_version(
            "0.178.0",
            "0.178.0",
            Some(UpdateFeed::HomebrewCask("codex")),
            ""
        )
        .is_ok());
    }
}
