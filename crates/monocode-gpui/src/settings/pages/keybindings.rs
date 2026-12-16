//! React's command names, defaults, scopes, filter and shortcut recorder.
use crate::{
    i18n::{t, tf},
    settings::{Preferences, SettingsView},
    theme::*,
};
use gpui::{AnyElement, Context, FontWeight, Role, div, prelude::*, px};

fn command_label(command: &'static str) -> &'static str {
    match command {
        "App: Settings" => t("settings.keybindings.cmd.app_settings"),
        "App: Search" => t("settings.keybindings.cmd.app_search"),
        "App: Focus Prompt" => t("settings.keybindings.cmd.app_focus_prompt"),
        "App: Go to File" => t("settings.keybindings.cmd.app_go_to_file"),
        "App: Command Palette" => t("settings.keybindings.cmd.app_command_palette"),
        "App: Find in Files" => t("settings.keybindings.cmd.app_find_in_files"),
        "App: Open Project" => t("settings.keybindings.cmd.app_open_project"),
        "App: New Window" => t("settings.keybindings.cmd.app_new_window"),
        "App: Quick Composer" => t("settings.keybindings.cmd.app_quick_composer"),
        "App: Toggle Sidebar" => t("settings.keybindings.cmd.app_toggle_sidebar"),
        "App: Toggle Session Sidebar" => t("settings.keybindings.cmd.app_toggle_session_sidebar"),
        "App: Switch Model" => t("settings.keybindings.cmd.app_switch_model"),
        "App: Toggle Mono" => t("settings.keybindings.cmd.app_toggle_mono"),
        "Composer: Toggle Workspace" => t("settings.keybindings.cmd.composer_toggle_workspace"),
        "View: Reload" => t("settings.keybindings.cmd.view_reload"),
        "View: Zoom In" => t("settings.keybindings.cmd.view_zoom_in"),
        "View: Zoom Out" => t("settings.keybindings.cmd.view_zoom_out"),
        "View: Reset Zoom" => t("settings.keybindings.cmd.view_reset_zoom"),
        "Tab: New" => t("settings.keybindings.cmd.tab_new"),
        "Tab: Close Others" => t("settings.keybindings.cmd.tab_close_others"),
        "Tab: Close All" => t("settings.keybindings.cmd.tab_close_all"),
        "Tab: Next" => t("settings.keybindings.cmd.tab_next"),
        "Tab: Previous" => t("settings.keybindings.cmd.tab_previous"),
        "Tab: Cycle Next" => t("settings.keybindings.cmd.tab_cycle_next"),
        "Tab: Cycle Previous" => t("settings.keybindings.cmd.tab_cycle_previous"),
        "Tab: Back" => t("settings.keybindings.cmd.tab_back"),
        "Tab: Forward" => t("settings.keybindings.cmd.tab_forward"),
        "Tab: Activate 1–8" => t("settings.keybindings.cmd.tab_activate_1_8"),
        "Tab: Activate Last" => t("settings.keybindings.cmd.tab_activate_last"),
        "Session: Archive" => t("settings.keybindings.cmd.session_archive"),
        "Session: Stop" => t("settings.keybindings.cmd.session_stop"),
        "Session: Previous" => t("settings.keybindings.cmd.session_previous"),
        "Session: Next" => t("settings.keybindings.cmd.session_next"),
        "Session: Previous in Current Tab" => t("settings.keybindings.cmd.session_previous_in_tab"),
        "Session: Next in Current Tab" => t("settings.keybindings.cmd.session_next_in_tab"),
        "Project: Previous" => t("settings.keybindings.cmd.project_previous"),
        "Project: Next" => t("settings.keybindings.cmd.project_next"),
        "Project: Move Back" => t("settings.keybindings.cmd.project_move_back"),
        "Project: Move Forward" => t("settings.keybindings.cmd.project_move_forward"),
        "Pane: Close" => t("settings.keybindings.cmd.pane_close"),
        "Pane: Split Right" => t("settings.keybindings.cmd.pane_split_right"),
        "Pane: Split Down" => t("settings.keybindings.cmd.pane_split_down"),
        "Pane: Focus Left" => t("settings.keybindings.cmd.pane_focus_left"),
        "Pane: Focus Right" => t("settings.keybindings.cmd.pane_focus_right"),
        "Pane: Focus Up" => t("settings.keybindings.cmd.pane_focus_up"),
        "Pane: Focus Down" => t("settings.keybindings.cmd.pane_focus_down"),
        "Terminal: New" => t("settings.keybindings.cmd.terminal_new"),
        "Terminal: New Tab" => t("settings.keybindings.cmd.terminal_new_tab"),
        "Terminal: Toggle Dock" => t("settings.keybindings.cmd.terminal_toggle_dock"),
        "Editor: Find" => t("settings.keybindings.cmd.editor_find"),
        "Editor: Replace" => t("settings.keybindings.cmd.editor_replace"),
        _ => "其他命令",
    }
}

fn when_label(when: &'static str) -> &'static str {
    match when {
        "Always" => t("settings.keybindings.when.always"),
        "Active chat or session" => t("settings.keybindings.when.active_chat_or_session"),
        "Anywhere" => t("settings.keybindings.when.anywhere"),
        "Project with a mono" => t("settings.keybindings.when.project_with_mono"),
        "Draft session composer" => t("settings.keybindings.when.draft_session_composer"),
        "!editorFocus" => "编辑器未获得焦点时",
        "!overlay && (!textFocus || emptyComposer)" => "无浮层且未聚焦文本框或输入框为空时",
        "editorFocus" => "编辑器获得焦点时",
        "sessionBusy && !terminalFocus" => "会话忙碌且终端未获得焦点时",
        "sessionFocus && !overlay" => "会话获得焦点且无浮层时",
        _ => "其他条件",
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Binding {
    pub command: &'static str,
    pub keys: &'static str,
    pub when: &'static str,
    pub fixed: bool,
}
pub(crate) const BINDINGS: &[Binding] = &[
    Binding {
        command: "App: Settings",
        keys: "⌘,",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "App: Search",
        keys: "⌘K",
        when: "Always",
        fixed: false,
    },
    #[cfg(target_os = "macos")]
    Binding {
        command: "App: Focus Prompt",
        keys: "⌘L",
        when: "Active chat or session",
        fixed: false,
    },
    Binding {
        command: "App: Go to File",
        keys: "⌘P",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "App: Command Palette",
        keys: "⌘⇧P",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "App: Find in Files",
        keys: "⌘⇧F",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "App: Open Project",
        keys: "⌘O",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "App: New Window",
        keys: "⌘⇧N",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "App: Quick Composer",
        keys: "⌘⇧Space",
        when: "Anywhere",
        fixed: false,
    },
    Binding {
        command: "App: Toggle Sidebar",
        keys: "⌘B",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "App: Toggle Session Sidebar",
        keys: "⌘⇧B",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "App: Switch Model",
        keys: "⌘.",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "App: Toggle Mono",
        keys: "⌘I",
        when: "Project with a mono",
        fixed: false,
    },
    Binding {
        command: "Composer: Toggle Workspace",
        keys: "⌘⇧G",
        when: "Draft session composer",
        fixed: false,
    },
    Binding {
        command: "View: Reload",
        keys: "⌘⇧R",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "View: Zoom In",
        keys: "⌘+",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "View: Zoom Out",
        keys: "⌘-",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "View: Reset Zoom",
        keys: "⌘0",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Tab: New",
        keys: "⌘T",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Tab: Close Others",
        keys: "⌘⌥T",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Tab: Close All",
        keys: "⌘⇧W",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Tab: Next",
        keys: "⌘⇧]",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Tab: Previous",
        keys: "⌘⇧[",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Tab: Cycle Next",
        keys: "⌃Tab",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Tab: Cycle Previous",
        keys: "⌃⇧Tab",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Tab: Back",
        keys: "⌘[",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Tab: Forward",
        keys: "⌘]",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Tab: Activate 1–8",
        keys: "⌘1 … ⌘8",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Tab: Activate Last",
        keys: "⌘9",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Session: Archive",
        keys: "⌘⇧A",
        when: "sessionFocus && !overlay",
        fixed: false,
    },
    Binding {
        command: "Session: Stop",
        keys: "Esc",
        when: "sessionBusy && !terminalFocus",
        fixed: true,
    },
    Binding {
        command: "Session: Previous",
        keys: "⌘⇧↑",
        when: "!overlay && (!textFocus || emptyComposer)",
        fixed: false,
    },
    Binding {
        command: "Session: Next",
        keys: "⌘⇧↓",
        when: "!overlay && (!textFocus || emptyComposer)",
        fixed: false,
    },
    Binding {
        command: "Session: Previous in Current Tab",
        keys: "⌘↑",
        when: "!overlay && (!textFocus || emptyComposer)",
        fixed: false,
    },
    Binding {
        command: "Session: Next in Current Tab",
        keys: "⌘↓",
        when: "!overlay && (!textFocus || emptyComposer)",
        fixed: false,
    },
    Binding {
        command: "Project: Previous",
        keys: "⌘⇧←",
        when: "!overlay && (!textFocus || emptyComposer)",
        fixed: false,
    },
    Binding {
        command: "Project: Next",
        keys: "⌘⇧→",
        when: "!overlay && (!textFocus || emptyComposer)",
        fixed: false,
    },
    Binding {
        command: "Project: Move Back",
        keys: "⌘⌥⇧←",
        when: "!overlay && (!textFocus || emptyComposer)",
        fixed: false,
    },
    Binding {
        command: "Project: Move Forward",
        keys: "⌘⌥⇧→",
        when: "!overlay && (!textFocus || emptyComposer)",
        fixed: false,
    },
    Binding {
        command: "Pane: Close",
        keys: "⌘W",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Pane: Split Right",
        keys: "⌘D",
        when: "!editorFocus",
        fixed: false,
    },
    Binding {
        command: "Pane: Split Down",
        keys: "⌘⇧D",
        when: "!editorFocus",
        fixed: false,
    },
    Binding {
        command: "Pane: Focus Left",
        keys: "⌘⌥←",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Pane: Focus Right",
        keys: "⌘⌥→",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Pane: Focus Up",
        keys: "⌘⌥↑",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Pane: Focus Down",
        keys: "⌘⌥↓",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Terminal: New",
        keys: "⌘`",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Terminal: New Tab",
        keys: "⌘⇧`",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Terminal: Toggle Dock",
        keys: "⌘J",
        when: "Always",
        fixed: false,
    },
    Binding {
        command: "Editor: Find",
        keys: "⌘F",
        when: "editorFocus",
        fixed: false,
    },
    Binding {
        command: "Editor: Replace",
        keys: "⌘⌥F",
        when: "editorFocus",
        fixed: false,
    },
];
pub(super) fn quick_composer_label(p: &Preferences) -> String {
    p.keybindings
        .get("App: Quick Composer")
        .and_then(|s| s.clone())
        .map(|s| shortcut_label(&s))
        .unwrap_or_else(|| "⌘⇧Space".into())
}
/// A command's shortcut as shown, honoring the user's rebinding; `None`
/// once they have disabled it.
pub(crate) fn command_shortcut(p: &Preferences, command: &str) -> Option<String> {
    match p.keybindings.get(command) {
        Some(Some(s)) => Some(shortcut_label(s)),
        Some(None) => None,
        None => {
            let keys = BINDINGS.iter().find(|r| r.command == command)?.keys;
            Some(if cfg!(target_os = "macos") {
                keys.into()
            } else {
                keys.replace('⌘', "Ctrl+")
                    .replace('⇧', "Shift+")
                    .replace('⌥', "Alt+")
                    .replace('⌃', "Ctrl+")
            })
        }
    }
}
pub(crate) fn shortcut_label(shortcut: &str) -> String {
    let parts: Vec<_> = shortcut.split('-').collect();
    let mut label = String::new();
    for part in parts {
        label.push_str(&match part {
            "cmd" => "⌘".into(),
            "ctrl" => if cfg!(target_os = "macos") {
                "⌃"
            } else {
                "Ctrl+"
            }
            .into(),
            "alt" => if cfg!(target_os = "macos") {
                "⌥"
            } else {
                "Alt+"
            }
            .into(),
            "shift" => if cfg!(target_os = "macos") {
                "⇧"
            } else {
                "Shift+"
            }
            .into(),
            "space" => "空格".into(),
            "up" => "↑".into(),
            "down" => "↓".into(),
            "left" => "←".into(),
            "right" => "→".into(),
            "tab" => "Tab".into(),
            key => key.to_uppercase(),
        });
    }
    label
}
impl SettingsView {
    pub(super) fn keybindings_page(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let query = self.keybinding_query.trim().to_lowercase();
        let rows: Vec<_> = BINDINGS
            .iter()
            .filter(|r| cfg!(target_os = "macos") || r.command != "App: Quick Composer")
            .filter(|r| {
                format!(
                    "{} {} {} {} {}",
                    r.command,
                    command_label(r.command),
                    self.binding_label(r),
                    r.when,
                    when_label(r.when),
                )
                .to_lowercase()
                .contains(&query)
            })
            .copied()
            .collect();
        let count_str = rows.len().to_string();
        let action = div()
            .flex()
            .items_center()
            .gap_3()
            .child(div().text_size(px(12.)).text_color(content(0.4)).child(tf(
                if rows.len() == 1 {
                    "settings.keybindings.count_one"
                } else {
                    "settings.keybindings.count_many"
                },
                &[("count", &count_str)],
            )))
            .child(
                div()
                    .h(px(28.))
                    .w(px(176.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded_md()
                    .border_1()
                    .border_color(content(0.1))
                    .px_2()
                    .child(icon("search-01", 14.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .child(self.keybinding_filter.clone()),
                    ),
            )
            .into_any_element();
        let mut children = vec![
            div()
                .flex()
                .items_center()
                .border_b_1()
                .border_color(content(0.1))
                .bg(content(0.05))
                .px_4()
                .py_2()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(content(0.4))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .child(t("settings.keybindings.col_command")),
                )
                .child(
                    div()
                        .w(px(160.))
                        .flex_shrink_0()
                        .child(t("settings.keybindings.col_keybinding")),
                )
                .child(
                    div()
                        .w(px(112.))
                        .flex_shrink_0()
                        .child(t("settings.keybindings.col_when")),
                )
                .into_any_element(),
        ];
        if rows.is_empty() {
            children.push(super::super::widgets::note(t("settings.keybindings.empty")));
        }
        for row in rows {
            let command = row.command;
            let display_command = command_label(command);
            let recording = self.recording.as_deref() == Some(command);
            let modified = self.prefs.keybindings.contains_key(command);
            let disabled = self.prefs.keybindings.get(command) == Some(&None);
            let label = if recording {
                if self.recording_preview.is_empty() {
                    t("settings.keybindings.record").to_owned()
                } else {
                    self.recording_preview.clone()
                }
            } else {
                self.binding_label(&row)
            };
            children.push(
                div()
                    .h(px(44.))
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(content(0.05))
                    .px_4()
                    .text_size(px(12.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_color(content(if disabled { 0.45 } else { 1. }))
                            .child(display_command),
                    )
                    .child(
                        div()
                            .w(px(160.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .child(
                                div()
                                    .id(gpui::SharedString::from(format!("shortcut-{command}")))
                                    .debug_selector(move || format!("shortcut-{command}"))
                                    .role(if row.fixed { Role::Label } else { Role::Button })
                                    .aria_label(tf(
                                        "settings.keybindings.change_aria",
                                        &[("command", display_command)],
                                    ))
                                    .h(px(24.))
                                    .w(px(112.))
                                    .flex()
                                    .items_center()
                                    .truncate()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(if recording {
                                        accent_color()
                                    } else {
                                        content(0.15)
                                    })
                                    .px(px(6.))
                                    .font_family(crate::fonts::mono())
                                    .text_size(px(11.))
                                    .text_color(content(if disabled {
                                        0.35
                                    } else if row.fixed {
                                        0.6
                                    } else {
                                        0.8
                                    }))
                                    .child(label)
                                    .when(!row.fixed, |d| {
                                        d.cursor_pointer().hover(|s| s.bg(content(0.1))).on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.recording = Some(command.into());
                                                this.recording_preview.clear();
                                                this.recording_error = None;
                                                window.focus(&this.recorder_focus, cx);
                                                cx.notify();
                                            }),
                                        )
                                    }),
                            )
                            .when(modified, |d| {
                                d.child(
                                    div()
                                        .id(gpui::SharedString::from(format!("reset-{command}")))
                                        .debug_selector(move || format!("reset-shortcut-{command}"))
                                        .role(Role::Button)
                                        .aria_label(tf(
                                            "settings.keybindings.reset_aria",
                                            &[("command", display_command)],
                                        ))
                                        .p_1()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(content(0.1)))
                                        .child(icon("rotate-ccw", 14.))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.update(cx, |p| {
                                                p.keybindings.remove(command);
                                            })
                                        })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w(px(112.))
                            .flex_shrink_0()
                            .truncate()
                            .font_family(crate::fonts::mono())
                            .text_size(px(11.))
                            .text_color(content(0.4))
                            .child(when_label(row.when)),
                    )
                    .into_any_element(),
            );
        }
        if let Some(error) = &self.recording_error {
            children.push(
                div()
                    .px_4()
                    .py_2()
                    .text_size(px(11.))
                    .text_color(gpui::rgb(0xf87171))
                    .child(error.clone())
                    .into_any_element(),
            );
        }
        vec![self.group(
            None,
            true,
            t("settings.keybindings.title"),
            Some(t("settings.keybindings.desc").into()),
            Some(action),
            children,
        )]
    }
    fn binding_label(&self, row: &Binding) -> String {
        command_shortcut(&self.prefs, row.command)
            .unwrap_or_else(|| t("settings.keybindings.disabled").to_owned())
    }
    pub(in crate::settings) fn record_key(
        &mut self,
        key: &gpui::Keystroke,
        cx: &mut Context<Self>,
    ) {
        let Some(command) = self.recording.clone() else {
            return;
        };
        cx.stop_propagation();
        if key.key == "escape" || key.key == "tab" {
            self.recording = None;
            cx.notify();
            return;
        }
        if matches!(
            key.key.as_str(),
            "platform" | "control" | "alt" | "shift" | "function"
        ) {
            return;
        }
        let bare = !key.modifiers.platform
            && !key.modifiers.control
            && !key.modifiers.alt
            && !key.modifiers.shift;
        if bare && matches!(key.key.as_str(), "backspace" | "delete") {
            self.recording = None;
            self.update(cx, |p| {
                p.keybindings.insert(command, None);
            });
            return;
        }
        let shortcut = key.unparse();
        self.recording_preview = shortcut_label(&shortcut);
        if bare || (!key.modifiers.platform && !key.modifiers.control && !key.modifiers.alt) {
            self.recording_error = Some(t("settings.keybindings.error_modifier").to_owned());
            cx.notify();
            return;
        }
        if command == "Tab: Activate 1–8"
            && !matches!(
                key.key.as_str(),
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8"
            )
        {
            self.recording_error = Some(t("settings.keybindings.error_tab_number").to_owned());
            cx.notify();
            return;
        }
        if let Some(other) = BINDINGS.iter().find(|r| {
            r.command != command
                && (default_shortcuts(r).contains(&shortcut)
                    || self
                        .prefs
                        .keybindings
                        .get(r.command)
                        .and_then(|s| s.as_ref())
                        == Some(&shortcut))
        }) {
            self.recording_error = Some(tf(
                "settings.keybindings.error_conflict",
                &[("command", command_label(other.command))],
            ));
            cx.notify();
            return;
        }
        self.recording = None;
        self.recording_error = None;
        self.update(cx, |p| {
            p.keybindings.insert(command, Some(shortcut));
        });
    }
}

fn default_shortcuts(row: &Binding) -> Vec<String> {
    let shortcut = row
        .keys
        .replace(
            '⌘',
            if cfg!(target_os = "macos") {
                "cmd-"
            } else {
                "ctrl-"
            },
        )
        .replace('⌃', "ctrl-")
        .replace('⌥', "alt-")
        .replace('⇧', "shift-")
        .replace('↑', "up")
        .replace('↓', "down")
        .replace('←', "left")
        .replace('→', "right")
        .replace('+', "=")
        .to_lowercase();
    let chords = if shortcut.contains('…') {
        let prefix = shortcut.split('1').next().unwrap_or("");
        (1..=8).map(|i| format!("{prefix}{i}")).collect()
    } else {
        vec![shortcut]
    };
    chords
        .into_iter()
        .filter_map(|s| gpui::Keystroke::parse(&s).ok().map(|s| s.unparse()))
        .collect()
}
