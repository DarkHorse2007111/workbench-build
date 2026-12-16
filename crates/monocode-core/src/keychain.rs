//! Reads other CLIs' Keychain items without ever showing an access prompt.
//!
//! An item's access list decides who may read it silently. Two kinds of
//! items, so two read paths:
//!
//! * Claude Code creates and rewrites `Claude Code-credentials` through
//!   `/usr/bin/security add-generic-password -U` on every OAuth refresh. Each
//!   rewrite resets the item's access list to `security` plus the
//!   `apple-tool:` partition, dropping any "Always Allow" granted to this app
//!   (which, being self-signed, is trusted only per build `cdhash` anyway).
//!   An in-process read therefore prompted again after every token refresh.
//!   The item always trusts `security`, so [`security_tool_password`] reads
//!   it the same way the CLI itself does: no prompt, and no access that the
//!   item did not already grant.
//! * Items another app writes in-process (Codex's `Codex Auth`) trust that
//!   app only. [`generic_password`] reads them in-process with Keychain user
//!   interaction disabled: an untrusted read fails quietly and the caller
//!   falls back, instead of asking the user.
//!
//! A secret is returned to the caller only; it is never logged, and an error
//! never carries it.
use std::collections::HashSet;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

/// How long a caller waits for a read.
pub(crate) const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// Always the system tool: a `security` earlier on PATH must not be run.
const SECURITY_TOOL: &str = "/usr/bin/security";

/// Credentials are a few KB; anything far larger is not a credential.
const MAX_SECRET_BYTES: u64 = 1024 * 1024;

/// Services whose in-process read has not returned yet.
static IN_FLIGHT: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// The generic password stored under `service`, read in-process without any
/// access prompt. None when there is no such item, it is not UTF-8, this app
/// is not already trusted by the item, or the read timed out.
pub(crate) fn generic_password(service: &str) -> Option<String> {
    let query = service.to_owned();
    bounded(&IN_FLIGHT, service, READ_TIMEOUT, move || {
        copy_generic_password(&query)
    })
    .flatten()
}

fn copy_generic_password(service: &str) -> Option<String> {
    use security_framework::item::{ItemClass, ItemSearchOptions, Limit, SearchResult};
    use security_framework::os::macos::keychain::SecKeychain;
    // Process-wide while held: a read that would need the user's consent
    // returns errSecInteractionNotAllowed instead of opening a dialog.
    let _no_prompt = SecKeychain::disable_user_interaction().ok()?;
    let results = ItemSearchOptions::new()
        .class(ItemClass::generic_password())
        .service(service)
        .load_data(true)
        .skip_authenticated_items(true)
        .limit(Limit::Max(1))
        .search()
        .ok()?;
    results.into_iter().find_map(|result| match result {
        SearchResult::Data(bytes) => String::from_utf8(bytes).ok(),
        _ => None,
    })
}

/// The generic password stored under `service`, read through
/// `/usr/bin/security` like the CLI that wrote it. Only for items that CLI
/// creates with `security`, whose access list always trusts it, so the read
/// never prompts. None when there is no such item, the tool failed, or it
/// did not answer within [`READ_TIMEOUT`].
pub(crate) fn security_tool_password(service: &str) -> Option<String> {
    let mut command = Command::new(SECURITY_TOOL);
    command
        .args(["find-generic-password", "-s", service, "-w"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let output = run_bounded(&mut command, READ_TIMEOUT)?;
    decode_secret(&output)
}

/// Runs `command` and returns its stdout when it exits successfully within
/// `timeout`; otherwise kills it and returns None. stdout is drained on its
/// own thread so a large answer cannot stall the child on a full pipe.
fn run_bounded(command: &mut Command, timeout: Duration) -> Option<Vec<u8>> {
    crate::process::isolate(command);
    let mut child = command.spawn().ok()?;
    let _registration = crate::process::register(child.id());
    let Some(stdout) = child.stdout.take() else {
        crate::process::terminate(&mut child);
        return None;
    };
    let (tx, rx) = mpsc::sync_channel(1);
    let reader = std::thread::Builder::new()
        .name("keychain-read".into())
        .spawn(move || {
            let mut bytes = Vec::new();
            let read = stdout
                .take(MAX_SECRET_BYTES + 1)
                .read_to_end(&mut bytes)
                .is_ok();
            let _ = tx.send((read && bytes.len() as u64 <= MAX_SECRET_BYTES).then_some(bytes));
        });
    if reader.is_err() {
        crate::process::terminate(&mut child);
        return None;
    }
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => break None,
        }
    };
    let Some(status) = status else {
        crate::process::terminate(&mut child);
        return None;
    };
    let remaining = deadline.saturating_duration_since(Instant::now());
    let output = rx
        .recv_timeout(remaining.max(Duration::from_millis(200)))
        .ok()
        .flatten();
    status.success().then_some(output).flatten()
}

