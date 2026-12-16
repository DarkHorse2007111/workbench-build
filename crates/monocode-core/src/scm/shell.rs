//! GUI-launch environment for git and gh, ported from src-tauri harness.rs.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
#[cfg(not(windows))]
use std::{process::Stdio, sync::mpsc};

#[cfg(not(windows))]
const LOGIN_SHELL_TIMEOUT: Duration = Duration::from_secs(5);
/// A login shell that failed (timed out, crashed, printed no PATH) is retried
/// after this long instead of never.
const LOGIN_SHELL_RETRY: Duration = Duration::from_secs(5 * 60);
/// How long a caller waits for another thread's login shell.
const LOGIN_SHELL_WAIT: Duration = Duration::from_secs(7);
/// Variables read from the login shell besides PATH.
#[cfg_attr(windows, allow(dead_code))]
const LOGIN_SHELL_VARS: &[&str] = &[
    "PATH",
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "ALL_PROXY",
    "all_proxy",
    "NO_PROXY",
    "no_proxy",
    "CLAUDE_CONFIG_DIR",
];

/// Login-shell variables handed to child processes when the app's own
/// environment lacks them (a Finder launch inherits launchd's bare env).
/// Each group is one setting: when the app already has any spelling of it,
/// none of the login shell's spellings are added, so a child never sees two
/// conflicting values. Values are passed through only, never logged or saved.
const LOGIN_SHELL_PASSTHROUGH: &[&[&str]] = &[
    &["HTTPS_PROXY", "https_proxy"],
    &["HTTP_PROXY", "http_proxy"],
    &["ALL_PROXY", "all_proxy"],
    &["NO_PROXY", "no_proxy"],
    &["CLAUDE_CONFIG_DIR"],
];

/// The login shell's environment. The shell runs without this lock held, so
/// `cached_gui_search_path` and other readers never wait on it.
#[derive(Default)]
struct LoginShell {
    env: Option<HashMap<String, String>>,
    /// When the last attempt failed; a failed result expires.
    failed_at: Option<Instant>,
    loading: bool,
}
impl LoginShell {
    const fn new() -> Self {
        Self {
            env: None,
            failed_at: None,
            loading: false,
        }
    }
    /// Whether a (re)load is due at `now`.
    fn due(&self, now: Instant) -> bool {
        !self.loading
            && match (&self.env, self.failed_at) {
                (Some(_), None) => false,
                (_, Some(at)) => now.saturating_duration_since(at) >= LOGIN_SHELL_RETRY,
                (None, None) => true,
            }
    }
    fn store(&mut self, env: HashMap<String, String>, now: Instant) {
        self.loading = false;
        let ok = env.get("PATH").is_some_and(|path| !path.is_empty());
        self.failed_at = (!ok).then_some(now);
        self.env = Some(env);
    }
}

static LOGIN_SHELL_ENV: Mutex<LoginShell> = Mutex::new(LoginShell::new());
static LOGIN_SHELL_READY: Condvar = Condvar::new();

pub(crate) fn dirs_home() -> Option<String> {
    #[cfg(windows)]
    let keys = ["USERPROFILE", "HOME"];
    #[cfg(not(windows))]
    let keys = ["HOME", "USERPROFILE"];
    for key in keys {
        if let Some(home) = std::env::var_os(key) {
            let home = home.to_string_lossy().into_owned();
            if !home.is_empty() {
                return Some(home);
            }
        }
    }
    match (std::env::var("HOMEDRIVE"), std::env::var("HOMEPATH")) {
        (Ok(drive), Ok(path)) if !drive.is_empty() && !path.is_empty() => {
            Some(format!("{drive}{path}"))
        }
        _ => passwd_identity().map(|id| id.home),
    }
}

pub(crate) fn expand_home(path: &Path) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path.to_path_buf();
    };
    if text == "~" {
        return dirs_home()
            .map(PathBuf::from)
            .unwrap_or_else(|| path.to_path_buf());
    }
    let rest = text.strip_prefix("~/").or_else(|| {
        if cfg!(windows) {
            text.strip_prefix("~\\")
        } else {
            None
        }
    });
    if let Some(rest) = rest {
        if let Some(home) = dirs_home() {
            return PathBuf::from(home).join(rest);
        }
    }
    path.to_path_buf()
}

pub(crate) fn path_to_js(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.into_owned()
    }
}

struct PasswdIdentity {
    home: String,
    user: String,
    shell: String,
}

