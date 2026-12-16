//! Shared app updater: one check/install across windows; no I/O on the UI thread.
use crate::{
    runtime::{Database, locked},
    theme::*,
};
use gpui::{App, Context, Entity, EventEmitter, Global, Role, div, prelude::*, px};
use monocode_core::app_update::{self, Config, Installation, Installed, Update};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Clone)]
pub(crate) struct Shared(pub Entity<Updater>, Arc<Mutex<InstallGate>>);
impl Global for Shared {}
#[derive(Default)]
struct InstallGate {
    installing: bool,
    quitting: bool,
}

/// A normal quit can cancel a download, but must not interrupt a file swap or
/// a privileged package install. Keep this gate outside the entity borrow so
/// successful installation can call the regular quit path from its callback.
pub(crate) fn defer_quit(cx: &App) -> bool {
    let Some(shared) = cx.try_global::<Shared>() else {
        return false;
    };
    let mut gate = shared.1.lock().unwrap_or_else(|e| e.into_inner());
    gate.quitting = true;
    gate.installing
}
pub(crate) enum Event {
    Changed,
    Error(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Disabled,
    Idle,
    Checking,
    Current,
    Available,
    Downloading,
    Installing,
}
enum Progress {
    Download(u64, Option<u64>),
    Installing,
}

pub(crate) fn version() -> &'static str {
    option_env!("MONOCODE_NATIVE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}
pub(crate) fn shared(store: Database, cx: &mut App) -> Entity<Updater> {
    if let Some(shared) = cx.try_global::<Shared>() {
        return shared.0.clone();
    }
    let entity = cx.new(|cx| Updater::new(store, cx));
    let gate = entity.read(cx).gate.clone();
    cx.set_global(Shared(entity.clone(), gate));
    entity
}

pub(crate) struct Updater {
    config: Option<Config>,
    installation: Option<Installation>,
    store: Database,
    phase: Phase,
    pending: Option<Update>,
    progress: Option<u64>,
    message: Option<String>,
    poll: Option<gpui::Task<()>>,
    gate: Arc<Mutex<InstallGate>>,
}
impl EventEmitter<Event> for Updater {}
impl Updater {
    fn new(store: Database, cx: &mut Context<Self>) -> Self {
        let setup = (|| {
            let endpoint = option_env!("MONOCODE_NATIVE_UPDATER_ENDPOINT")
                .filter(|v| !v.is_empty())
                .ok_or(crate::i18n::t("settings.general.updates_disabled"))?;
            let key = option_env!("MONOCODE_NATIVE_UPDATER_PUBKEY")
                .filter(|v| !v.is_empty())
                .ok_or(crate::i18n::t("settings.general.update_key_missing"))?;
            Config::new(endpoint, key, version())
        })();
        let (config, message) = match setup {
            Ok(config) => (Some(config), None),
            Err(error) => (None, Some(localize_error(&error))),
        };
        let mut this = Self {
            phase: if config.is_some() {
                Phase::Idle
            } else {
                Phase::Disabled
            },
            config,
            installation: None,
            store,
            pending: None,
            progress: None,
            message,
            poll: None,
            gate: Arc::new(Mutex::new(InstallGate::default())),
        };
        if this.config.is_some() {
            this.check(false, cx);
            this.poll = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_secs(4 * 60 * 60))
                        .await;
                    if this.update(cx, |this, cx| this.check(false, cx)).is_err() {
                        break;
                    }
                }
            }));
        }
        this
    }
    fn busy(&self) -> bool {
        matches!(
            self.phase,
            Phase::Checking | Phase::Downloading | Phase::Installing
        )
    }
    pub(crate) fn actionable(&self) -> bool {
        matches!(
            self.phase,
            Phase::Available | Phase::Downloading | Phase::Installing
        )
    }
    fn changed(&self, cx: &mut Context<Self>) {
        cx.emit(Event::Changed);
        cx.notify();
    }
    pub(crate) fn check(&mut self, manual: bool, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        let Some(config) = self.config.clone() else {
            self.changed(cx);
            return;
        };
        self.phase = Phase::Checking;
        self.message = None;
        self.changed(cx);
        let installation = self.installation.clone();
        let work = cx.background_executor().spawn(async move {
            let installation = match installation {
                Some(installation) => installation,
                None => Installation::detect()?,
            };
            let update = app_update::check(&config, &installation)?;
            Ok::<_, String>((installation, update))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await.map_err(|error| localize_error(&error));
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok((installation, update)) => {
                        this.installation = Some(installation);
                        this.phase = if update.is_some() {
                            Phase::Available
                        } else {
                            Phase::Current
                        };
                        this.pending = update;
                    }
                    Err(error) => {
                        this.phase = if this.pending.is_some() {
                            Phase::Available
                        } else {
                            Phase::Idle
                        };
                        this.message = Some(error.clone());
                        if manual {
                            cx.emit(Event::Error(crate::i18n::tf(
                                "notifications.updater.check_failed",
                                &[("error", &error)],
                            )));
                        }
                    }
                }
                this.changed(cx);
            });
        })
        .detach();
    }
    fn install(&mut self, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        let (Some(update), Some(installation)) = (self.pending.clone(), self.installation.clone())
        else {
            return;
        };
        self.phase = Phase::Downloading;
        self.progress = Some(0);
        self.message = None;
        self.changed(cx); // Close the double-click window before starting I/O.
        let store = self.store.clone();
        let gate = self.gate.clone();
        let (tx, rx) = async_channel::bounded(8);
        let work = cx.background_executor().spawn(async move {
            let result = (|| {
                let mut last_bytes = 0;
                let mut last_percent = None;
                let download = update.download(|n, total| {
                    let percent = total.filter(|n| *n > 0).map(|total| n.saturating_mul(100) / total);
                    if (percent.is_some() && percent != last_percent) || (percent.is_none() && n - last_bytes >= 1024 * 1024) {
                        let _ = tx.try_send(Progress::Download(n, total));
                        last_percent = percent;
                        last_bytes = n;
                    }
                })?;
                {
                    let mut gate = gate.lock().unwrap_or_else(|e| e.into_inner());
                    if gate.quitting {
                        return Err(crate::i18n::t("notifications.updater.closing_cancelled").into());
                    }
                    gate.installing = true;
                }
                let _ = tx.send_blocking(Progress::Installing);
                locked(&store)?.save_setting(
                    "monocode.installedUpdate",
                    &serde_json::json!({"version": update.version.to_string()}).to_string(),
                )?;
                locked(&store)?.save_setting("monocode.nativeReleaseNotes", &serde_json::json!({"version": update.version.to_string(), "body": update.notes}).to_string())?;
                update.install(download, &installation)
            })();
            if result.is_err() {
                let _ = locked(&store)
                    .and_then(|store| store.save_setting("monocode.installedUpdate", ""));
            }
            gate.lock().unwrap_or_else(|e| e.into_inner()).installing = false;
            result
        });
        cx.spawn(async move |this, cx| {
            while let Ok(progress) = rx.recv().await {
                if this
                    .update(cx, |this, cx| {
                        match progress {
                            Progress::Download(n, total) => {
                                this.progress = total
                                    .filter(|n| *n > 0)
                                    .map(|total| (n.saturating_mul(100) / total).min(100))
                            }
                            Progress::Installing => this.phase = Phase::Installing,
                        }
                        this.changed(cx);
                    })
                    .is_err()
                {
                    return;
                }
            }
            let result = work.await.map_err(|error| localize_error(&error));
            let _ = this.update(cx, |this, cx| match result {
                Ok(Installed::Relaunch(path)) => {
                    if let Err(error) =
                        app_update::schedule_relaunch(&path).map_err(|e| localize_error(&e))
                    {
                        this.phase = Phase::Available;
                        this.message = Some(error.clone());
                        cx.emit(Event::Error(crate::i18n::tf(
                            "notifications.updater.relaunch_failed",
                            &[("error", &error)],
                        )));
                        this.changed(cx);
                    } else {
                        crate::quit(cx);
                    }
                }
                Ok(Installed::InstallerStarted) => crate::quit(cx),
                Err(error) => {
                    this.phase = Phase::Available;
                    this.message = Some(error.clone());
                    cx.emit(Event::Error(crate::i18n::tf(
                        "notifications.updater.install_failed",
                        &[("error", &error)],
                    )));
                    this.changed(cx);
                    if this.gate.lock().unwrap_or_else(|e| e.into_inner()).quitting {
                        crate::quit(cx);
                    }
                }
            });
        })
        .detach();
    }
}
/// The core updater reports fixed English diagnostics. Show each as an
/// actionable Chinese sentence; anything unrecognized (an OS or I/O message)
/// passes through unchanged.
fn localize_error(error: &str) -> String {
    use crate::i18n::{t, tf};
    let error = error.trim();
    if let Some(rest) = error.strip_prefix("Could not install update: ")
        && let Some((_, tail)) = rest.split_once(". The previous version is at ")
    {
        // The backup path is the user's only way back; keep it visible.
        let path = tail.rsplit_once(": ").map_or(tail, |(path, _)| path);
        return tf("notifications.updater.error_backup_kept", &[("path", path)]);
    }
    if let Some(code) = error
        .split_once(": status code ")
        .and_then(|(_, rest)| rest.split_whitespace().next())
    {
        return tf("notifications.updater.error_server", &[("code", code)]);
    }
    const TABLE: &[(&str, &str)] = &[
        ("Updates require an installed", "notifications.updater.error_not_installed"),
        ("This is not a Monocode Native bundle", "notifications.updater.error_not_installed"),
        ("Cannot locate the app bundle", "notifications.updater.error_not_installed"),
        ("Cannot locate the installation", "notifications.updater.error_not_installed"),
        ("Unsupported native installation", "notifications.updater.error_not_installed"),
        ("This installation cannot install native updates", "notifications.updater.error_not_installed"),
        ("Updates are unavailable on this platform", "notifications.updater.error_platform"),
        ("No native update package is available", "notifications.updater.error_no_package"),
        ("Invalid update public key", "notifications.updater.error_verify"),
        ("Invalid update signature", "notifications.updater.error_verify"),
        ("Invalid package signature", "notifications.updater.error_verify"),
        ("Update signature verification failed", "notifications.updater.error_verify"),
        ("The downloaded app signature is invalid", "notifications.updater.error_verify"),
        ("macOS did not approve the downloaded app", "notifications.updater.error_verify"),
        ("The downloaded app has a different identity or version", "notifications.updater.error_package_invalid"),
        ("The update is not a type-2 AppImage", "notifications.updater.error_package_invalid"),
        ("The update archive", "notifications.updater.error_package_invalid"),
        ("Invalid native update feed", "notifications.updater.error_feed"),
        ("The update feed belongs to a different", "notifications.updater.error_feed"),
        ("Update URLs must use HTTPS", "notifications.updater.error_feed"),
        ("Native update feed exceeds its size limit", "notifications.updater.error_feed"),
        ("Update package exceeds its size limit", "notifications.updater.error_too_large"),
        ("Expanded update exceeds its size limit", "notifications.updater.error_too_large"),
        ("Update download was incomplete", "notifications.updater.error_incomplete"),
        ("The package update was cancelled or failed", "notifications.updater.error_cancelled"),
        ("The app update was cancelled or failed", "notifications.updater.error_cancelled"),
        ("Could not install update; the previous version was restored", "notifications.updater.error_restored"),
        ("The updated executable could not be found", "notifications.updater.error_relaunch"),
        ("Cannot locate the updated app bundle", "notifications.updater.error_relaunch"),
        ("The native installer is responsible for relaunching", "notifications.updater.error_relaunch"),
    ];
    if let Some((_, key)) = TABLE.iter().find(|(prefix, _)| error.starts_with(prefix)) {
        return t(key).to_owned();
    }
    // ureq's transport errors read "<url>: Dns Failed: …"; read errors are
    // plain I/O text. Neither tells the user what to do.
    const NETWORK: &[&str] = &[
        "Dns Failed",
        "Connection Failed",
        "Network Error",
        "Too Many Redirects",
        "Proxy failed to connect",
        "timed out",
        "Connection reset",
        "Broken pipe",
    ];
    if NETWORK.iter().any(|marker| error.contains(marker)) {
        return t("notifications.updater.error_network").to_owned();
    }
    error.to_owned()
}
/// What the updater offers right now, for Settings' About button.
pub(crate) enum Action {
    Check,
    Install(String),
    Busy(String),
}
pub(crate) fn action(entity: &Entity<Updater>, cx: &App) -> Action {
    let state = entity.read(cx);
    match state.phase {
        Phase::Available => Action::Install(state.pending_version()),
        Phase::Checking => Action::Busy(crate::i18n::t("run.checking").into()),
        Phase::Downloading | Phase::Installing => Action::Busy(state.progress_label()),
        Phase::Disabled | Phase::Idle | Phase::Current => Action::Check,
    }
}
/// A line for Settings' About description: the last check's outcome, if any.
pub(crate) fn status(entity: &Entity<Updater>, cx: &App) -> Option<String> {
    let state = entity.read(cx);
    match state.phase {
        Phase::Current => Some(crate::i18n::t("settings.general.current").into()),
        Phase::Checking => None,
        _ => state.message.clone(),
    }
}
pub(crate) fn install(entity: &Entity<Updater>, cx: &mut App) {
    entity.update(cx, |updater, cx| updater.install(cx));
}
impl Updater {
    fn pending_version(&self) -> String {
        self.pending
            .as_ref()
            .map(|u| u.version.to_string())
            .unwrap_or_default()
    }
    fn progress_label(&self) -> String {
        match self.phase {
            Phase::Installing => crate::i18n::t("settings.general.installing").into(),
            _ => self
                .progress
                .map(|p| {
                    crate::i18n::tf(
                        "settings.general.download_progress",
                        &[("percent", &p.to_string())],
                    )
                })
                .unwrap_or_else(|| crate::i18n::t("settings.general.downloading").into()),
        }
    }
}
/// The sidebar's update card, shown while an update is available or installing.
pub(crate) fn row(entity: Entity<Updater>, cx: &App) -> gpui::AnyElement {
    let action = entity.clone();
    let state = entity.read(cx);
    let available = state.phase == Phase::Available;
    // Matches the desktop footer: one line, accent-tinted until it starts.
    let label = if available {
        let ver = format!("v{}", state.pending_version());
        crate::i18n::tf("settings.general.update_to", &[("version", &ver)])
    } else {
        state.progress_label()
    };
    let glyph = if state.busy() {
        crate::pulse::looping(
            "native-update-spin",
            Duration::from_secs(1),
            crate::pulse::Rate::Smooth,
            |turn| {
                icon("loader", 16.)
                    .text_color(content(0.7))
                    .with_transformation(gpui::Transformation::rotate(gpui::percentage(turn)))
            },
        )
        .into_any_element()
    } else {
        icon("arrow-down-circle", 16.)
            .text_color(accent_color())
            .into_any_element()
    };
    let mut button = div()
        .id("install-native-update")
        .role(Role::Button)
        .rounded(px(8.))
        .px_2()
        .py_2()
        .flex()
        .items_center()
        .gap_2()
        .bg(if available {
            accent_color().opacity(0.15)
        } else {
            content(0.05)
        })
        .text_color(content(if available { 1. } else { 0.75 }))
        .child(
            div()
                .size(px(18.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(glyph),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(label),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .text_color(content(0.4))
                        .child(format!("v{}", version())),
                ),
        );
    if available {
        button = button
            .aria_label(crate::i18n::t("notifications.updater.install_aria"))
            .cursor_pointer()
            .hover(|s| s.bg(accent_color().opacity(0.2)))
            .on_click(move |_, _, cx| action.update(cx, |updater, cx| updater.install(cx)));
    }
    div()
        .id("native-app-update")
        .role(Role::Status)
        .w_full()
        .min_w_0()
        .child(button)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use std::sync::{Arc, Mutex};
    #[test]
    fn core_update_errors_read_as_actionable_chinese() {
        assert_eq!(
            localize_error("Updates require an installed Monocode Native app bundle"),
            crate::i18n::t("notifications.updater.error_not_installed")
        );
        assert_eq!(
            localize_error("https://example.com/feed: Dns Failed: resolve dns name"),
            crate::i18n::t("notifications.updater.error_network")
        );
        assert_eq!(
            localize_error("https://example.com/feed: status code 503"),
            crate::i18n::tf("notifications.updater.error_server", &[("code", "503")])
        );
        assert_eq!(
            localize_error("Update signature verification failed: bad"),
            crate::i18n::t("notifications.updater.error_verify")
        );
        assert_eq!(
            localize_error(
                "Could not install update: denied. The previous version is at /Apps/.x/previous.app: busy"
            ),
            crate::i18n::tf(
                "notifications.updater.error_backup_kept",
                &[("path", "/Apps/.x/previous.app")]
            )
        );
        // OS messages and already-translated text pass through.
        assert_eq!(
            localize_error("No space left on device (os error 28)"),
            "No space left on device (os error 28)"
        );
        assert_eq!(localize_error("应用正在关闭，未安装更新"), "应用正在关闭，未安装更新");
    }
    #[gpui::test]
    fn quit_waits_for_installation_to_finish(cx: &mut TestAppContext) {
        let store = Arc::new(Mutex::new(
            monocode_core::store::Store::open(std::path::Path::new(":memory:")).unwrap(),
        ));
        let updater = cx.update(|cx| shared(store, cx));
        let gate = updater.read_with(cx, |updater, _| updater.gate.clone());
        gate.lock().unwrap().installing = true;
        assert!(cx.update(|cx| defer_quit(cx)));
        assert!(gate.lock().unwrap().quitting);
        gate.lock().unwrap().installing = false;
        assert!(!cx.update(|cx| defer_quit(cx)));
    }
    #[gpui::test]
    fn windows_share_one_updater_and_busy_operations_cannot_start_again(cx: &mut TestAppContext) {
        let store = Arc::new(Mutex::new(
            monocode_core::store::Store::open(std::path::Path::new(":memory:")).unwrap(),
        ));
        let first = cx.update(|cx| shared(store.clone(), cx));
        let second = cx.update(|cx| shared(store, cx));
        assert_eq!(first.entity_id(), second.entity_id());
        first.update(cx, |view, cx| {
            assert!(!view.actionable());
            for phase in [Phase::Downloading, Phase::Installing] {
                view.phase = phase;
                view.progress = Some(42);
                view.install(cx);
                view.check(true, cx);
                assert_eq!(view.phase, phase);
                assert_eq!(view.progress, Some(42));
                assert!(view.actionable());
            }
            view.phase = Phase::Current;
            assert!(!view.actionable());
        });
    }
}
