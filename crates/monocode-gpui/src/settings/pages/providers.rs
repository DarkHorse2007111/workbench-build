use crate::{
    i18n::{t, tf},
    settings::{
        ModelChoice, SettingsView,
        widgets::{note, secondary_button},
    },
    theme::*,
};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};
use monocode_core::provider::Kind;
impl SettingsView {
    pub(super) fn providers_page(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.prefs.clone();
        let accounts = if let Some(center) = crate::accounts::get(cx) {
            center.update(cx, |center, cx| {
                center.mask_emails = p.mask_emails;
                center.show_remaining = p.show_remaining_usage;
                for kind in monocode_core::accounts::PROVIDERS {
                    center.load_provider(kind, false, cx);
                }
                center.settings_rows(cx)
            })
        } else {
            vec![note(t("settings.providers.accounts_load_note"))]
        };
        let usage = vec![
            self.row(
                Some("show-remaining-usage"),
                true,
                t("settings.providers.show_remaining_usage.title"),
                Some(t("settings.providers.show_remaining_usage.desc").into()),
                vec![self.toggle(
                    "show-remaining-usage",
                    t("settings.providers.show_remaining_usage.title"),
                    p.show_remaining_usage,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.show_remaining_usage = on),
                )],
            ),
            self.row(
                Some("mask-emails"),
                false,
                t("settings.providers.mask_emails.title"),
                Some(t("settings.providers.mask_emails.desc").into()),
                vec![self.toggle(
                    "mask-emails",
                    t("settings.providers.mask_emails.title"),
                    p.mask_emails,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.mask_emails = on),
                )],
            ),
        ];
        let mut options = vec![(
            "global".into(),
            SharedString::from(t("settings.providers.scope_global")),
            Some(icon("globe", 14.).into_any_element()),
        )];
        options.extend(self.ctx.projects.iter().map(|(path, label)| {
            (
                path.clone(),
                SharedString::from(label.clone()),
                Some(icon("folder", 14.).into_any_element()),
            )
        }));
        let scope = self.provider_scope.clone();
        let action = self.select(
            "provider-scope",
            t("settings.providers.scope_label"),
            &scope,
            options,
            None,
            cx,
            |this, value, cx| {
                this.provider_scope = value;
                cx.notify();
            },
        );
        let binaries = self.discovery.binaries.clone();
        let mut clis = Vec::new();
        for (index, kind) in Kind::ALL.into_iter().enumerate() {
            let installed = binaries
                .iter()
                .find(|(k, _)| *k == kind)
                .and_then(|(_, p)| p.as_ref());
            let project = if scope == "global" {
                None
            } else {
                p.project_providers.get(&scope)
            };
            let selected = project
                .and_then(|p| p.provider.as_deref())
                .or(p.default_provider.as_deref())
                == Some(kind.id());
            let globally_hidden = p.hidden_providers.iter().any(|id| id == kind.id());
            let locked = scope != "global" && globally_hidden;
            let visible = !globally_hidden
                && !project.is_some_and(|p| p.hidden.iter().any(|id| id == kind.id()));
            let models = self
                .ctx
                .catalogs
                .get(kind.id())
                .cloned()
                .unwrap_or_default();
            let selected_model = project
                .and_then(|p| p.models.get(kind.id()))
                .or(p.default_models.get(kind.id()))
                .cloned()
                .or_else(|| models.first().map(|m| m.0.clone()));
            let label = div()
                .flex()
                .items_center()
                .gap_2()
                .child(provider_icon(kind.id(), 16.))
                .child(kind.label())
                .child({
                    let slot = self
                        .binary_anchors
                        .borrow_mut()
                        .entry(kind)
                        .or_default()
                        .clone();
                    secondary_button(
                        SharedString::from(format!("binary-{}", kind.id())),
                        tf(
                            "settings.providers.show_cli_details",
                            &[("provider", kind.label())],
                        ),
                        false,
                        false,
                    )
                    .relative()
                    .size_6()
                    .p_0()
                    .justify_center()
                    .child(slot.probe())
                    .child(icon("folder-open", 14.))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_management(
                            super::super::management::Target::Cli(kind),
                            window,
                            cx,
                        )
                    }))
                })
                .child(
                    div()
                        .rounded_full()
                        .bg(content(0.1))
                        .px(px(6.))
                        .py(px(2.))
                        .text_size(px(10.))
                        .text_color(content(0.6))
                        .child(if installed.is_some() {
                            t("settings.providers.installed")
                        } else {
                            t("settings.providers.not_installed")
                        }),
                );
            let mut controls = vec![
                secondary_button(
                    SharedString::from(format!("default-provider-{}", kind.id())),
                    if selected {
                        t("settings.providers.default")
                    } else {
                        t("settings.providers.use_by_default")
                    },
                    false,
                    selected || selected_model.is_none() || installed.is_none(),
                )
                .child(if selected {
                    t("settings.providers.default")
                } else {
                    t("settings.providers.use_by_default")
                })
                .when(
                    !selected && selected_model.is_some() && installed.is_some(),
                    |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            let scope = this.provider_scope.clone();
                            this.update(cx, |p| {
                                if scope == "global" {
                                    p.default_provider = Some(kind.id().into());
                                } else {
                                    p.project_providers.entry(scope).or_default().provider =
                                        Some(kind.id().into());
                                }
                            })
                        }))
                    },
                )
                .into_any_element(),
            ];
            if let Some(model) = &selected_model {
                controls.insert(
                    0,
                    self.select(
                        kind.id(),
                        kind.label(),
                        model,
                        models
                            .iter()
                            .map(|(id, name)| (id.clone(), SharedString::from(name.clone()), None))
                            .collect(),
                        None,
                        cx,
                        move |this, model, cx| {
                            let scope = this.provider_scope.clone();
                            this.update(cx, |p| {
                                if scope == "global" {
                                    p.default_models.insert(kind.id().into(), model);
                                } else {
                                    p.project_providers
                                        .entry(scope)
                                        .or_default()
                                        .models
                                        .insert(kind.id().into(), model);
                                }
                            });
                        },
                    ),
                );
            }
            if installed.is_some() {
                controls.push(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(content(0.5))
                                .child(if locked {
                                    t("settings.providers.hidden_globally")
                                } else {
                                    t("settings.providers.show_in_picker")
                                }),
                        )
                        .child(self.toggle(
                            kind.id(),
                            t("settings.providers.show_in_picker_aria"),
                            visible,
                            locked,
                            cx,
                            move |this, on, cx| {
                                let scope = this.provider_scope.clone();
                                this.update(cx, |p| {
                                    let hidden = if scope == "global" {
                                        &mut p.hidden_providers
                                    } else {
                                        &mut p.project_providers.entry(scope).or_default().hidden
                                    };
                                    hidden.retain(|id| id != kind.id());
                                    if !on {
                                        hidden.push(kind.id().into());
                                    }
                                })
                            },
                        ))
                        .into_any_element(),
                );
            }
            let description = installed
                .map(|_| {
                    let count = models.len().to_string();
                    if models.len() == 1 {
                        tf("settings.providers.models_available_one", &[("count", &count)])
                    } else {
                        tf("settings.providers.models_available_many", &[("count", &count)])
                    }
                })
                .unwrap_or_else(|| kind.unavailable_hint());
            clis.push(self.row(None, index == 0, label, Some(description.into()), controls));
        }
        if self.discovery_loading {
            clis.insert(0, note(t("settings.providers.checking_clis")));
        }
        // Any installed harness that can write one-off text, with the models
        // its sessions have listed; the harness default when none are loaded.
        let mut background = vec![(
            "auto".to_owned(),
            SharedString::from(t("settings.providers.background_auto")),
            None::<AnyElement>,
        )];
        for kind in Kind::ALL {
            let installed = binaries.iter().any(|(k, p)| *k == kind && p.is_some());
            if !installed || !monocode_core::session_title::supports(kind) {
                continue;
            }
            match self.ctx.catalogs.get(kind.id()).filter(|m| !m.is_empty()) {
                Some(models) => background.extend(models.iter().map(|(id, name)| {
                    (
                        format!("{}:{id}", kind.id()),
                        SharedString::from(format!("{} · {name}", kind.label())),
                        Some(provider_icon(kind.id(), 14.).into_any_element()),
                    )
                })),
                None => background.push((
                    format!("{}:", kind.id()),
                    SharedString::from(format!(
                        "{} · {}",
                        kind.label(),
                        t("settings.providers.default_model")
                    )),
                    Some(provider_icon(kind.id(), 14.).into_any_element()),
                )),
            }
        }
        let background_value = p
            .background_model
            .as_ref()
            .map(|c| format!("{}:{}", c.provider, c.model.as_deref().unwrap_or_default()))
            .unwrap_or_else(|| "auto".into());
        if !background.iter().any(|(v, _, _)| *v == background_value) {
            // A saved pick whose catalog is not loaded keeps its own label.
            let choice = p.background_model.clone().unwrap_or(ModelChoice {
                provider: String::new(),
                model: None,
            });
            background.push((
                background_value.clone(),
                SharedString::from(format!(
                    "{} · {}",
                    Kind::from_id(&choice.provider).label(),
                    choice
                        .model
                        .as_deref()
                        .unwrap_or(t("settings.providers.default_model"))
                )),
                Some(provider_icon(&choice.provider, 14.).into_any_element()),
            ));
        }
        let background = vec![self.row(
            Some("background-model"),
            true,
            t("settings.providers.background_model.title"),
            Some(t("settings.providers.background_model.desc").into()),
            vec![self.select(
                "background-model",
                t("settings.providers.background_model.title"),
                &background_value,
                background,
                Some(240.),
                cx,
                |this, value, cx| {
                    this.update(cx, |p| {
                        p.background_model = value.split_once(':').map(|(provider, model)| {
                            ModelChoice {
                                provider: provider.into(),
                                model: (!model.is_empty()).then(|| model.into()),
                            }
                        });
                    })
                },
            )],
        )];
        let advanced = vec![
            self.row(
                Some("idle-agents"),
                true,
                t("settings.providers.idle_agents.title"),
                Some(t("settings.providers.idle_agents.desc").into()),
                vec![self.segmented(
                    "idle-agents",
                    t("settings.providers.idle_agents.title"),
                    &p.idle_agents.to_string(),
                    &[
                        ("0", t("settings.providers.idle_agents.none")),
                        ("1", "1"),
                        ("2", "2"),
                        ("3", "3"),
                        ("5", "5"),
                    ],
                    cx,
                    |this, value, cx| {
                        if let Ok(value) = value.parse() {
                            this.update(cx, |p| p.idle_agents = value)
                        }
                    },
                )],
            ),
            self.row(
                Some("claude-hooks"),
                false,
                t("settings.providers.claude_hooks.title"),
                Some(t("settings.providers.claude_hooks.desc").into()),
                vec![self.toggle(
                    "claude-hooks",
                    t("settings.providers.claude_hooks.title"),
                    p.claude_hooks,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.claude_hooks = on),
                )],
            ),
            self.row(
                Some("claude-entrypoint"),
                false,
                t("settings.providers.claude_entrypoint.title"),
                Some(t("settings.providers.claude_entrypoint.desc").into()),
                vec![self.toggle(
                    "claude-entrypoint",
                    t("settings.providers.claude_entrypoint.aria"),
                    p.claude_entrypoint,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.claude_entrypoint = on),
                )],
            ),
        ];
        vec![
            self.group(
                Some("provider-accounts"),
                true,
                t("settings.providers.group.accounts"),
                Some(t("settings.providers.group.accounts_desc").into()),
                Some(self.refresh_button(
                    "refresh-provider-accounts",
                    t("settings.providers.refresh"),
                    cx,
                )),
                accounts,
            ),
            self.group(
                None,
                false,
                t("settings.providers.group.usage_privacy"),
                None,
                None,
                usage,
            ),
            self.group(
                Some("agent-clis"),
                false,
                t("settings.providers.group.agent_clis"),
                Some(t("settings.providers.group.agent_clis_desc").into()),
                Some(action),
                clis,
            ),
            self.group(
                None,
                false,
                t("settings.providers.group.background_tasks"),
                Some(t("settings.providers.group.background_tasks_desc").into()),
                None,
                background,
            ),
            self.group(
                None,
                false,
                t("settings.providers.group.advanced"),
                None,
                None,
                advanced,
            ),
        ]
    }
}