fn passwd_identity() -> Option<PasswdIdentity> {
    #[cfg(unix)]
    {
        let uid = unsafe { libc::getuid() };
        let mut buf = vec![0u8; 4096];
        let mut pwd = unsafe { std::mem::zeroed::<libc::passwd>() };
        let mut result = std::ptr::null_mut::<libc::passwd>();
        let rc = unsafe {
            libc::getpwuid_r(
                uid,
                &mut pwd,
                buf.as_mut_ptr() as *mut libc::c_char,
                buf.len(),
                &mut result,
            )
        };
        if rc != 0 || result.is_null() {
            return None;
        }
        unsafe {
            let user = std::ffi::CStr::from_ptr(pwd.pw_name)
                .to_string_lossy()
                .into_owned();
            let home = std::ffi::CStr::from_ptr(pwd.pw_dir)
                .to_string_lossy()
                .into_owned();
            let shell = std::ffi::CStr::from_ptr(pwd.pw_shell)
                .to_string_lossy()
                .into_owned();
            if user.is_empty() || home.is_empty() {
                return None;
            }
            Some(PasswdIdentity { home, user, shell })
        }
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// Resolve `name` the way a terminal would, then fall back to common install
/// dirs. Finder-launched apps inherit launchd's bare PATH.
pub(crate) fn resolve_gui_binary(name: &str) -> Option<PathBuf> {
    which_in_path(&gui_search_path(), name)
}

pub(crate) fn gui_search_path() -> String {
    gui_search_path_from(login_shell_path(), dirs_home(), std::env::var("PATH").ok())
}

/// `gui_search_path` without ever starting the login shell: its PATH is used
/// only when something already read it.
pub(crate) fn cached_gui_search_path() -> String {
    gui_search_path_from(
        peek_login_shell_path(&LOGIN_SHELL_ENV),
        dirs_home(),
        std::env::var("PATH").ok(),
    )
}

fn gui_search_path_from(
    login_path: Option<String>,
    home: Option<String>,
    existing: Option<String>,
) -> String {
    let mut parts: Vec<PathBuf> = Vec::new();
    // Login-shell PATH first, inherited PATH next, fixed dirs last.
    if let Some(path) = login_path {
        parts.extend(std::env::split_paths(&path));
    }
    if let Some(existing) = existing {
        parts.extend(std::env::split_paths(&existing));
    }
    if let Some(home) = home {
        for dir in [
            ".local/bin",
            ".cargo/bin",
            ".claude/local",
            ".local/share/claude",
            ".opencode/bin",
            ".grok/bin",
            ".npm-global/bin",
            ".bun/bin",
            "AppData/Roaming/npm",
            "AppData/Local/Yarn/bin",
            "scoop/shims",
        ] {
            parts.push(format!("{home}/{dir}").into());
        }
    }
    for dir in [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/usr/bin",
        "/bin",
        "/snap/bin",
    ] {
        parts.push(dir.into());
    }
    #[cfg(windows)]
    {
        parts.push(r"C:\Program Files\Git\cmd".into());
        parts.push(r"C:\Program Files\nodejs".into());
    }
    std::env::join_paths(parts)
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Login-shell PATH, proxy and Claude config variables the app lacks,
/// HOME/USER/SHELL from passwd, and a UTF-8 locale.
pub(crate) fn apply_gui_env(cmd: &mut Command) {
    let login = login_shell_env();
    let login_path = login
        .as_ref()
        .and_then(|env| env.get("PATH").cloned())
        .filter(|value| !value.is_empty());
    cmd.env(
        "PATH",
        gui_search_path_from(login_path, dirs_home(), std::env::var("PATH").ok()),
    );
    if let Some(login) = &login {
        cmd.envs(login_passthrough(login, |name| {
            std::env::var_os(name).is_some_and(|value| !value.is_empty())
        }));
    }
    if let Some(id) = passwd_identity() {
        if std::env::var_os("HOME").is_none() {
            cmd.env("HOME", &id.home);
        }
        if std::env::var_os("USER").is_none() {
            cmd.env("USER", &id.user);
            cmd.env("LOGNAME", &id.user);
        }
        if std::env::var_os("SHELL").is_none() && !id.shell.is_empty() {
            cmd.env("SHELL", &id.shell);
        }
    } else if let Some(home) = dirs_home() {
        cmd.env("HOME", &home);
        if std::env::var_os("USERPROFILE").is_none() {
            cmd.env("USERPROFILE", &home);
        }
        if std::env::var_os("USER").is_none() {
            if let Ok(username) = std::env::var("USERNAME") {
                cmd.env("USER", username);
            }
        }
    }
    if std::env::var_os("LANG").is_none() && std::env::var_os("LC_ALL").is_none() {
        cmd.env("LANG", "en_US.UTF-8");
    }
}

fn which_in_path(path: &str, name: &str) -> Option<PathBuf> {
    std::env::split_paths(std::ffi::OsStr::new(path)).find_map(|dir| {
        if dir.as_os_str().is_empty() {
            return None;
        }
        existing_binary(dir.join(name))
    })
}

fn existing_binary(path: PathBuf) -> Option<PathBuf> {
    #[cfg(windows)]
    if path.extension().is_none() {
        for ext in ["exe", "cmd", "bat", "com"] {
            let candidate = path.with_extension(ext);
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }
    is_executable_file(&path).then_some(path)
}

fn is_executable_file(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    ["exe", "cmd", "bat", "com"]
                        .iter()
                        .any(|allowed| ext.eq_ignore_ascii_case(allowed))
                })
    }
}

fn login_shell_env() -> Option<HashMap<String, String>> {
    login_shell_env_with(&LOGIN_SHELL_ENV, &LOGIN_SHELL_READY, load_login_shell_env)
}

fn login_shell_path() -> Option<String> {
    login_shell_env()
        .and_then(|map| map.get("PATH").cloned())
        .filter(|value| !value.is_empty())
}

/// The login-shell variables to add to a child, given which names the app's
/// own environment already sets.
fn login_passthrough(
    login: &HashMap<String, String>,
    inherited: impl Fn(&str) -> bool,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for group in LOGIN_SHELL_PASSTHROUGH {
        if group.iter().any(|name| inherited(name)) {
            continue;
        }
        for name in *group {
            if let Some(value) = login.get(*name).filter(|value| !value.is_empty()) {
                out.push(((*name).to_string(), value.clone()));
            }
        }
    }
    out
}

/// Read the login-shell environment, starting the shell when it was never
/// read or its last failure expired. Only one thread runs it; others wait
/// for that result (bounded) without the lock being held across the spawn.
fn login_shell_env_with(
    cache: &Mutex<LoginShell>,
    ready: &Condvar,
    load: impl FnOnce() -> HashMap<String, String>,
) -> Option<HashMap<String, String>> {
    let mut state = cache.lock().ok()?;
    if state.due(Instant::now()) {
        state.loading = true;
        drop(state);
        let env = load();
        let mut state = cache.lock().ok()?;
        state.store(env, Instant::now());
        ready.notify_all();
        return state.env.clone();
    }
    if state.loading {
        let deadline = Instant::now() + LOGIN_SHELL_WAIT;
        while state.loading {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            state = ready.wait_timeout(state, left).ok()?.0;
        }
    }
    state.env.clone()
}

/// A login-shell variable only if the shell already ran (never starts it).
pub(crate) fn cached_login_shell_var(name: &str) -> Option<String> {
    let cache = LOGIN_SHELL_ENV.try_lock().ok()?;
    cache
        .env
        .as_ref()?
        .get(name)
        .cloned()
        .filter(|value| !value.is_empty())
}

/// `try_lock`: never wait for a reader, and never start the shell.
fn peek_login_shell_path(cache: &Mutex<LoginShell>) -> Option<String> {
    let cache = cache.try_lock().ok()?;
    cache
        .env
        .as_ref()?
        .get("PATH")
        .cloned()
        .filter(|value| !value.is_empty())
}

fn load_login_shell_env() -> HashMap<String, String> {
    #[cfg(windows)]
    {
        std::env::var("PATH")
            .ok()
            .filter(|value| !value.is_empty())
            .map(|value| HashMap::from([("PATH".to_string(), value)]))
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    load_unix_login_shell_env()
}

/// `-lic`, not `-lc`: zsh reads `.zshrc` only for interactive shells, and
/// version managers initialize from there.
#[cfg(not(windows))]
fn load_unix_login_shell_env() -> HashMap<String, String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| {
        if cfg!(target_os = "macos") {
            "/bin/zsh".into()
        } else {
            "/bin/bash".into()
        }
    });
    let mut cmd = Command::new(&shell);
    cmd.args(["-lic", "printenv"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    crate::process::isolate(&mut cmd);
    let Ok(child) = cmd.spawn() else {
        return HashMap::new();
    };
    let pid = child.id();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    let output = match rx.recv_timeout(LOGIN_SHELL_TIMEOUT) {
        Ok(Ok(output)) => output,
        _ => {
            #[cfg(unix)]
            unsafe {
                libc::kill(-(pid as i32), libc::SIGKILL);
            }
            return HashMap::new();
        }
    };
    let mut map = HashMap::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if LOGIN_SHELL_VARS.contains(&key) && !value.is_empty() {
            map.insert(key.to_string(), value.to_string());
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gui_search_path_puts_login_path_ahead_of_fallbacks() {
        let path = gui_search_path_from(
            Some("/login/bin".into()),
            Some("/home/me".into()),
            Some("/inherited/bin".into()),
        );
        let parts: Vec<PathBuf> = std::env::split_paths(&path).collect();
        assert_eq!(parts[0], PathBuf::from("/login/bin"));
        assert_eq!(parts[1], PathBuf::from("/inherited/bin"));
        assert!(parts.contains(&PathBuf::from("/home/me/.local/bin")));
        assert!(parts.contains(&PathBuf::from("/opt/homebrew/bin")));
    }

    #[cfg(unix)]
    #[test]
    fn preserves_unix_backslash_filenames() {
        assert_eq!(path_to_js(Path::new(r"/tmp/a\b.txt")), r"/tmp/a\b.txt");
        assert_eq!(
            expand_home(Path::new(r"~\literal")),
            PathBuf::from(r"~\literal")
        );
    }

    #[test]
    fn login_shell_proxy_and_claude_config_reach_children_the_app_lacks() {
        let login: HashMap<String, String> = [
            ("PATH", "/login/bin"),
            ("HTTPS_PROXY", "http://proxy.test:8080"),
            ("https_proxy", "http://proxy.test:8080"),
            ("HTTP_PROXY", "http://proxy.test:8080"),
            ("all_proxy", "socks5://proxy.test:1080"),
            ("NO_PROXY", ""),
            ("CLAUDE_CONFIG_DIR", "/login/claude"),
            ("OPENAI_API_KEY", "not-forwarded"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let mut added = login_passthrough(&login, |_| false);
        added.sort();
        let names: Vec<&str> = added.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            names,
            [
                "CLAUDE_CONFIG_DIR",
                "HTTPS_PROXY",
                "HTTP_PROXY",
                "all_proxy",
                "https_proxy"
            ],
            "only the allow-listed, non-empty variables are forwarded; PATH is handled separately"
        );
        // The app's own setting wins, in either spelling, for the whole group.
        let added = login_passthrough(&login, |name| {
            name == "https_proxy" || name == "CLAUDE_CONFIG_DIR"
        });
        assert!(added
            .iter()
            .all(|(k, _)| !k.eq_ignore_ascii_case("HTTPS_PROXY")));
        assert!(added.iter().all(|(k, _)| k != "CLAUDE_CONFIG_DIR"));
        assert!(added.iter().any(|(k, _)| k == "HTTP_PROXY"));
        // Every forwarded name is one the login shell is asked for.
        for group in LOGIN_SHELL_PASSTHROUGH {
            for name in *group {
                assert!(LOGIN_SHELL_VARS.contains(name), "{name}");
            }
        }
    }

    #[test]
    fn a_failed_login_shell_is_retried_after_a_while_and_success_is_kept() {
        let now = Instant::now();
        let mut state = LoginShell::new();
        assert!(state.due(now));
        state.loading = true;
        assert!(!state.due(now), "only one thread starts the shell");
        state.store(HashMap::new(), now);
        assert!(!state.due(now + LOGIN_SHELL_RETRY - Duration::from_secs(1)));
        assert!(state.due(now + LOGIN_SHELL_RETRY));
        state.store(HashMap::from([("PATH".into(), "/bin".into())]), now);
        assert!(!state.due(now + LOGIN_SHELL_RETRY * 10));
    }

    #[test]
    fn the_login_shell_runs_without_holding_the_cache_lock() {
        use std::sync::{Arc, Barrier};
        static CACHE: Mutex<LoginShell> = Mutex::new(LoginShell::new());
        static READY: Condvar = Condvar::new();
        let started = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let loader = {
            let (started, release) = (started.clone(), release.clone());
            std::thread::spawn(move || {
                login_shell_env_with(&CACHE, &READY, || {
                    started.wait();
                    release.wait();
                    HashMap::from([("PATH".into(), "/login/bin".into())])
                })
            })
        };
        started.wait();
        // While the shell runs, peeking neither blocks nor sees a result.
        let peek = Instant::now();
        assert_eq!(peek_login_shell_path(&CACHE), None);
        assert!(peek.elapsed() < Duration::from_secs(1));
        // A second reader waits for the running shell instead of starting one.
        let waiter = std::thread::spawn(|| {
            login_shell_env_with(&CACHE, &READY, || panic!("started a second shell"))
        });
        release.wait();
        assert_eq!(
            loader.join().unwrap().unwrap().get("PATH").map(String::as_str),
            Some("/login/bin")
        );
        assert_eq!(
            waiter.join().unwrap().unwrap().get("PATH").map(String::as_str),
            Some("/login/bin")
        );
        assert_eq!(peek_login_shell_path(&CACHE).as_deref(), Some("/login/bin"));
    }
}
