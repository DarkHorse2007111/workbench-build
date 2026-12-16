//! Bounded CLI invocations for Settings management. Call only from workers.
use crate::provider::Kind;
use std::{
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{OnceLock, RwLock},
    time::{Duration, Instant},
};
fn paths() -> &'static RwLock<HashMap<String, String>> {
    static PATHS: OnceLock<RwLock<HashMap<String, String>>> = OnceLock::new();
    PATHS.get_or_init(Default::default)
}
pub fn initialize(overrides: &HashMap<String, String>) {
    static INIT: OnceLock<()> = OnceLock::new();
    INIT.get_or_init(|| {
        *paths().write().unwrap() = overrides.clone();
    });
}
pub fn configured(kind: Kind) -> Option<PathBuf> {
    paths()
        .read()
        .unwrap()
        .get(kind.id())
        .filter(|p| !p.trim().is_empty())
        .map(PathBuf::from)
}
pub fn output(
    binary: &Path,
    args: &[String],
    cwd: &Path,
    timeout: Duration,
) -> Result<String, String> {
    let mut command = Command::new(binary);
    crate::scm::shell::apply_gui_env(&mut command);
    command.args(args).current_dir(cwd);
    let (status, out, err) = command_output(command, timeout)?;
    if status.success() {
        Ok(out)
    } else {
        Err(format!("{err} {out}").trim().to_owned())
    }
}

pub(crate) fn command_output(
    command: Command,
    timeout: Duration,
) -> Result<(std::process::ExitStatus, String, String), String> {
    command_output_with_stdin(command, None, timeout, 65536)
}

/// How long pipes may stay open after the CLI itself exited. Output written
/// by the CLI is already in the pipe; only a helper that inherited the pipe can
/// hold it open longer.
const PIPE_GRACE: Duration = Duration::from_millis(750);

/// Output captured from one pipe. Keeps the head: a truncated tail would turn
/// valid JSON into a confusing parse error.
#[derive(Default)]
struct Captured {
    bytes: Vec<u8>,
    overflow: bool,
}

fn drain_pipe(
    mut pipe: impl Read + Send + 'static,
    max_bytes: usize,
    keep_tail: bool,
) -> (
    std::sync::Arc<std::sync::Mutex<Captured>>,
    std::sync::mpsc::Receiver<()>,
) {
    let captured = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
    let (done, finished) = std::sync::mpsc::sync_channel(1);
    let sink = captured.clone();
    std::thread::spawn(move || {
        let mut chunk = [0; 8192];
        // Keep draining after the limit so the child never blocks on a full pipe.
        while let Ok(n) = pipe.read(&mut chunk) {
            if n == 0 {
                break;
            }
            let Ok(mut captured) = sink.lock() else {
                break;
            };
            if keep_tail {
                if max_bytes == 0 {
                    captured.overflow = true;
                } else if n >= max_bytes {
                    captured.bytes.clear();
                    captured.bytes.extend_from_slice(&chunk[n - max_bytes..n]);
                    captured.overflow = true;
                } else {
                    let overflow = captured.bytes.len() + n > max_bytes;
                    if overflow {
                        let drop = captured.bytes.len() + n - max_bytes;
                        captured.bytes.drain(..drop);
                        captured.overflow = true;
                    }
                    captured.bytes.extend_from_slice(&chunk[..n]);
                }
            } else {
                let room = max_bytes.saturating_sub(captured.bytes.len());
                captured.bytes.extend_from_slice(&chunk[..n.min(room)]);
                captured.overflow |= n > room;
            }
        }
        let _ = done.send(());
    });
    (captured, finished)
}

fn decode_tail(captured: &Captured) -> String {
    let mut slice = captured.bytes.as_slice();
    if captured.overflow {
        // Drop any partial leading UTF-8 continuation bytes after trimming the head.
        while let Some(&first) = slice.first() {
            if (first & 0b1100_0000) == 0b1000_0000 {
                slice = &slice[1..];
            } else {
                break;
            }
        }
    }
    String::from_utf8_lossy(slice).trim().to_owned()
}

/// Wait until a pipe reader reached EOF, or `until`.
fn pipe_closed(finished: &std::sync::mpsc::Receiver<()>, until: Instant) -> bool {
    match finished.recv_timeout(until.saturating_duration_since(Instant::now())) {
        Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => true,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => false,
    }
}

fn take_captured(captured: &std::sync::Mutex<Captured>) -> Captured {
    captured
        .lock()
        .map(|mut captured| std::mem::take(&mut *captured))
        .unwrap_or_default()
}

