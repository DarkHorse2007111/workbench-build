//! GeneralPage and UpdateRow.
use crate::i18n::{t, tf};
use crate::notifications::updater::{self, Action};
use crate::settings::{
    SettingsView,
    widgets::{primary_button, secondary_button},
};
use crate::theme::*;
use gpui::{AnyElement, Context, FontWeight, div, prelude::*, px};

impl SettingsView {
    pub(super) fn general_page(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.prefs.clone();
        let alerts = vec![
            self.row(
                Some("sounds"),
                true,
                t("settings.general.sounds.title"),
                Some(t("settings.general.sounds.desc").into()),
                vec![self.toggle(
                    "sounds",
                    t("settings.general.sounds.title"),
                    p.sounds,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.sounds = on),
                )],
            ),
            self.row(
                Some("notifications"),
                false,
                t("settings.general.notifications.title"),
                Some(t("settings.general.notifications.desc").into()),
                {
                    let mut controls = self.notification_permission_controls(cx);
                    controls.push(self.toggle(
                        "notifications",
                        t("settings.general.notifications.title"),
                        p.notifications,
                        false,
                        cx,
                        |this, on, cx| {
                            this.update(cx, |p| p.notifications = on);
                            if on {
                                this.probe_notification_permission(true, cx);
                            }
                        },
                    ));
                    controls
                },
            ),
        ];
        let mut workspace = vec![
            self.row(
                Some("file-tabs"),
                true,
                t("settings.general.file_tabs.title"),
                Some(t("settings.general.file_tabs.desc").into()),
                vec![self.segmented(
                    "file-tabs",
                    t("settings.general.file_tabs.title"),
                    &p.file_tabs,
                    &[
                        ("pane", t("settings.general.file_tabs.pane")),
                        ("workspace", t("settings.general.file_tabs.workspace")),
                    ],
                    cx,
                    |this, v, cx| this.update(cx, |p| p.file_tabs = v.into()),
                )],
            ),
            self.row(
                Some("file-word-wrap"),
                false,
                t("settings.general.word_wrap.title"),
                Some(t("settings.general.word_wrap.desc").into()),
                vec![self.toggle(
                    "file-word-wrap",
                    t("settings.general.word_wrap.title"),
                    p.file_word_wrap,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.file_word_wrap = on),
                )],
            ),
            self.row(
                Some("tab-animations"),
                false,
                t("settings.general.tab_animations.title"),
                Some(t("settings.general.tab_animations.desc").into()),
                vec![self.toggle(
                    "tab-animations",
                    t("settings.general.tab_animations.title"),
                    p.tab_animations,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.tab_animations = on),
                )],
            ),
            self.row(
                Some("notes"),
                false,
                t("settings.general.notes.title"),
                Some(t("settings.general.notes.desc").into()),
                vec![self.toggle(
                    "notes",
                    t("settings.general.notes.title"),
                    p.notes,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.notes = on),
                )],
            ),
        ];
        if cfg!(target_os = "macos") {
            let shortcut = super::keybindings::quick_composer_label(&p);
            workspace.push(
                self.row(
                    Some("quick-composer"),
                    false,
                    t("settings.general.quick_composer.title"),
                    Some(
                        tf(
                            "settings.general.quick_composer.desc",
                            &[("shortcut", &shortcut)],
                        )
                        .into(),
                    ),
                    {
                        let mut controls = Vec::new();
                        if let Some(error) = &self.ctx.quick_error {
                            controls.push(super::super::widgets::note(error.clone()));
                        }
                        controls.push(self.toggle(
                            "quick-composer",
                            t("settings.general.quick_composer.title"),
                            p.quick_composer,
                            false,
                            cx,
                            |this, on, cx| this.update(cx, |p| p.quick_composer = on),
                        ));
                        controls
                    },
                ),
            );
        }
        workspace.push(self.row(
            Some("search-panel"),
            false,
            t("settings.general.search_panel.title"),
            Some(t("settings.general.search_panel.desc").into()),
            vec![self.toggle(
                "search-panel",
                t("settings.general.search_panel.title"),
                p.search_panel,
                false,
                cx,
                |this, on, cx| this.update(cx, |p| p.search_panel = on),
            )],
        ));
        workspace.push(self.row(
            Some("working-agents"),
            false,
            t("settings.general.working_agents.title"),
            Some(t("settings.general.working_agents.desc").into()),
            vec![self.toggle(
                "working-agents",
                t("settings.general.working_agents.title"),
                p.working_agents,
                false,
                cx,
                |this, on, cx| this.update(cx, |p| p.working_agents = on),
            )],
        ));
        workspace.push(self.row(
            Some("action-opens-terminal"),
            false,
            t("settings.general.action_terminal.title"),
            Some(t("settings.general.action_terminal.desc").into()),
            vec![self.toggle(
                "action-opens-terminal",
                t("settings.general.action_terminal.title"),
                p.action_opens_terminal,
                false,
                cx,
                |this, on, cx| this.update(cx, |p| p.action_opens_terminal = on),
            )],
        ));
        workspace.push(self.row(
            Some("terminal-placement"),
            false,
            t("settings.general.terminal.title"),
            Some(t("settings.general.terminal.desc").into()),
            vec![self.segmented(
                "terminal-placement",
                t("settings.general.terminal.title"),
                p.terminal_placement(),
                &[
                    ("bottom", t("settings.general.terminal.bottom")),
                    ("panel", t("settings.general.terminal.panel")),
                    ("title", t("settings.general.terminal.title_bar")),
                ],
                cx,
                |this, v, cx| this.update(cx, |p| p.set_terminal_placement(v)),
            )],
        ));
        if cfg!(target_os = "windows") {
            workspace.push(self.row(
                Some("close-to-tray"),
                false,
                t("settings.general.close_to_tray.title"),
                Some(t("settings.general.close_to_tray.desc").into()),
                vec![self.toggle(
                    "close-to-tray",
                    t("settings.general.close_to_tray.title"),
                    p.close_to_tray,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.close_to_tray = on),
                )],
            ));
        }
        let version = crate::notifications::updater::version();
        let about = vec![
            self.row(
                Some("update"),
                true,
                div()
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .child(t("settings.general.version.title"))
                    .child(
                        div()
                            .font_family(crate::fonts::mono())
                            .text_size(px(12.))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(content(0.45))
                            .child(version),
                    ),
                Some(
                    cx.try_global::<updater::Shared>()
                        .and_then(|shared| updater::status(&shared.0, cx))
                        .map(update_label)
                        .unwrap_or_else(|| t("settings.general.version.desc").into())
                        .into(),
                ),
                vec![
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            secondary_button(
                                "whats-new",
                                t("settings.general.whats_new"),
                                false,
                                false,
                            )
                            .child(t("settings.general.whats_new"))
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(crate::settings::SettingsEvent::WhatsNew)
                            })),
                        )
                        .child(
                            secondary_button(
                                "check-harness-updates",
                                t("settings.general.check_harness"),
                                false,
                                false,
                            )
                            .child(t("settings.general.check_harness"))
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(crate::settings::SettingsEvent::CheckHarnessUpdates)
                            })),
                        )
                        .child(self.app_update_button(cx))
                        .into_any_element(),
                ],
            ),
        ];
        vec![
            self.group(
                None,
                true,
                t("settings.general.group.alerts"),
                None,
                None,
                alerts,
            ),
            self.group(
                None,
                false,
                t("settings.general.group.workspace"),
                None,
                None,
                workspace,
            ),
            self.group(
                None,
                false,
                t("settings.general.group.about"),
                None,
                None,
                about,
            ),
        ]
    }
}
impl SettingsView {
    /// Check for updates, or once one is found, install it in place.
    fn app_update_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let updater = cx
            .try_global::<updater::Shared>()
            .map(|shared| shared.0.clone());
        match updater.as_ref().map(|u| updater::action(u, cx)) {
            Some(Action::Install(version)) => {
                let label = tf("settings.general.update_to", &[("version", &version)]);
                let mut ink = shell_fill();
                ink.a = 1.;
                primary_button("check-updates", label.clone(), false)
                    .child(icon("arrow-down-circle", 14.).text_color(ink))
                    .child(label)
                    .on_click(move |_, _, cx| {
                        if let Some(updater) = &updater {
                            updater::install(updater, cx)
                        }
                    })
                    .into_any_element()
            }
            Some(Action::Busy(label)) => {
                let label = update_label(label);
                secondary_button("check-updates", label.clone(), false, true)
                    .child(icon("loader", 14.).text_color(content(0.7)))
                    .child(label)
                    .into_any_element()
            }
            Some(Action::Check) | None => secondary_button(
                "check-updates",
                t("settings.general.check_updates"),
                false,
                false,
            )
            .child(icon("refresh-cw", 14.).text_color(content(0.7)))
            .child(t("settings.general.check_updates"))
            .on_click(
                cx.listener(|_, _, _, cx| cx.emit(crate::settings::SettingsEvent::CheckAppUpdates)),
            )
            .into_any_element(),
        }
    }
}

fn update_label(label: String) -> String {
    match label.as_str() {
        "Checking…" => t("run.checking").into(),
        "You’re on the latest version." => t("settings.general.current").into(),
        "Installing…" => t("settings.general.installing").into(),
        "Downloading…" => t("settings.general.downloading").into(),
        "Automatic updates aren’t configured for this build" => {
            t("settings.general.updates_disabled").into()
        }
        "This build has no update verification key" => {
            t("settings.general.update_key_missing").into()
        }
        other => match other
            .strip_prefix("Downloading ")
            .and_then(|s| s.strip_suffix('%'))
        {
            Some(percent) => tf(
                "settings.general.download_progress",
                &[("percent", percent)],
            ),
            None => label,
        },
    }
}
