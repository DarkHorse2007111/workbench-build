use crate::{
    i18n::{t, tf},
    settings::{
        SettingsView,
        management::Target,
        widgets::{note, secondary_button},
    },
    theme::*,
};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};
impl SettingsView {
    pub(super) fn worktrees_page(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let project = self.project_picker(cx);
        let ready = !self.discovery_loading
            && self.discovery.worktrees.error.is_none()
            && !self.discovery.worktrees.main.is_empty();
        let mut page = vec![
            div()
                .relative()
                .child(self.reveal_probe("project-worktrees"))
                .flex()
                .items_center()
                .gap_1()
                .child(project)
                .child(
                    secondary_button(
                        "create-settings-worktree",
                        t("settings.worktrees.create"),
                        false,
                        !ready,
                    )
                    .child(icon("plus", 12.))
                    .child(t("settings.worktrees.create"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if ready {
                            this.open_management(Target::Worktree, window, cx);
                        }
                    })),
                )
                .into_any_element(),
            div()
                .mt_4()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(content(0.5))
                        .child(t("settings.worktrees.desc")),
                )
                .child(self.refresh_button(
                    "refresh-settings-worktrees",
                    t("settings.worktrees.refresh"),
                    cx,
                ))
                .into_any_element(),
        ];
        if self.selected_project.is_empty() {
            page.push(note(t("settings.worktrees.add_project")));
        } else if self.discovery_loading {
            page.push(note(t("settings.worktrees.loading")));
        } else if let Some(error) = &self.discovery.worktrees.error {
            page.push(
                div()
                    .id("settings-page-error")
                    .mt_4()
                    .role(gpui::Role::Alert)
                    .text_size(px(12.))
                    .text_color(gpui::rgb(0xf87171))
                    .child(error.clone())
                    .into_any_element(),
            );
        } else if self.discovery.worktrees.trees.is_empty() {
            page.push(
                div()
                    .mt_4()
                    .rounded_xl()
                    .border_1()
                    .border_color(content(0.1))
                    .px_4()
                    .py_8()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(icon("folder-tree", 20.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child(t("settings.worktrees.empty_title")),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(content(0.5))
                            .child(t("settings.worktrees.empty_desc")),
                    )
                    .into_any_element(),
            );
        } else {
            let trees = self.discovery.worktrees.trees.clone();
            page.push(
                div()
                    .mt_4()
                    .rounded_xl()
                    .border_1()
                    .border_color(content(0.1))
                    .overflow_hidden()
                    .children(trees.into_iter().enumerate().map(|(ix, tree)| {
                        let t_info = &tree.tree;
                        let path = std::path::PathBuf::from(&t_info.path);
                        let count = self
                            .ctx
                            .sessions
                            .iter()
                            .filter(|(_, p, _)| {
                                monocode_core::files::is_equal_or_inside(p, &t_info.path)
                            })
                            .count();
                        let status = if t_info.missing {
                            t("settings.worktrees.status_missing")
                        } else if tree.dirty == Some(true) {
                            t("settings.worktrees.status_dirty")
                        } else if tree.dirty == Some(false) {
                            t("settings.worktrees.status_clean")
                        } else {
                            t("settings.worktrees.status_unavailable")
                        };
                        let blocked = tree.locked || t_info.branch.is_none();
                        let count_str = count.to_string();
                        let mut meta = vec![
                            tf(
                                if count == 1 {
                                    "settings.worktrees.sessions_one"
                                } else {
                                    "settings.worktrees.sessions_many"
                                },
                                &[("count", &count_str)],
                            ),
                            status.to_owned(),
                        ];
                        if tree.unpushed > 0 {
                            let unpushed_str = tree.unpushed.to_string();
                            meta.push(tf(
                                if tree.unpushed == 1 {
                                    "settings.worktrees.unpushed_one"
                                } else {
                                    "settings.worktrees.unpushed_many"
                                },
                                &[("count", &unpushed_str)],
                            ));
                        }
                        if tree.locked {
                            meta.push(t("settings.worktrees.locked").to_owned());
                        }
                        let target_name = t_info
                            .branch
                            .as_deref()
                            .unwrap_or_else(|| t("settings.worktrees.worktree"));
                        div()
                            .p_4()
                            .flex()
                            .items_start()
                            .gap_3()
                            .border_b_1()
                            .border_color(content(0.1))
                            .child(icon("folder-tree", 16.))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .child(
                                                path.file_name()
                                                    .unwrap_or_default()
                                                    .to_string_lossy()
                                                    .into_owned(),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .mt_1()
                                            .text_size(px(11.))
                                            .text_color(content(0.4))
                                            .child(t_info.path.clone()),
                                    )
                                    .child(
                                        div()
                                            .mt_2()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_size(px(11.))
                                            .text_color(content(0.55))
                                            .child(icon("git-branch", 12.))
                                            .child(
                                                t_info
                                                    .branch
                                                    .as_ref()
                                                    .map(|b| {
                                                        tf(
                                                            "settings.worktrees.current_branch",
                                                            &[("branch", b)],
                                                        )
                                                    })
                                                    .unwrap_or_else(|| {
                                                        let commit: String =
                                                            t_info.head.chars().take(7).collect();
                                                        tf(
                                                            "settings.worktrees.detached_at",
                                                            &[("commit", &commit)],
                                                        )
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .mt_2()
                                            .text_size(px(11.))
                                            .text_color(content(0.55))
                                            .child(meta.join(" · ")),
                                    ),
                            )
                            .child(
                                secondary_button(
                                    SharedString::from(format!("reveal-tree-{ix}")),
                                    tf("settings.worktrees.reveal_aria", &[("target", target_name)]),
                                    false,
                                    t_info.missing,
                                )
                                .child(icon("folder-open", 16.))
                                .on_click(move |_, _, cx| cx.reveal_path(&path)),
                            )
                            .child(
                                secondary_button(
                                    SharedString::from(format!("delete-tree-{ix}")),
                                    tf("settings.worktrees.delete_aria", &[("target", target_name)]),
                                    false,
                                    blocked,
                                )
                                .child(icon("trash", 16.))
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        if !blocked {
                                            this.open_management(
                                                Target::DeleteTree(tree.clone()),
                                                window,
                                                cx,
                                            );
                                        }
                                    },
                                )),
                            )
                    }))
                    .into_any_element(),
            );
        }
        if ready {
            let root = self.discovery.worktrees.default_root.display().to_string();
            page.push(note(tf(
                "settings.worktrees.default_root",
                &[("path", &root)],
            )));
        }
        page
    }
}