/// Upper bound for one `gh`/`git` call made for the Git panel, Inbox or
/// session cards. These can reach the network; a stalled connection must not
/// hold the worker (and the panel's loading state) forever.
pub(crate) const NETWORK_CLI_TIMEOUT: Duration = Duration::from_secs(120);
/// Output cap for those calls: larger output is an error, not unbounded memory.
pub(crate) const NETWORK_CLI_MAX_BYTES: usize = 64 * 1024 * 1024;

/// Whether `error` is the over-limit error of [`command_output_with_stdin`].
pub(crate) fn is_output_overflow(error: &str) -> bool {
    error.starts_with("CLI output exceeded")
}

/// A `gh`/`git` invocation bounded by [`NETWORK_CLI_TIMEOUT`]. Returns the
/// exit status and trimmed stdout/stderr; a timeout stops the whole group.
pub(crate) fn network_output(
    command: Command,
    max_bytes: usize,
) -> Result<(std::process::ExitStatus, String, String), String> {
    command_output_with_stdin(command, None, NETWORK_CLI_TIMEOUT, max_bytes)
}

pub(crate) fn command_output_with_stdin(
    command: Command,
    stdin_data: Option<&[u8]>,
    timeout: Duration,
    max_bytes: usize,
) -> Result<(std::process::ExitStatus, String, String), String> {
    command_output_inner(command, stdin_data, timeout, max_bytes, false)
}

/// Captures the trailing `max_bytes` of stdout/stderr without failing on verbose
/// command output (e.g. package manager self-updaters).
pub(crate) fn command_output_tail(
    command: Command,
    timeout: Duration,
    max_bytes: usize,
) -> Result<(std::process::ExitStatus, String, String), String> {
    command_output_inner(command, None, timeout, max_bytes, true)
}