/// `security -w` prints the secret as text, or as bare hex when the stored
/// bytes are not printable (a newline inside, for example).
fn decode_secret(output: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(output).ok()?;
    let text = text.strip_suffix('\n').unwrap_or(text);
    if text.is_empty() {
        return Some(String::new());
    }
    if text.len() % 2 == 0 && text.bytes().all(|b| b.is_ascii_hexdigit()) {
        let bytes: Option<Vec<u8>> = (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
            .collect();
        if let Some(decoded) = bytes.and_then(|bytes| String::from_utf8(bytes).ok()) {
            let trimmed = decoded.trim_start();
            if trimmed.starts_with('{') || trimmed.starts_with('[') {
                return Some(decoded);
            }
        }
    }
    Some(text.to_owned())
}

/// Runs `read` on its own thread and waits at most `timeout` for it. A read
/// still running from an earlier call is not started again, so stuck reads
/// never pile up; the next call after it finishes reads afresh. None means
/// timed out or already in flight.
fn bounded<T: Send + 'static>(
    in_flight: &'static Mutex<Option<HashSet<String>>>,
    key: &str,
    timeout: Duration,
    read: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    {
        let mut guard = in_flight.lock().ok()?;
        if !guard
            .get_or_insert_with(HashSet::new)
            .insert(key.to_owned())
        {
            return None;
        }
    }
    let (tx, rx) = mpsc::sync_channel(1);
    let owned = key.to_owned();
    let spawned = std::thread::Builder::new()
        .name("keychain-read".into())
        .spawn(move || {
            let value = read();
            if let Ok(mut guard) = in_flight.lock() {
                if let Some(set) = guard.as_mut() {
                    set.remove(&owned);
                }
            }
            let _ = tx.send(value);
        });
    if spawned.is_err() {
        if let Ok(mut guard) = in_flight.lock() {
            if let Some(set) = guard.as_mut() {
                set.remove(key);
            }
        }
        return None;
    }
    rx.recv_timeout(timeout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier};

    #[test]
    fn a_read_that_answers_in_time_is_returned() {
        static SLOTS: Mutex<Option<HashSet<String>>> = Mutex::new(None);
        assert_eq!(
            bounded(&SLOTS, "svc", Duration::from_secs(5), || 7),
            Some(7)
        );
        // Finished reads leave no slot behind.
        assert_eq!(
            bounded(&SLOTS, "svc", Duration::from_secs(5), || 8),
            Some(8)
        );
    }

    #[test]
    fn a_blocked_read_times_out_and_is_not_started_twice() {
        static SLOTS: Mutex<Option<HashSet<String>>> = Mutex::new(None);
        let release = Arc::new(Barrier::new(2));
        let runs = Arc::new(AtomicUsize::new(0));
        let started = Instant::now();
        let blocked = {
            let (release, runs) = (release.clone(), runs.clone());
            bounded(&SLOTS, "svc", Duration::from_millis(50), move || {
                runs.fetch_add(1, Ordering::SeqCst);
                release.wait();
                1
            })
        };
        assert_eq!(blocked, None, "the caller is not held past the timeout");
        assert!(started.elapsed() < Duration::from_secs(5));
        // While the first read is still running, a second never starts.
        let again = {
            let runs = runs.clone();
            bounded(&SLOTS, "svc", Duration::from_secs(5), move || {
                runs.fetch_add(1, Ordering::SeqCst);
                2
            })
        };
        assert_eq!(again, None);
        // Another service is independent.
        assert_eq!(
            bounded(&SLOTS, "other", Duration::from_secs(5), || 3),
            Some(3)
        );
        release.wait();
        let deadline = Instant::now() + Duration::from_secs(5);
        while SLOTS.lock().unwrap().as_ref().unwrap().contains("svc") {
            assert!(Instant::now() < deadline, "the slot is released");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert_eq!(
            bounded(&SLOTS, "svc", Duration::from_secs(5), || 4),
            Some(4)
        );
    }

    fn missing_service() -> String {
        format!(
            "dev.usemono.gpui.test-missing-{}-{}",
            std::process::id(),
            crate::time::now_ms()
        )
    }

    /// Exercises the real `SecItemCopyMatching` path with a service no app
    /// stores, so no secret is ever read and no access prompt can appear.
    #[test]
    fn a_missing_item_reads_as_none_in_process() {
        assert_eq!(generic_password(&missing_service()), None);
        // The no-prompt lock is released again after the read.
        use security_framework::os::macos::keychain::SecKeychain;
        assert!(SecKeychain::user_interaction_allowed().unwrap());
    }

    /// Manual check against the real Keychain: an item created by
    /// `/usr/bin/security` (the way Claude Code stores its login) is read
    /// through the tool without a prompt, while the in-process read, which
    /// this test binary is not trusted for, fails quietly instead of asking.
    /// Run with `cargo test keychain::tests::untrusted -- --ignored`.
    #[test]
    #[ignore = "writes a throwaway item to the login Keychain"]
    fn untrusted_items_never_prompt() {
        let service = format!("dev.usemono.gpui.test-noprompt-{}", std::process::id());
        let security = |args: &[&str]| {
            Command::new(SECURITY_TOOL)
                .args(args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .unwrap()
        };
        assert!(security(&[
            "add-generic-password",
            "-U",
            "-a",
            "test",
            "-s",
            &service,
            "-w",
            "{\"k\":1}"
        ])
        .success());
        let started = Instant::now();
        let in_process = generic_password(&service);
        let elapsed = started.elapsed();
        let through_tool = security_tool_password(&service);
        security(&["delete-generic-password", "-s", &service]);
        assert_eq!(in_process, None);
        assert!(elapsed < Duration::from_secs(2), "no prompt was waited on");
        assert_eq!(through_tool.as_deref(), Some("{\"k\":1}"));
    }

    #[test]
    fn a_missing_item_reads_as_none_through_the_security_tool() {
        assert_eq!(security_tool_password(&missing_service()), None);
    }

    #[test]
    fn a_hung_tool_is_killed_at_the_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("child.pid");
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", "echo $$ > \"$1\"; exec /bin/sleep 30", "fixture"])
            .arg(&pid_file)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let started = Instant::now();
        assert_eq!(run_bounded(&mut command, Duration::from_millis(500)), None);
        assert!(started.elapsed() < Duration::from_secs(5));
        let pid: libc::pid_t = std::fs::read_to_string(pid_file)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert!(pid > 0);
        // SAFETY: wait only for the fixture child, without requesting a status.
        // 0 means still running, pid means a zombie was left for us to reap.
        let result = unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) };
        let error = std::io::Error::last_os_error();
        assert_eq!(result, -1);
        assert_eq!(error.raw_os_error(), Some(libc::ECHILD));
    }

    #[test]
    fn tool_output_is_returned_whole() {
        let mut command = Command::new("/bin/echo");
        command
            .arg("{\"a\":1}")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let output = run_bounded(&mut command, READ_TIMEOUT).unwrap();
        assert_eq!(decode_secret(&output).as_deref(), Some("{\"a\":1}"));
        let mut failing = Command::new("/usr/bin/false");
        failing.stdout(Stdio::piped());
        assert_eq!(run_bounded(&mut failing, READ_TIMEOUT), None);
    }

    #[test]
    fn hex_printed_secrets_are_decoded() {
        let json = "{\"claudeAiOauth\":{\"accessToken\":\"a\"}}\n";
        let hex: String = json.bytes().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            decode_secret(format!("{hex}\n").as_bytes()).as_deref(),
            Some(json)
        );
        // A plain secret that merely looks like hex is left alone.
        assert_eq!(decode_secret(b"deadbeef\n").as_deref(), Some("deadbeef"));
        assert_eq!(decode_secret(b"\n").as_deref(), Some(""));
    }

    #[test]
    fn each_credential_is_read_the_way_that_never_prompts() {
        let claude = include_str!("usage/claude.rs");
        assert!(
            claude.contains("crate::keychain::security_tool_password("),
            "Claude Code rewrites its item through /usr/bin/security, which resets \
             any trust granted to this app; read it through security too"
        );
        assert!(!claude.contains("crate::keychain::generic_password("));
        let codex = include_str!("usage/codex.rs");
        assert!(codex.contains("crate::keychain::generic_password("));
        assert!(!codex.contains("security_tool_password"));
    }
}
