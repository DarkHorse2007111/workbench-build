use crate::{
    i18n::{t, tf},
    settings::{
        SettingsEvent, SettingsView,
        widgets::{note, secondary_button},
    },
    theme::*,
};
use gpui::{AnyElement, Context, Role, SharedString, div, prelude::*, px};
impl SettingsView {
    pub(super) fn archive_page(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows = vec![self.row(
            Some("show-archived"),
            true,
            t("settings.archive.show_in_sidebar"),
            Some(t("settings.archive.show_in_sidebar_desc").into()),
            vec![self.toggle(
                "show-archived",
                t("settings.archive.show_in_sidebar"),
                self.prefs.show_archived,
                false,
                cx,
                |this, on, cx| this.update(cx, |p| p.show_archived = on),
            )],
        )];
        if self.ctx.cwd.is_empty() {
            rows.push(note(t("settings.archive.open_project")));
        } else if self.ctx.archived.is_empty() {
            rows.push(note(t("settings.archive.no_conversations")));
        }
        for session in &self.ctx.archived {
            let id = session.id;
            let date = chrono::DateTime::from_timestamp_millis(
                session.updated_at.min(i64::MAX as u64) as i64,
            )
            .filter(|_| session.updated_at > 0)
            .map(|d| d.format("%-m月%-d日").to_string())
            .unwrap_or_default();
            rows.push(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .border_t_1()
                    .border_color(content(0.05))
                    .px_4()
                    .py(px(10.))
                    .child(provider_icon(&session.provider, 14.))
                    .child(
                        div()
                            .id(SharedString::from(format!("archived-session-{id}")))
                            .role(Role::Button)
                            .aria_label(session.title.clone())
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_size(px(13.))
                            .cursor_pointer()
                            .child(session.title.clone())
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(SettingsEvent::OpenSession(id))
                            })),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(content(0.35))
                            .child(date),
                    )
                    .child(
                        secondary_button(
                            SharedString::from(format!("unarchive-{id}")),
                            t("settings.archive.unarchive"),
                            false,
                            false,
                        )
                        .child(t("settings.archive.unarchive"))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(SettingsEvent::Archive(id, false))
                        })),
                    )
                    .child(
                        secondary_button(
                            SharedString::from(format!("delete-{id}")),
                            t("common.delete"),
                            true,
                            false,
                        )
                        .child(t("common.delete"))
                        .on_click(
                            cx.listener(move |_, _, _, cx| cx.emit(SettingsEvent::Delete(id))),
                        ),
                    )
                    .into_any_element(),
            );
        }
        let title = if self.ctx.cwd.is_empty() {
            t("settings.archive.conversations").to_owned()
        } else {
            tf(
                "settings.archive.archived_in",
                &[("project", &self.ctx.project_label)],
            )
        };
        let mut projects: Vec<AnyElement> = self
            .ctx
            .archived_projects
            .iter()
            .enumerate()
            .map(|(ix, (path, label))| {
                let (unarchive, delete) = (path.clone(), path.clone());
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .when(ix > 0, |d| d.border_t_1().border_color(content(0.05)))
                    .px_4()
                    .py(px(10.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(div().truncate().text_size(px(13.)).child(label.clone()))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(content(0.35))
                                    .child(path.clone()),
                            ),
                    )
                    .child(
                        secondary_button(
                            SharedString::from(format!("unarchive-project-{ix}")),
                            t("settings.archive.unarchive"),
                            false,
                            false,
                        )
                        .child(t("settings.archive.unarchive"))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(SettingsEvent::UnarchiveProject(unarchive.clone()))
                        })),
                    )
                    .child(
                        secondary_button(
                            SharedString::from(format!("delete-project-{ix}")),
                            t("common.delete"),
                            true,
                            false,
                        )
                        .child(t("common.delete"))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(SettingsEvent::DeleteProject(delete.clone()))
                        })),
                    )
                    .into_any_element()
            })
            .collect();
        if projects.is_empty() {
            projects.push(note(t("settings.archive.no_projects")));
        }
        vec![
            self.group(
                None,
                true,
                t("settings.archive.projects"),
                Some(t("settings.archive.projects_desc").into()),
                None,
                projects,
            ),
            self.group(None, false, SharedString::from(title), None, None, rows),
        ]
    }
}
