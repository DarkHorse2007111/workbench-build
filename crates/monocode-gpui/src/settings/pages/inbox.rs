use crate::{
    i18n::t,
    settings::{SettingsEvent, SettingsView, widgets::secondary_button},
    theme::*,
};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};
impl SettingsView {
    pub(super) fn inbox_page(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut page = vec![self.project_notification_settings(cx)];
        for (id, title, description, label, hint) in [
            (
                "github",
                "GitHub",
                t("settings.inbox.github_desc"),
                t("settings.inbox.connection"),
                t("settings.inbox.github_hint"),
            ),
            (
                "gitlab",
                "GitLab",
                t("settings.inbox.gitlab_desc"),
                t("settings.inbox.connection"),
                t("settings.inbox.gitlab_hint"),
            ),
            (
                "azuredevops",
                "ADO",
                t("settings.inbox.ado_desc"),
                t("settings.inbox.connection"),
                t("settings.inbox.ado_hint"),
            ),
            (
                "jira",
                "Jira",
                t("settings.inbox.jira_desc"),
                t("settings.inbox.connection"),
                t("settings.inbox.jira_hint"),
            ),
            (
                "linear",
                "Linear",
                t("settings.inbox.linear_desc"),
                t("settings.inbox.api_key"),
                t("settings.inbox.linear_hint"),
            ),
        ] {
            let (connected, connection_label) = self
                .ctx
                .inbox_connections
                .get(id)
                .cloned()
                .unwrap_or_else(|| (false, t("settings.inbox.checking_connection").into()));
            let status = div()
                .text_size(px(12.))
                .text_color(content(if connected { 0.7 } else { 0.5 }))
                .child(connection_label)
                .into_any_element();
            let controls = if id == "github" {
                vec![
                    status,
                    secondary_button(
                        "github-installation-guide",
                        t("settings.inbox.installation_guide"),
                        false,
                        false,
                    )
                    .child(t("settings.inbox.installation_guide"))
                    .on_click(|_, _, cx| cx.open_url("https://cli.github.com/"))
                    .into_any_element(),
                    secondary_button(
                        "github-check-again",
                        t("settings.inbox.check_again"),
                        false,
                        false,
                    )
                    .child(t("settings.inbox.check_again"))
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.emit(SettingsEvent::ManageInboxProvider("github".into()))
                    }))
                    .into_any_element(),
                ]
            } else {
                let button_label = if connected {
                    t("settings.inbox.manage")
                } else {
                    t("settings.inbox.connect")
                };
                vec![
                    status,
                    secondary_button(
                        SharedString::from(format!("connect-{id}")),
                        button_label,
                        false,
                        false,
                    )
                    .child(button_label)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(SettingsEvent::ManageInboxProvider(id.into()))
                    }))
                    .into_any_element(),
                ]
            };
            let row = self.row(None, false, label, Some(hint.into()), controls);
            page.push(
                self.group(
                    Some(id),
                    false,
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icon(
                            match id {
                                "linear" => "inbox-linear",
                                "jira" => "inbox-jira",
                                "gitlab" => "inbox-gitlab",
                                "azuredevops" => "inbox-azuredevops",
                                _ => "inbox-github",
                            },
                            16.,
                        ))
                        .child(title),
                    Some(description.into()),
                    None,
                    vec![row],
                ),
            );
        }
        page
    }
}
