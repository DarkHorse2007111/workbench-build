//! Native counterpart of HarnessUpdateNotice.tsx. The parent positions this
//! entity in the shared top-right notification stack.
use crate::theme::*;
use gpui::{Context, EventEmitter, Render, Role, Window, div, prelude::*, px};
use monocode_core::{
    harness_updates::{self, Update},
    provider::Kind,
};
use std::collections::HashMap;

pub(crate) enum HarnessUpdatesEvent {
    Changed,
    Updated(Kind),
}
#[derive(Clone)]
enum RowState {
    Updating,
    Updated(String),
    Failed(String),
}
pub(crate) struct HarnessUpdates {
    updates: Vec<Update>,
    rows: HashMap<Kind, RowState>,
    checking: bool,
    generation: u64,
}
impl EventEmitter<HarnessUpdatesEvent> for HarnessUpdates {}
impl HarnessUpdates {
    pub(crate) fn new(hidden: Vec<String>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            updates: Vec::new(),
            rows: HashMap::new(),
            checking: false,
            generation: 0,
        };
        if harness_updates::claim_launch_check() {
            this.check_now(hidden, cx);
        }
        this
    }
    pub(crate) fn is_visible(&self) -> bool {
        !self.updates.is_empty()
    }
    fn busy(&self) -> bool {
        self.rows.values().any(|s| matches!(s, RowState::Updating))
    }
    /// Explicit refresh is permitted after the launch claim or a dismissal.
    pub(crate) fn check_now(&mut self, hidden: Vec<String>, cx: &mut Context<Self>) {
        if self.checking || self.busy() {
            return;
        }
        self.checking = true;
        self.generation += 1;
        let generation = self.generation;
        let work = cx
            .background_executor()
            .spawn(async move { harness_updates::find_updates(&hidden) });
        cx.spawn(async move |this, cx| {
            let updates = work.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.checking = false;
                this.updates = updates;
                this.rows.clear();
                cx.emit(HarnessUpdatesEvent::Changed);
                cx.notify();
            });
        })
        .detach();
    }
    pub(crate) fn dismiss(&mut self, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.generation += 1;
        self.checking = false;
        self.updates.clear();
        self.rows.clear();
        cx.emit(HarnessUpdatesEvent::Changed);
        cx.notify();
    }
    fn start(&mut self, targets: Vec<Update>, cx: &mut Context<Self>) {
        for update in targets {
            let kind = update.harness;
            if matches!(
                self.rows.get(&kind),
                Some(RowState::Updating | RowState::Updated(_))
            ) {
                continue;
            }
            self.rows.insert(kind, RowState::Updating);
            let work = cx
                .background_executor()
                .spawn(async move { harness_updates::run_update(&update) });
            cx.spawn(async move |this, cx| {
                let result = work.await;
                let _ = this.update(cx, |this, cx| {
                    let state = match result {
                        Ok(version) => {
                            cx.emit(HarnessUpdatesEvent::Updated(kind));
                            RowState::Updated(version)
                        }
                        Err(error) => RowState::Failed(error),
                    };
                    this.rows.insert(kind, state);
                    cx.emit(HarnessUpdatesEvent::Changed);
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }
}
impl Render for HarnessUpdates {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.is_visible() {
            return div().into_any_element();
        }
        let busy = self.busy();
        let pending = self
            .updates
            .iter()
            .filter(|u| {
                !matches!(
                    self.rows.get(&u.harness),
                    Some(RowState::Updating | RowState::Updated(_))
                )
            })
            .cloned()
            .collect::<Vec<_>>();
        let updated = self
            .rows
            .values()
            .any(|s| matches!(s, RowState::Updated(_)));
        let mut header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(content(0.1))
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(if self.updates.len() == 1 {
                        crate::i18n::t("notifications.harness_updates.available_one")
                    } else {
                        crate::i18n::t("notifications.harness_updates.available_many")
                    }),
            );
        if pending.len() > 1 {
            header = header.child(
                div()
                    .id("update-all-harnesses")
                    .role(Role::Button)
                    .aria_label(crate::i18n::t("notifications.harness_updates.update_all"))
                    .cursor_pointer()
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(6.))
                    .text_size(px(11.))
                    .text_color(content(0.7))
                    .hover(|s| s.bg(content(0.1)))
                    .on_click(cx.listener(move |this, _, _, cx| this.start(pending.clone(), cx)))
                    .child(crate::i18n::t("notifications.harness_updates.update_all")),
            );
        }
        header = header.child(
            div()
                .id("dismiss-harness-updates")
                .role(Role::Button)
                .aria_label(crate::i18n::t("notifications.harness_updates.dismiss_aria"))
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .text_color(content(if busy { 0.16 } else { 0.4 }))
                .when(!busy, |el| {
                    el.cursor_pointer()
                        .hover(|s| s.bg(content(0.1)))
                        .on_click(cx.listener(|this, _, _, cx| this.dismiss(cx)))
                })
                .child(icon("x", 12.)),
        );
        let mut panel = div().relative().child(header);
        for update in &self.updates {
            let state = self.rows.get(&update.harness);
            let mut line = div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(provider_icon(update.harness.id(), 16.))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(13.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(update.harness.label()),
                );
            if let Some(RowState::Updated(version)) = state {
                line = line.child(
                    div()
                        .text_size(px(11.))
                        .text_color(gpui::rgb(0x34d399))
                        .child(crate::i18n::tf(
                            "notifications.harness_updates.updated_to",
                            &[("version", version)],
                        )),
                );
            } else {
                let updating = matches!(state, Some(RowState::Updating));
                let target = update.clone();
                line = line
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_family("monospace")
                            .text_color(content(0.5))
                            .child(format!("{} → {}", update.installed, update.latest)),
                    )
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!(
                                "update-harness-{}",
                                update.harness.id()
                            )))
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(content(0.1))
                            .text_size(px(11.))
                            .opacity(if updating { 0.6 } else { 1. })
                            .when(!updating, |el| {
                                el.cursor_pointer().hover(|s| s.bg(content(0.15))).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.start(vec![target.clone()], cx)
                                    }),
                                )
                            })
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .when(updating, |el| {
                                el.child(crate::pulse::looping(
                                    "harness-update-spinner",
                                    std::time::Duration::from_secs(1),
                                    crate::pulse::Rate::Smooth,
                                    move |delta| {
                                        icon("loader", 12.).with_transformation(
                                            gpui::Transformation::rotate(gpui::percentage(delta)),
                                        )
                                    },
                                ))
                            })
                            .child(if updating {
                                crate::i18n::t("notifications.harness_updates.updating")
                            } else if matches!(state, Some(RowState::Failed(_))) {
                                crate::i18n::t("common.retry")
                            } else {
                                crate::i18n::t("notifications.harness_updates.update")
                            }),
                    );
            }
            let mut row = div()
                .px(px(12.))
                .py(px(10.))
                .border_b_1()
                .border_color(content(0.1))
                .child(line);
            if let Some(RowState::Failed(error)) = state {
                row = row.child(
                    div()
                        .mt(px(6.))
                        .text_size(px(11.))
                        .text_color(gpui::rgb(0xfca5a5))
                        .child(localize_error(error)),
                );
            }
            panel = panel.child(row);
        }
        super::surface::glass_frame()
            .id("harness-update-notice")
            .role(Role::Status)
            .aria_label(crate::i18n::t("notifications.harness_updates.aria"))
            .child(
                panel.child(
                    div()
                        .px(px(12.))
                        .py(px(8.))
                        .text_size(px(11.))
                        .text_color(content(0.5))
                        .child(if updated {
                            crate::i18n::t("notifications.harness_updates.footer_updated")
                        } else {
                            crate::i18n::t("notifications.harness_updates.footer_hint")
                        }),
                ),
            )
            .into_any_element()
    }
}

