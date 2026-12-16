use crate::i18n::{t, tf};
use crate::settings::SettingsView;
use crate::{
    settings::{SettingsEvent, management::Target, widgets::icon_action},
    theme::*,
};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};
impl SettingsView {
    pub(super) fn monos_page(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.prefs.clone();
        let mut rows = vec![
            self.row(
                Some("monos-enabled"),
                true,
                t("settings.monos.show"),
                Some(t("settings.monos.show_desc").into()),
                vec![self.toggle(
                    "monos-enabled",
                    t("settings.monos.show"),
                    p.monos,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.monos = on),
                )],
            ),
            self.row(
                Some("rail-monos-pinned"),
                false,
                t("settings.monos.pin_rail"),
                Some(t("settings.monos.pin_rail_desc").into()),
                vec![self.toggle(
                    "rail-monos-pinned",
                    t("settings.monos.pin_rail"),
                    p.rail_monos_pinned,
                    !p.monos,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.rail_monos_pinned = on),
                )],
            ),
        ];
        if cfg!(target_os = "macos") {
            rows.push(self.row(
                Some("mono-menu-bar-icon"),
                false,
                t("settings.monos.menu_bar_icon"),
                Some(t("settings.monos.menu_bar_icon_desc").into()),
                vec![self.toggle(
                    "mono-menu-bar-icon",
                    t("settings.monos.menu_bar_icon"),
                    p.mono_menu_bar_icon,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.mono_menu_bar_icon = on),
                )],
            ));
        }
        let mut roster = Vec::new();
        for (ix, mono) in self.ctx.monos.clone().into_iter().enumerate() {
            let show_id = mono.id.clone();
            let show = mono.show;
            let folders = mono.folders;
            let description = match mono.projects.split_last() {
                None => t("settings.monos.no_projects").to_owned(),
                Some((last, [])) => tf("settings.monos.works_on_one", &[("project", last)]),
                Some((last, others)) => tf(
                    "settings.monos.works_on_many",
                    &[("projects", &others.join(", ")), ("last", last)],
                ),
            };
            let label = div()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .debug_selector(|| "settings-mono-mascot".into())
                        .size(px(16.))
                        .flex_shrink_0()
                        .child(crate::monos::avatar::avatar(
                            &mono.mascot,
                            mono.color,
                            "idle",
                            16.,
                            true,
                        )),
                )
                .child(
                    div()
                        .debug_selector(|| "settings-mono-name".into())
                        .min_w_0()
                        .truncate()
                        .child(mono.name.clone()),
                );
            let reset = mono.clone();
            let controls = vec![
                div()
                    .text_size(px(12.))
                    .line_height(px(20.))
                    .text_color(content(0.5))
                    .child(t("settings.monos.show_spawned_session"))
                    .into_any_element(),
                div()
                    .debug_selector(|| "settings-mono-sidebar-switch".into())
                    .flex_shrink_0()
                    .child(self.toggle(
                        "mono-sidebar-show",
                        tf("settings.monos.show_sessions_aria", &[("name", &mono.name)]),
                        show,
                        false,
                        cx,
                        move |_, on, cx| {
                            cx.emit(SettingsEvent::MonoSidebar(show_id.clone(), on, folders))
                        },
                    ))
                    .into_any_element(),
                icon_action(
                    "reset-mono",
                    tf("settings.monos.reset_aria", &[("name", &mono.name)]),
                    "rotate-ccw",
                    28.,
                    14.,
                    0.4,
                    false,
                )
                .debug_selector(|| "settings-mono-reset".into())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_management(Target::ResetMono(reset.clone()), window, cx)
                }))
                .into_any_element(),
            ];
            roster.push(
                div()
                    .id(SharedString::from(format!("settings-mono-{}", mono.id)))
                    .child(self.row(None, ix == 0, label, Some(description.into()), controls))
                    .into_any_element(),
            );
        }
        if roster.is_empty() {
            roster.push(super::super::widgets::note(t("settings.monos.empty")));
        }
        vec![
            self.group(None, true, t("settings.monos.title"), None, None, rows),
            self.group(
                Some("mono-list"),
                false,
                t("settings.monos.your_monos"),
                Some(t("settings.monos.your_monos_desc").into()),
                None,
                roster,
            ),
        ]
    }
}