fn command_output_inner(
    mut command: Command,
    stdin_data: Option<&[u8]>,
    timeout: Duration,
    max_bytes: usize,
    keep_tail: bool,
) -> Result<(std::process::ExitStatus, String, String), String> {
    use std::io::Write;
    command
        .stdin(if stdin_data.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::process::isolate(&mut command);
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let _registration = crate::process::register(child.id());
    if let (Some(bytes), Some(mut stdin)) = (stdin_data, child.stdin.take()) {
        let owned = bytes.to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&owned);
        });
    }
    // Readers report EOF over a channel; this thread never joins them, so a
    // grandchild that inherited a pipe cannot hang the caller.
    let (stdout, stdout_done) = drain_pipe(child.stdout.take().unwrap(), max_bytes, keep_tail);
    let (stderr, stderr_done) = drain_pipe(child.stderr.take().unwrap(), max_bytes, keep_tail);
    let deadline = Instant::now() + timeout;
    let result = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Err(e) => break Err(e.to_string()),
            Ok(None) if Instant::now() >= deadline => break Err("CLI command timed out".into()),
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
        }
    };
    let succeeded = result.as_ref().is_ok_and(|status| status.success());
    if !succeeded {
        // Timed out or failed: stop the whole isolated group.
        crate::process::terminate(&mut child);
    }
    let grace = Instant::now() + PIPE_GRACE;
    let closed = pipe_closed(&stdout_done, grace) && pipe_closed(&stderr_done, grace);
    if !closed && succeeded {
        // A helper that detached properly (closed its stdio) keeps running.
        // One still holding our pipes belongs to this invocation: stop it,
        // then take whatever was captured without waiting on the readers.
        crate::process::terminate(&mut child);
        let grace = Instant::now() + PIPE_GRACE;
        let _ = pipe_closed(&stdout_done, grace) && pipe_closed(&stderr_done, grace);
    }
    let out = take_captured(&stdout);
    let err = take_captured(&stderr);
    let status = result?;
    if keep_tail {
        return Ok((status, decode_tail(&out), decode_tail(&err)));
    }
    if out.overflow {
        return Err(format!(
            "CLI output exceeded the {} KiB limit",
            max_bytes.div_ceil(1024)
        ));
    }
    let mut err_text = String::from_utf8_lossy(&err.bytes).trim().to_owned();
    if err.overflow {
        err_text.push_str(" …[truncated]");
    }
    Ok((
        status,
        String::from_utf8_lossy(&out.bytes).trim().to_owned(),
        err_text,
    ))
}
#[derive(Clone, Debug)]
pub struct Inspection {
    pub path: PathBuf,
    pub version: String,
}
pub fn inspect(kind: Kind, path: Option<&str>) -> Result<Inspection, String> {
    let path = match path.filter(|s| !s.trim().is_empty()) {
        Some(p) => {
            let p = PathBuf::from(p);
            if !p.is_absolute() {
                return Err("Enter an absolute path to the CLI executable.".into());
            }
            p
        }
        None => crate::provider::resolve_auto(kind).ok_or("CLI could not be resolved")?,
    };
    if !path.is_file() {
        return Err("CLI executable does not exist.".into());
    }
    let cwd = crate::scm::shell::dirs_home()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"));
    let version = output(&path, &["--version".into()], &cwd, Duration::from_secs(10))?;
    if kind == Kind::Codex
        && !regex::Regex::new(r"^codex-cli\s+\d+\.\d+\.\d+")
            .unwrap()
            .is_match(&version)
    {
        return Err("Codex CLI returned an invalid version.".into());
    }
    if kind == Kind::OpenCode {
        let v = regex::Regex::new(r"(?:^|\s)v?(\d+)\.(\d+)\.(\d+)").unwrap();
        let c = v
            .captures(&version)
            .ok_or("OpenCode CLI returned an invalid version.")?;
        let major = c[1].parse::<u32>().unwrap_or(0);
        let minor = c[2].parse::<u32>().unwrap_or(0);
        let patch = c[3].parse::<u32>().unwrap_or(0);
        if (major, minor, patch) < (1, 14, 19) {
            return Err(format!(
                "OpenCode v{major}.{minor}.{patch} is too old. Upgrade to v1.14.19 or newer."
            ));
        }
    }
    Ok(Inspection { path, version })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    #[test]
    fn validates_executable_and_provider_version_before_saving() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("CLI with spaces");
        std::fs::write(&path, "#!/bin/sh\nprintf 'codex-cli 1.2.3\\n'\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            inspect(Kind::Codex, path.to_str()).unwrap().version,
            "codex-cli 1.2.3"
        );
        assert!(inspect(Kind::Codex, Some("relative/path"))
            .unwrap_err()
            .contains("absolute"));
        std::fs::write(&path, "#!/bin/sh\nprintf '1.10.3\\n'\n").unwrap();
        assert!(inspect(Kind::OpenCode, path.to_str())
            .unwrap_err()
            .contains("1.14.19"));
        assert!(inspect(Kind::Codex, path.to_str())
            .unwrap_err()
            .contains("invalid version"));
    }

    fn shell(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn a_grandchild_holding_the_pipe_does_not_hang_the_caller() {
        // The CLI exits at once, but leaves a detached helper (its own
        // session) that keeps stdout open for a long time.
        let started = Instant::now();
        let (status, out, _) = command_output_with_stdin(
            shell(r#"printf '{"ok":true}'; perl -e 'use POSIX; POSIX::setsid(); sleep 30' &"#),
            None,
            Duration::from_secs(10),
            65536,
        )
        .unwrap();
        assert!(status.success());
        assert_eq!(out, "{\"ok\":true}");
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "took {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn a_helper_that_closed_its_stdio_survives_a_successful_exit() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("alive");
        let script = format!(
            "(sleep 1; touch '{}') </dev/null >/dev/null 2>&1 & printf done",
            marker.display()
        );
        let (status, out, _) =
            command_output_with_stdin(shell(&script), None, Duration::from_secs(10), 65536)
                .unwrap();
        assert!(status.success());
        assert_eq!(out, "done");
        std::thread::sleep(Duration::from_millis(2000));
        assert!(marker.exists(), "the detached helper was killed");
    }

    #[test]
    fn oversized_output_is_an_error_not_a_silently_truncated_tail() {
        let error = command_output_with_stdin(
            shell("head -c 200000 /dev/zero | tr '\\0' 'x'"),
            None,
            Duration::from_secs(10),
            1024,
        )
        .unwrap_err();
        assert!(error.contains("exceeded"), "{error}");
        let (_, _, err) = command_output_with_stdin(
            shell("head -c 5000 /dev/zero | tr '\\0' 'e' >&2"),
            None,
            Duration::from_secs(10),
            1024,
        )
        .unwrap();
        assert!(err.starts_with("eee"));
        assert!(err.ends_with("[truncated]"));
    }

    #[test]
    fn command_output_tail_keeps_final_lines_when_output_exceeds_limit() {
        let (status, out, err) = command_output_tail(
            shell(
                "head -c 5000 /dev/zero | tr '\\0' 'a'; printf '\\nfinal-out\\n'; head -c 5000 /dev/zero | tr '\\0' 'b' >&2; printf '\\nfinal-err\\n' >&2",
            ),
            Duration::from_secs(10),
            256,
        )
        .unwrap();
        assert!(status.success());
        assert!(out.ends_with("final-out"), "{out}");
        assert!(err.ends_with("final-err"), "{err}");
        assert!(!err.contains("[truncated]"), "{err}");
    }

    #[test]
    fn a_timed_out_cli_is_stopped() {
        let started = Instant::now();
        let error =
            command_output_with_stdin(shell("sleep 30"), None, Duration::from_millis(200), 1024)
                .unwrap_err();
        assert!(error.contains("timed out"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