fn localize_error(error: &str) -> String {
    match error {
        "No updater for harness" => {
            return crate::i18n::t("notifications.harness_updates.error_no_updater").to_owned();
        }
        "CLI could not be resolved" => {
            return crate::i18n::t("notifications.harness_updates.error_cli_not_found").to_owned();
        }
        "Update failed" => {
            return crate::i18n::t("notifications.harness_updates.error_update_failed").to_owned();
        }
        "CLI command timed out" => {
            return crate::i18n::t("notifications.harness_updates.error_timed_out").to_owned();
        }
        _ => {}
    }
    if let Some(rest) = error.strip_prefix("Still on ") {
        if let Some(installed) = rest.strip_suffix(" after updating.") {
            return crate::i18n::tf(
                "notifications.harness_updates.error_still_on",
                &[("installed", installed)],
            );
        }
        if let Some((installed, tail)) = rest.split_once(" after updating (") {
            let latest = tail
                .strip_prefix("local Homebrew Cask index does not have ")
                .or_else(|| tail.strip_prefix("Homebrew Cask has not published "))
                .and_then(|s| s.strip_suffix(" yet)."));
            if let Some(latest) = latest {
                return crate::i18n::tf(
                    "notifications.harness_updates.error_homebrew_stale",
                    &[("installed", installed), ("latest", latest)],
                );
            }
        }
    }
    crate::i18n::message_label(error).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localizes_harness_update_errors_and_preserves_external_diagnostics() {
        assert_eq!(
            localize_error(
                "Still on 0.177.4 after updating (local Homebrew Cask index does not have 0.178.0 yet)."
            ),
            "更新后仍为 0.177.4（本地 Homebrew Cask 索引尚未同步到 0.178.0）。"
        );
        assert_eq!(
            localize_error("Still on 0.177.4 after updating."),
            "更新后仍为 0.177.4。"
        );
        assert_eq!(
            localize_error("CLI command timed out"),
            "更新超时，请稍后重试。"
        );
        assert_eq!(
            localize_error("CLI could not be resolved"),
            "找不到对应的 CLI 可执行文件。"
        );
        assert_eq!(
            localize_error("No updater for harness"),
            "此智能体工具暂不支持自动更新。"
        );
        assert_eq!(localize_error("Update failed"), "更新失败。");
        assert_eq!(
            localize_error("Error: permission denied"),
            "Error: permission denied"
        );
    }
}
