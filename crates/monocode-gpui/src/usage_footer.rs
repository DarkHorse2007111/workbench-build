use crate::i18n::{t, tf, usage as display};
use crate::{
    popover::{Anchor, AnchorSlot, Side, popover},
    theme::*,
};
use gpui::{
    App, Context, FocusHandle, FontWeight, KeyBinding, Role, Window, actions, div, prelude::*, px,
    rgb,
};
#[cfg(test)]
use monocode_core::usage::{FetchError, Snapshot};
use monocode_core::{provider::Kind, usage};
use std::time::{Duration, Instant};

mod resets;

actions!(usage_footer, [DismissUsage, ToggleUsage, RefreshUsage]);
pub(crate) fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", DismissUsage, Some("UsageDetails")),
        KeyBinding::new("enter", ToggleUsage, Some("UsageChip")),
        KeyBinding::new("space", ToggleUsage, Some("UsageChip")),
        KeyBinding::new("enter", RefreshUsage, Some("UsageRefresh")),
        KeyBinding::new("space", RefreshUsage, Some("UsageRefresh")),
    ]);
}

use crate::accounts::{Cached as CachedUsage, Key};

fn index(kind: Kind) -> usize {
    match kind {
        Kind::Codex => 0,
        Kind::Claude => 1,
        _ => {
            2 + Kind::ALL
                .iter()
                .filter(|k| !matches!(k, Kind::Codex | Kind::Claude))
                .position(|k| *k == kind)
                .unwrap()
        }
    }
}

/// Its own cached surface: clock ticks and probe completions don't rebuild chat.
pub(crate) struct UsageFooter {
    kind: Kind,
    key: Key,
    project: String,
    session: Option<i64>,
    show_accounts: bool,
    confirm_reset: Option<String>,
    _accounts_observation: Option<gpui::Subscription>,
    _account_events: Option<gpui::Subscription>,
    cache: [CachedUsage; Kind::ALL.len()],
    anchor: AnchorSlot,
    trigger: FocusHandle,
    refresh_focus: FocusHandle,
    details: FocusHandle,
    previous_focus: Option<FocusHandle>,
    open: bool,
    /// UsageFooter's `footer` variant: the classic layout's bordered strip.
    classic: bool,
    show_remaining: bool,
    _clock: gpui::Task<()>,
}
impl UsageFooter {
    pub(crate) fn context(
        &mut self,
        kind: Kind,
        profile: monocode_core::accounts::Profile,
        model: Option<&str>,
        project: String,
        session: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        let key = Key::new(kind, profile, model);
        let remote_changed = self.is_remote() != project.starts_with("remote://");
        if self.open && (self.project != project || self.session != session) {
            self.open = false;
            self.show_accounts = false;
            self.confirm_reset = None;
            cx.notify();
        }
        self.project = project;
        self.session = session;
        if self.key != key || remote_changed {
            self.kind = kind;
            self.key = key;
            self.open = false;
            self.show_accounts = false;
            self.confirm_reset = None;
            self.cache[index(kind)] = Default::default();
            self.refresh(false, cx);
            cx.notify();
        }
    }
    fn is_remote(&self) -> bool {
        self.project.starts_with("remote://")
    }
    #[cfg(test)]
    pub(crate) fn new(kind: Kind, cx: &mut Context<Self>) -> Self {
        Self::for_project(kind, String::new(), cx)
    }
    pub(crate) fn for_project(kind: Kind, project: String, cx: &mut Context<Self>) -> Self {
        let clock = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(30))
                    .await;
                if this
                    .update(cx, |this, cx| {
                        // Paused while Monocode is in the background; the
                        // shared center catches up when a window reactivates.
                        if !this.is_remote() && crate::pulse::app_active(cx) {
                            this.refresh(false, cx);
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        let observation = crate::accounts::get(cx).map(|center| {
            cx.observe(&center, |this, center, cx| {
                if !this.is_remote() {
                    if let Some(state) = center.read(cx).usage.get(&this.key).cloned() {
                        this.cache[index(this.kind)] = state;
                    }
                    cx.notify();
                }
            })
        });
        let mut this = Self {
            _account_events: crate::accounts::get(cx).map(|center| {
                cx.subscribe(
                    &center,
                    |_this, center, event: &crate::accounts::AccountEvent, cx| {
                        let modal_auth =
                            matches!(event, crate::accounts::AccountEvent::AuthStarted)
                                && center.read(cx).has_modal_auth();
                        if modal_auth
                            || matches!(
                                event,
                                crate::accounts::AccountEvent::Select { .. }
                                    | crate::accounts::AccountEvent::PickerDismiss
                                    | crate::accounts::AccountEvent::Manage
                            )
                        {
                            cx.spawn(async move |this, cx| {
                                let _ =
                                    this.update_in(cx, |this, window, cx| this.dismiss(window, cx));
                            })
                            .detach();
                        }
                    },
                )
            }),
            kind,
            key: Key::new(kind, Default::default(), None),
            project,
            session: None,
            show_accounts: false,
            confirm_reset: None,
            _accounts_observation: observation,
            cache: Default::default(),
            anchor: AnchorSlot::default(),
            trigger: cx.focus_handle(),
            refresh_focus: cx.focus_handle(),
            details: cx.focus_handle(),
            previous_focus: None,
            open: false,
            classic: false,
            show_remaining: false,
            _clock: clock,
        };
        this.refresh(false, cx);
        this
    }
    pub(crate) fn set_remaining(&mut self, remaining: bool, cx: &mut Context<Self>) {
        if self.show_remaining != remaining {
            self.show_remaining = remaining;
            cx.notify();
        }
    }
    fn bar_values(&self, w: &usage::Window, now: i64) -> (f64, f32) {
        let used = w.used_at(now);
        (
            used,
            self.display_percent(used).clamp(0., 100.) as f32 / 100.,
        )
    }

    fn display_percent(&self, used: f64) -> f64 {
        if self.show_remaining {
            100. - used
        } else {
            used
        }
    }
    pub(crate) fn set_classic(&mut self, classic: bool, cx: &mut Context<Self>) {
        if self.classic != classic {
            self.classic = classic;
            cx.notify();
        }
    }
    #[cfg(test)]
    pub(crate) fn provider(&mut self, kind: Kind, cx: &mut Context<Self>) {
        if self.kind != kind {
            self.kind = kind;
            self.key = Key::new(kind, Default::default(), None);
            self.open = false;
            self.refresh(false, cx);
            cx.notify();
        }
    }
    fn refresh(&mut self, force: bool, cx: &mut Context<Self>) {
        if self.is_remote() {
            return;
        }
        if let Some(center) = crate::accounts::get(cx) {
            let key = self.key.clone();
            center.update(cx, |center, cx| center.refresh(key.clone(), force, cx));
            if let Some(state) = center.read(cx).usage.get(&key).cloned() {
                self.cache[index(self.kind)] = state;
            }
            cx.notify();
            return;
        }
        if cfg!(test) {
            return;
        }
        let slot = index(self.kind);
        let state = &mut self.cache[slot];
        let reset = state.snapshot.as_ref().is_some_and(|s| {
            s.windows.iter().any(|w| {
                w.resets_at
                    .is_some_and(|at| at > s.updated_at && at <= usage::now_ms())
            })
        });
        let interval = usage::refresh_interval_secs(self.kind, reset);
        if state.fetching
            || (!force && state.in_backoff(Instant::now()))
            || (!force
                && state
                    .attempted
                    .is_some_and(|at| at.elapsed() < Duration::from_secs(interval)))
        {
            return;
        }
        if force {
            state.next_allowed = None;
        }
        state.fetching = true;
        state.attempted = Some(Instant::now());
        let kind = self.kind;
        let work = cx
            .background_executor()
            .spawn(async move { usage::fetch(kind) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                // Store by the requested provider, even if the user changed tabs.
                this.cache[slot].complete(result);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    #[cfg(test)]
    pub(crate) fn kind(&self) -> Kind {
        self.kind
    }
    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_remote() {
            return;
        }
        if self.open {
            self.dismiss(window, cx);
        } else {
            self.previous_focus = window.focused(cx).filter(|f| *f != self.trigger);
            self.open = true;
            self.show_accounts = false;
            if let Some(center) = crate::accounts::get(cx) {
                let kind = self.kind;
                let key = self.key.clone();
                center.update(cx, |center, cx| {
                    if center
                        .reset_actions
                        .get(&key)
                        .is_some_and(|a| !a.applying() && a.row.is_none())
                    {
                        center.reset_actions.remove(&key);
                    }
                    center.hide_emails();
                    center.load_provider(kind, false, cx);
                    if kind.subscription_usage() {
                        center.refresh_if_stale(key, Duration::from_secs(30), cx);
                    }
                });
            }
            window.focus(&self.details, cx);
            cx.notify();
        }
    }
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.confirm_reset = None;
        window.focus(self.previous_focus.as_ref().unwrap_or(&self.trigger), cx);
        cx.notify();
    }
    fn login_view(&self, cx: &App) -> bool {
        let state = &self.cache[index(self.kind)];
        monocode_core::accounts::login_arguments(
            self.kind,
            monocode_core::accounts::AuthAction::SignIn,
        )
        .is_some()
            && state.snapshot.as_ref().is_none_or(|s| s.windows.is_empty())
            && (state.error.as_ref().is_some_and(|e| e.unavailable)
                || crate::accounts::get(cx).is_some_and(|center| {
                    center
                        .read(cx)
                        .has_footer_auth(self.kind, &self.key.profile.id)
                }))
    }
    fn account_label(&self, cx: &App) -> String {
        crate::accounts::get(cx)
            .and_then(|center| {
                let accounts = center.read(cx);
                accounts
                    .book
                    .list(self.kind)
                    .into_iter()
                    .find(|a| a.id == self.key.profile.id)
                    .map(|a| accounts.display_name(&a).to_owned())
            })
            .unwrap_or_else(|| t("usage.removed_account").into())
    }
    /// React's AccountSwitchRow, above the sign-in panel.
    fn account_row(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let label = self.account_label(cx);
        div()
            .id("usage-switch-account")
            .role(Role::Button)
            .aria_label(tf("usage.switch_from", &[("account", &label)]))
            .h_8()
            .px(px(10.))
            .rounded_lg()
            .bg(content(0.045))
            .border_1()
            .border_color(content(0.06))
            .hover(|s| s.bg(content(0.08)))
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_2()
            .text_size(px(11.))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(content(0.4))
                    .child(t("usage.switch")),
            )
            .child(icon("chevron-right", 12.).text_color(content(0.35)))
            .on_click(cx.listener(|this, _, window, cx| this.open_accounts(window, cx)))
            .into_any_element()
    }
    fn details(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.show_accounts
            && let Some(center) = crate::accounts::get(cx)
        {
            let kind = self.kind;
            let selected = self.key.profile.id.clone();
            let project = self.project.clone();
            let session = self.session;
            let weak = cx.weak_entity();
            let picker = center.update(cx, |center, cx| {
                center.picker(
                    kind,
                    &selected,
                    &project,
                    session,
                    move |window, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.show_accounts = false;
                            window.focus(&this.details, cx);
                            cx.notify();
                        });
                    },
                    cx,
                )
            });
            return div()
                .id("footer-account-picker")
                .role(Role::Dialog)
                .aria_label(t("usage.choose_account"))
                .track_focus(&self.details)
                .key_context("UsageDetails")
                .on_action(
                    cx.listener(|this, _: &DismissUsage, window, cx| this.dismiss(window, cx)),
                )
                .child(picker)
                .into_any_element();
        }

        if self.login_view(cx)
            && let Some(center) = crate::accounts::get(cx)
        {
            let panel = center.update(cx, |center, cx| {
                center.footer_auth_panel(self.kind, &self.key.profile.id, cx)
            });
            return div()
                .id("usage-details-content")
                .role(Role::Dialog)
                .aria_label(tf("usage.details", &[("provider", self.kind.label())]))
                .track_focus(&self.details)
                .key_context("UsageDetails")
                .on_action(
                    cx.listener(|this, _: &DismissUsage, window, cx| this.dismiss(window, cx)),
                )
                .flex()
                .flex_col()
                .when(monocode_core::accounts::supports_accounts(self.kind), |d| {
                    d.child(div().px(px(10.)).pt(px(10.)).child(self.account_row(cx)))
                })
                .child(panel)
                .into_any_element();
        }
        let state = &self.cache[index(self.kind)];
        let now = usage::now_ms();
        let updated = match &state.snapshot {
            Some(snapshot) if snapshot.updated_at > 0 => {
                match (now - snapshot.updated_at).max(0) / 60_000 {
                    0 => t("usage.updated_now").to_owned(),
                    minutes @ 1..60 => {
                        tf("usage.updated_minutes", &[("count", &minutes.to_string())])
                    }
                    minutes => tf(
                        "usage.updated_hours",
                        &[("count", &(minutes / 60).to_string())],
                    ),
                }
            }
            _ => t("usage.rate_details").into(),
        };
        let windows = state.snapshot.iter().flat_map(|s| &s.windows);
        let has_windows = state
            .snapshot
            .as_ref()
            .is_some_and(|s| !s.windows.is_empty());
        div()
            .id("usage-details-content")
            .role(Role::Dialog)
            .aria_label(tf("usage.details", &[("provider", self.kind.label())]))
            .track_focus(&self.details)
            .key_context("UsageDetails")
            .on_action(cx.listener(|this, _: &DismissUsage, window, cx| {
                this.dismiss(window, cx);
            }))
            .flex()
            .flex_col()
            .text_size(px(11.))
            .text_color(content(1.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .px_1()
                    .pt(px(2.))
                    .pb(px(10.))
                    .child(
                        div()
                            .size_7()
                            .flex_shrink_0()
                            .rounded_lg()
                            .bg(content(0.06))
                            .border_1()
                            .border_color(content(0.07))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(provider_icon(self.kind.id(), 16.)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(16.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(tf("usage.title", &[("provider", self.kind.label())])),
                            )
                            .child(
                                div()
                                    .mt(px(2.))
                                    .text_size(px(10.))
                                    .line_height(px(16.))
                                    .text_color(content(0.4))
                                    .child(updated),
                            )
                            .when(monocode_core::accounts::supports_accounts(self.kind), |d| {
                                d.child(self.account_line(cx))
                            }),
                    )
                    .when(state.fetching, |d| {
                        d.child(
                            div()
                                .mt(px(2.))
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_size(px(10.))
                                .text_color(content(0.4))
                                .child(icon("refresh", 10.).text_color(content(0.4)))
                                .child(t("usage.updating")),
                        )
                    }),
            )
            .when(
                state.error.is_some() && (has_windows || self.has_banked_resets()),
                |d| {
                    d.child(
                        div()
                            .mb_2()
                            .rounded_lg()
                            .px(px(10.))
                            .py_2()
                            .bg(gpui::rgba(0xfbbf241a))
                            .text_size(px(10.))
                            .line_height(px(16.))
                            .text_color(rgb(0xfcd34d))
                            .child(t("usage.stale")),
                    )
                },
            )
            .when(!has_windows && !self.has_banked_resets(), |d| {
                let loading = state.fetching || (state.snapshot.is_none() && state.error.is_none());
                d.child(
                    div()
                        .rounded_lg()
                        .bg(content(0.04))
                        .border_1()
                        .border_color(content(0.06))
                        .px_3()
                        .py_4()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(content(0.65))
                                .child(if loading {
                                    t("usage.loading")
                                } else if state.error.as_ref().is_some_and(|e| e.unavailable) {
                                    t("inbox.status.not_connected")
                                } else {
                                    t("usage.unavailable")
                                }),
                        )
                        .children(state.error.as_ref().map(|error| {
                            div()
                                .mt_1()
                                .max_w(px(240.))
                                .text_center()
                                .text_size(px(10.))
                                .line_height(px(16.))
                                .text_color(content(0.4))
                                .child(display::error(&error.message))
                        })),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(windows.map(|w| self.window_card(w, now))),
            )
            .children(
                state
                    .snapshot
                    .as_ref()
                    .and_then(|s| s.extra_usage_balance)
                    .map(|balance| {
                        div()
                            .mt(px(6.))
                            .rounded_lg()
                            .bg(content(0.045))
                            .border_1()
                            .border_color(content(0.06))
                            .px_3()
                            .py(px(10.))
                            .flex()
                            .justify_between()
                            .items_baseline()
                            .gap_3()
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(content(0.65))
                                    .child(t("usage.extra_balance")),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(format!("${balance:.2}")),
                            )
                    }),
            )
            .children(self.suggestion(cx))
            .children(self.banked_resets(cx))
            .into_any()
    }
    /// The active account under the title: "Default account Pro · email ›".
    fn account_line(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let kind = self.kind;
        let id = self.key.profile.id.clone();
        let center = crate::accounts::get(cx);
        let label = self.account_label(cx);
        let subtitle = center
            .and_then(|center| center.update(cx, |center, cx| center.subtitle(kind, &id, cx)));
        div()
            .id("usage-switch-account")
            .role(Role::Button)
            .aria_label(tf("usage.switch_provider", &[("provider", kind.label())]))
            .mt_1()
            .ml(px(-4.))
            .max_w_full()
            .px_1()
            .py(px(2.))
            .rounded_sm()
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(10.))
            .text_color(content(0.55))
            .cursor_pointer()
            .hover(|s| s.bg(content(0.1)))
            .child(
                div()
                    .max_w(gpui::relative(0.6))
                    .flex_shrink_0()
                    .truncate()
                    .child(label),
            )
            .children(subtitle.map(|d| d.text_color(content(0.35))))
            .child(icon("chevron-right", 10.).text_color(content(0.55)))
            .on_click(cx.listener(|this, _, window, cx| this.open_accounts(window, cx)))
            .into_any_element()
    }
    fn open_accounts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm_reset = None;
        self.show_accounts = true;
        if let Some(center) = crate::accounts::get(cx) {
            center.update(cx, |center, cx| {
                center.open_picker(
                    self.kind,
                    &self.key.profile.id,
                    &self.project,
                    self.session,
                    window,
                    cx,
                )
            });
        }
        cx.notify();
    }
    fn window_card(&self, w: &usage::Window, now: i64) -> gpui::Div {
        let used = card_used(w, now);
        let shown = self.display_percent(used);
        let label = window_card_title(w);
        div()
            .rounded_lg()
            .bg(content(0.045))
            .border_1()
            .border_color(content(0.06))
            .px_3()
            .py(px(10.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_baseline()
                    .gap_3()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(content(0.65))
                            .child(label),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .font_weight(FontWeight::MEDIUM)
                            .child(display::percent(shown, self.show_remaining)),
                    ),
            )
            .child(
                div()
                    .mt_2()
                    .h(px(6.))
                    .w_full()
                    .rounded_full()
                    .bg(content(0.1))
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(gpui::relative(shown as f32 / 100.))
                            .rounded_full()
                            .bg(usage_color(used)),
                    ),
            )
            .child(
                div()
                    .mt(px(6.))
                    .flex()
                    .justify_between()
                    .gap_3()
                    .text_size(px(10.))
                    .line_height(px(16.))
                    .text_color(content(0.4))
                    .child(display::percent(100. - shown, !self.show_remaining))
                    .child(div().truncate().child(display::reset_label(w, now))),
            )
    }
    fn suggestion(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let center = crate::accounts::get(cx)?;
        let account = center
            .read(cx)
            .suggestion(self.kind, &self.key.profile.id)?;
        let kind = self.kind;
        let project = self.project.clone();
        let session = self.session;
        let (status, exhausted, label) = {
            let center = center.read(cx);
            (
                center.status(kind, &account.id),
                center.status(kind, &self.key.profile.id).tone == crate::accounts::Tone::Exhausted,
                center.display_name(&account).to_owned(),
            )
        };
        Some(
            div()
                .mt_2()
                .rounded_lg()
                .bg(content(0.045))
                .border_1()
                .border_color(content(0.06))
                .px_3()
                .py(px(10.))
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(10.))
                                .line_height(px(16.))
                                .text_color(content(0.45))
                                .child(if exhausted {
                                    t("usage.exhausted_switch")
                                } else {
                                    t("usage.low_switch")
                                }),
                        )
                        .child(
                            div()
                                .mt(px(2.))
                                .flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(label),
                                )
                                .child(
                                    crate::accounts::ui::status_label(&status).text_size(px(10.)),
                                ),
                        ),
                )
                .child(
                    crate::settings::widgets::primary_button(
                        "switch-suggested-account",
                        t("accounts.switch_account"),
                        false,
                    )
                    .h_7()
                    .flex_shrink_0()
                    .px(px(10.))
                    .rounded_md()
                    .text_size(px(11.))
                    .child(t("usage.switch"))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        center.update(cx, |center, cx| {
                            center.choose(kind, account.id.clone(), project.clone(), session, cx)
                        });
                    })),
                )
                .into_any_element(),
        )
    }
}
fn window_card_title(w: &usage::Window) -> String {
    let period = match w.minutes {
        1_440 => t("usage.daily").to_owned(),
        10_080 => t("usage.weekly").to_owned(),
        43_200 => t("usage.monthly").to_owned(),
        300 => t("usage.five_hour").to_owned(),
        _ => tf(
            "usage.other_limit",
            &[("period", &display::compact(&w.label()))],
        ),
    };
    match w.group.as_deref().map(str::trim).filter(|g| !g.is_empty()) {
        Some(group) => format!("{group} · {period}"),
        None => period,
    }
}

use crate::accounts::ui::bar_color as usage_color;

/// Mini progress bar shared by the usage footer chip and inline model-picker badges.
pub(crate) fn mini_bar(used: f64, width_ratio: f32) -> gpui::Div {
    div()
        .w(px(32.))
        .h(px(4.))
        .flex_shrink_0()
        .rounded_full()
        .bg(content(0.1))
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(gpui::relative(width_ratio.clamp(0., 1.)))
                .rounded_full()
                .bg(usage_color(used)),
        )
}

/// Identifies which cached subscription quota entry a model row displays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QuotaTarget {
    pub kind: Kind,
    pub profile: monocode_core::accounts::Profile,
    pub model: Option<String>,
    pub model_name: Option<String>,
}
impl QuotaTarget {
    pub(crate) fn new(
        kind: Kind,
        profile: monocode_core::accounts::Profile,
        model: Option<String>,
        model_name: Option<String>,
    ) -> Self {
        Self {
            kind,
            profile,
            model,
            model_name,
        }
    }
    pub(crate) fn key(&self) -> Key {
        Key::new(self.kind, self.profile.clone(), self.model.as_deref())
    }
}

/// Whether `monocode_core::usage::fetch_for` can report subscription usage for this choice.
pub(crate) fn supports_quota(kind: Kind, model: Option<&str>) -> bool {
    match kind {
        Kind::Claude | Kind::Codex | Kind::Antigravity | Kind::Devin | Kind::OpenCode => true,
        Kind::Pi => {
            let model = model.unwrap_or("").trim_start_matches("pi:");
            model.starts_with("anthropic/") || model.starts_with("openai-codex/")
        }
        _ => false,
    }
}

/// Trigger cache-respecting background usage refreshes for `targets`.
/// Delegates to `Accounts::refresh(..., false, cx)`, reusing fresh cache entries,
/// deduplicating in-flight requests, and honoring backoff windows.
pub(crate) fn refresh_quota_targets(
    targets: impl IntoIterator<Item = QuotaTarget>,
    cx: &mut App,
) {
    let Some(center) = crate::accounts::get(cx) else {
        return;
    };
    let mut keys = Vec::new();
    for target in targets {
        if !supports_quota(target.kind, target.model.as_deref()) {
            continue;
        }
        let key = target.key();
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    if keys.is_empty() {
        return;
    }
    center.update(cx, |center, cx| {
        for key in keys {
            center.refresh(key, false, cx);
        }
    });
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum InlineQuota {
    Loading,
    Ready {
        used: f64,
        remaining: f64,
        percent_text: String,
        countdown_text: String,
        aria: String,
    },
    Unavailable,
}

fn is_third_party_antigravity_model(model_id: Option<&str>, model_name: Option<&str>) -> bool {
    let mut text = String::new();
    if let Some(id) = model_id {
        text.push_str(id);
        text.push(' ');
    }
    if let Some(name) = model_name {
        text.push_str(name);
    }
    let low = text.to_ascii_lowercase();
    if low.contains("gemini") {
        return false;
    }
    low.contains("claude")
        || low.contains("opus")
        || low.contains("sonnet")
        || low.contains("haiku")
        || low.contains("gpt")
        || low.contains("openai")
        || low.contains("codex")
}

fn compact_reset_text(w: &usage::Window, now: i64) -> String {
    match w.resets_at {
        None => display::compact(&w.label()),
        Some(at) if at <= now => t("settings.accounts.reset_due").into(),
        Some(at) => display::compact(&usage::duration(at - now)),
    }
}

fn primary_window<'a>(
    kind: Kind,
    model_id: Option<&str>,
    model_name: Option<&str>,
    windows: &'a [usage::Window],
    now: i64,
) -> Option<&'a usage::Window> {
    let candidates: Vec<&usage::Window> = if kind == Kind::Antigravity {
        if is_third_party_antigravity_model(model_id, model_name) {
            let third_party: Vec<_> = windows
                .iter()
                .filter(|w| w.group.is_some() && !w.is_gemini())
                .collect();
            if !third_party.is_empty() {
                third_party
            } else {
                windows.iter().filter(|w| w.group.is_none()).collect()
            }
        } else {
            let gemini: Vec<_> = windows.iter().filter(|w| w.is_gemini()).collect();
            if !gemini.is_empty() {
                gemini
            } else {
                // A third-party-only snapshot says nothing about Gemini.
                windows.iter().filter(|w| w.group.is_none()).collect()
            }
        }
    } else {
        windows.iter().collect()
    };
    if candidates.is_empty() {
        return None;
    }
    // If any window in the group is exhausted, surface the blocking reset window.
    if let Some(exhausted) = candidates
        .iter()
        .copied()
        .filter(|w| w.used_at(now) >= 100.)
        .max_by_key(|w| (w.resets_at.unwrap_or(i64::MAX), w.minutes))
    {
        return Some(exhausted);
    }
    let session = candidates
        .iter()
        .copied()
        .min_by_key(|w| (w.minutes != 300, w.minutes))?;
    // If another window in the same group is critically low (>= 80% used) and
    // tighter than the session window, surface it so the user sees the real bottleneck.
    let tightest = candidates
        .iter()
        .copied()
        .max_by(|a, b| a.used_at(now).total_cmp(&b.used_at(now)))?;
    if tightest.used_at(now) >= 80. && tightest.used_at(now) > session.used_at(now) {
        Some(tightest)
    } else {
        Some(session)
    }
}

pub(crate) fn resolve_inline_quota(
    target: &QuotaTarget,
    state: Option<&CachedUsage>,
    now: i64,
) -> Option<InlineQuota> {
    if !supports_quota(target.kind, target.model.as_deref()) {
        return None;
    }
    let state = state?;
    if let Some(snapshot) = &state.snapshot {
        let w = primary_window(
            target.kind,
            target.model.as_deref(),
            target.model_name.as_deref(),
            &snapshot.windows,
            now,
        )?;
        let used = w.used_at(now);
        let remaining = (100. - used).clamp(0., 100.);
        let percent_text = display::percent(remaining, true);
        let countdown_text = compact_reset_text(w, now);
        let aria = format!("{percent_text} · {}", display::reset_label(w, now));
        return Some(InlineQuota::Ready {
            used,
            remaining,
            percent_text,
            countdown_text,
            aria,
        });
    }
    if state.fetching {
        return Some(InlineQuota::Loading);
    }
    if state.error.is_some() && target.kind.subscription_usage() {
        return Some(InlineQuota::Unavailable);
    }
    None
}

pub(crate) struct RenderedQuota {
    pub element: gpui::AnyElement,
    pub aria: String,
}

pub(crate) fn render_inline_quota(target: &QuotaTarget, cx: &App) -> Option<RenderedQuota> {
    if !supports_quota(target.kind, target.model.as_deref()) {
        return None;
    }
    let center = crate::accounts::get(cx)?;
    let key = target.key();
    let state = center.read(cx).usage.get(&key);
    let quota = resolve_inline_quota(target, state, usage::now_ms())?;
    Some(match quota {
        InlineQuota::Loading => RenderedQuota {
            aria: t("usage.loading").into(),
            element: div()
                .flex_shrink_0()
                .text_size(px(10.))
                .line_height(px(14.))
                .text_color(content(0.35))
                .child("···")
                .into_any_element(),
        },
        InlineQuota::Unavailable => RenderedQuota {
            aria: t("usage.unavailable").into(),
            element: div()
                .flex_shrink_0()
                .text_size(px(10.))
                .line_height(px(14.))
                .text_color(content(0.3))
                .child("—")
                .into_any_element(),
        },
        InlineQuota::Ready {
            used,
            remaining,
            percent_text,
            countdown_text,
            aria,
        } => {
            let percent_color: gpui::Hsla = if used >= 90. {
                rgb(0xf87171).into()
            } else if used >= 80. {
                rgb(0xfbbf24).into()
            } else {
                content(0.6)
            };
            RenderedQuota {
                aria,
                element: div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(10.))
                    .line_height(px(14.))
                    .child(mini_bar(used, remaining as f32 / 100.))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(percent_color)
                            .when(used >= 90., |d| d.font_weight(FontWeight::MEDIUM))
                            .child(percent_text),
                    )
                    .child(
                        div()
                            .max_w(px(76.))
                            .truncate()
                            .text_color(content(0.4))
                            .child(format!("· {countdown_text}")),
                    )
                    .into_any_element(),
            }
        }
    })
}

fn footer_bar_window(kind: Kind, windows: &[usage::Window]) -> Option<&usage::Window> {
    windows.iter().min_by_key(|w| {
        (
            kind == Kind::Antigravity && !w.is_gemini(),
            w.minutes != 300,
        )
    })
}

fn footer_label_windows(kind: Kind, windows: &[usage::Window]) -> Vec<&usage::Window> {
    if kind == Kind::Antigravity {
        usage::compact_windows(windows)
    } else {
        windows.iter().collect()
    }
}

impl Render for UsageFooter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.is_remote() {
            return div().id("usage-footer").w_full();
        }
        let state = &self.cache[index(self.kind)];
        let now = usage::now_ms();
        let label = if let Some(snapshot) = &state.snapshot {
            footer_label_windows(self.kind, &snapshot.windows)
                .into_iter()
                .map(|w| {
                    format!(
                        "{:.0}% {}",
                        self.display_percent(w.used_at(now)),
                        display::compact(&w.countdown(now))
                    )
                })
                .collect::<Vec<_>>()
                .join(" · ")
        } else if state.fetching || state.error.is_none() {
            "···".into()
        } else if state.error.as_ref().is_some_and(|e| e.unavailable) {
            t("inbox.status.not_connected").into()
        } else {
            t("usage.unavailable").into()
        };
        let description = state
            .snapshot
            .as_ref()
            .map(|s| {
                s.windows
                    .iter()
                    .map(|w| {
                        let percent = display::percent(
                            self.display_percent(w.used_at(now)),
                            self.show_remaining,
                        );
                        let reset = display::reset_label(w, now);
                        match w.group.as_deref().map(str::trim).filter(|g| !g.is_empty()) {
                            Some(group) => format!("{group} · {percent} · {reset}"),
                            None => format!("{percent} · {reset}"),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" · ")
            })
            .or_else(|| state.error.as_ref().map(|e| display::error(&e.message)))
            .unwrap_or_else(|| t("usage.loading").into());
        let fetching = state.fetching;
        let bar = state
            .snapshot
            .as_ref()
            .and_then(|s| footer_bar_window(self.kind, &s.windows))
            .map(|w| self.bar_values(w, now));
        let weak = cx.weak_entity();
        let classic = self.classic;
        div()
            .id("usage-footer")
            .role(Role::Group)
            .aria_label(t("usage.provider_usage"))
            .h(px(if classic { 28. } else { 30. }))
            .w_full()
            .flex_shrink_0()
            .when(!classic, |d| d.pb(px(2.)))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(11.))
            .text_color(content(0.55))
            .child(
                div()
                    .id("usage-provider-chip")
                    .role(Role::Button)
                    .aria_label(tf("usage.details", &[("provider", self.kind.label())]))
                    .aria_description(description)
                    .track_focus(&self.trigger)
                    .key_context("UsageChip")
                    .tab_index(0)
                    .relative()
                    .h(px(20.))
                    .map(|d| {
                        if classic {
                            d.mx(px(-4.)).px(px(4.)).rounded_md()
                        } else {
                            d.px(px(8.)).rounded_full()
                        }
                    })
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .hover(|s| s.bg(content(0.1)).text_color(content(1.)))
                    .child(self.anchor.probe())
                    .child(provider_icon(self.kind.id(), 12.))
                    .when_some(bar, |d, (used, width)| d.child(mini_bar(used, width)))
                    .child(label)
                    .on_click(cx.listener(|this, _, window, cx| this.toggle(window, cx)))
                    .on_action(
                        cx.listener(|this, _: &ToggleUsage, window, cx| this.toggle(window, cx)),
                    ),
            )
            .child(
                div()
                    .id("refresh-usage")
                    .role(Role::Button)
                    .aria_label(t("usage.refresh"))
                    .track_focus(&self.refresh_focus)
                    .tab_index(0)
                    .key_context("UsageRefresh")
                    .map(|d| {
                        if classic {
                            d.size(px(18.)).rounded_md()
                        } else {
                            d.size(px(20.)).ml(px(-4.)).rounded_full()
                        }
                    })
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .opacity(if fetching { 0.5 } else { 1. })
                    .when(!fetching, |d| d.hover(|s| s.bg(content(0.1))))
                    .child(icon("refresh", 12.))
                    .on_click(cx.listener(|this, _, _, cx| this.refresh(true, cx)))
                    .on_action(cx.listener(|this, _: &RefreshUsage, _, cx| this.refresh(true, cx))),
            )
            .when(self.open, |d| {
                d.child(
                    popover("usage-details", Anchor::Slot(self.anchor.clone()))
                        .side(Side::Top)
                        .gap(7.)
                        .width(if self.show_accounts { 340. } else { 300. })
                        .max_height(460.)
                        .padding(if !self.show_accounts && self.login_view(cx) {
                            0.
                        } else {
                            10.
                        })
                        .on_dismiss(move |window, cx| {
                            let _ = weak.update(cx, |this, cx| this.dismiss(window, cx));
                        })
                        .child(self.details(cx)),
                )
            })
    }
}

/// A detail card's usage: a window whose reset already passed shows as
/// fresh (0%) until the next fetch, like the footer meters.
fn card_used(w: &usage::Window, now: i64) -> f64 {
    w.used_at(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit(group: Option<&str>, minutes: u64, used_percent: f64) -> usage::Window {
        usage::Window {
            group: group.map(String::from),
            minutes,
            used_percent,
            resets_at: Some(10),
        }
    }

    #[test]
    fn footer_prefers_session_without_reordering_plain_labels() {
        let windows = [limit(None, 10_080, 95.), limit(None, 300, 5.)];
        for kind in [Kind::Codex, Kind::Claude] {
            assert_eq!(footer_bar_window(kind, &windows), Some(&windows[1]));
            assert_eq!(
                footer_label_windows(kind, &windows),
                vec![&windows[0], &windows[1]]
            );
            assert_eq!(footer_bar_window(kind, &windows[..1]), Some(&windows[0]));
        }
    }

    #[test]
    fn antigravity_footer_prioritizes_gemini_then_falls_back() {
        let kind = Kind::Antigravity;
        let windows = [
            limit(Some("Claude and GPT models"), 10_080, 100.),
            limit(Some("Gemini Models"), 10_080, 15.),
            limit(Some("GEMINI Models"), 300, 2.),
        ];
        assert_eq!(footer_bar_window(kind, &windows), Some(&windows[2]));
        assert_eq!(
            footer_label_windows(kind, &windows),
            vec![&windows[2], &windows[1]]
        );
        let other = limit(Some("Other"), 300, 8.);
        let fallback = [windows[0].clone(), other, windows[1].clone()];
        assert_eq!(footer_bar_window(kind, &fallback), Some(&fallback[2]));
        assert_eq!(footer_bar_window(kind, &fallback[..2]), Some(&fallback[1]));
        assert_eq!(footer_label_windows(kind, &fallback[..2]).len(), 2);
        assert!(footer_bar_window(kind, &[]).is_none());
    }

    #[gpui::test]
    fn remote_footer_never_references_local_usage_even_with_the_same_provider(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(|cx| {
            let db = monocode_core::store::Store::open(std::path::Path::new(":memory:")).unwrap();
            crate::accounts::install(std::sync::Arc::new(std::sync::Mutex::new(db)), cx);
            let center = crate::accounts::get(cx).unwrap();
            let remote = "remote://env/home/code";
            let footer = cx.new(|cx| UsageFooter::for_project(Kind::Codex, remote.into(), cx));
            footer.update(cx, |footer, cx| {
                footer.refresh(true, cx);
                assert!(center.read(cx).usage.is_empty());
                footer.context(
                    Kind::Codex,
                    Default::default(),
                    None,
                    "/local".into(),
                    Some(1),
                    cx,
                );
                assert!(center.read(cx).usage.contains_key(&footer.key));
                center.update(cx, |center, _| center.usage.clear());
                footer.open = true;
                footer.context(
                    Kind::Codex,
                    Default::default(),
                    None,
                    remote.into(),
                    Some(2),
                    cx,
                );
                assert!(!footer.open);
                footer.refresh(false, cx);
                assert!(center.read(cx).usage.is_empty());
            });
        });
    }

    #[gpui::test]
    fn bar_width_tracks_remaining_and_reset(cx: &mut gpui::TestAppContext) {
        let footer = cx.update(|cx| cx.new(|cx| UsageFooter::new(Kind::Codex, cx)));
        footer.update(cx, |footer, _| {
            let w = limit(None, 300, 2.);
            footer.show_remaining = false;
            assert_eq!(footer.bar_values(&w, 9), (2., 0.02));
            assert_eq!(footer.bar_values(&w, 10), (0., 0.));
            footer.show_remaining = true;
            assert_eq!(footer.bar_values(&w, 9), (2., 0.98));
            assert_eq!(footer.bar_values(&w, 10), (0., 1.));
        });
    }

    #[gpui::test]
    fn details_open_with_keyboard_escape_restores_focus_and_provider_caches_stay_separate(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(bind);
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| UsageFooter::new(Kind::Codex, cx))
            })
            .unwrap()
        });
        window
            .update(cx, |footer, w, cx| {
                footer.cache[0].complete(Ok(Snapshot {
                    windows: vec![usage::Window {
                        used_percent: 28.,
                        group: None,
                        minutes: 300,
                        resets_at: None,
                    }],
                    updated_at: usage::now_ms(),
                    ..Default::default()
                }));
                w.focus(&footer.trigger, cx);
            })
            .unwrap();
        cx.refresh().unwrap();
        cx.simulate_keystrokes(window.into(), "enter");
        cx.run_until_parked();
        window
            .update(cx, |footer, w, cx| {
                assert!(footer.open);
                assert!(footer.details.is_focused(w));
                cx.notify();
            })
            .unwrap();
        cx.simulate_keystrokes(window.into(), "escape");
        cx.run_until_parked();
        window
            .update(cx, |footer, w, cx| {
                assert!(!footer.open);
                assert!(footer.trigger.is_focused(w));
                footer.provider(Kind::Claude, cx);
                assert!(footer.cache[index(footer.kind)].snapshot.is_none());
                // A late Codex response belongs to Codex, while Claude stays in view.
                footer.cache[0].complete(Ok(Snapshot {
                    windows: vec![usage::Window {
                        used_percent: 42.,
                        group: None,
                        minutes: 300,
                        resets_at: None,
                    }],
                    updated_at: usage::now_ms(),
                    ..Default::default()
                }));
                assert!(footer.cache[index(footer.kind)].snapshot.is_none());
                footer.provider(Kind::Codex, cx);
                assert_eq!(
                    footer.cache[0].snapshot.as_ref().unwrap().windows[0].used_percent,
                    42.
                );
            })
            .unwrap();
    }
    #[test]
    fn failed_refresh_keeps_snapshot_but_sign_out_clears_it() {
        let mut state = CachedUsage {
            snapshot: Some(Snapshot::default()),
            fetching: true,
            ..Default::default()
        };
        state.complete(Err(FetchError::failed("Offline")));
        assert!(state.snapshot.is_some());
        assert!(!state.fetching);
        state.complete(Err(FetchError::unavailable("Signed out")));
        assert!(state.snapshot.is_none());
        state.complete(Ok(Snapshot::default()));
        assert!(state.error.is_none());
    }

    #[test]
    fn grouped_windows_prefix_group_name_while_codex_and_claude_stay_unchanged() {
        let plain_5h = usage::Window {
            used_percent: 25.,
            group: None,
            minutes: 300,
            resets_at: None,
        };
        let plain_wk = usage::Window {
            used_percent: 50.,
            group: None,
            minutes: 10_080,
            resets_at: None,
        };
        assert_eq!(window_card_title(&plain_5h), t("usage.five_hour"));
        assert_eq!(window_card_title(&plain_wk), t("usage.weekly"));

        let gemini_5h = usage::Window {
            used_percent: 12.,
            group: Some("Gemini Models".into()),
            minutes: 300,
            resets_at: None,
        };
        let third_party_wk = usage::Window {
            used_percent: 100.,
            group: Some("Claude and GPT models".into()),
            minutes: 10_080,
            resets_at: None,
        };
        assert_eq!(
            window_card_title(&gemini_5h),
            format!("Gemini Models · {}", t("usage.five_hour"))
        );
        assert_eq!(
            window_card_title(&third_party_wk),
            format!("Claude and GPT models · {}", t("usage.weekly"))
        );
    }

    #[test]
    fn detail_cards_do_not_keep_showing_a_window_that_already_reset() {
        let window = usage::Window {
            used_percent: 100.,
            group: None,
            minutes: 300,
            resets_at: Some(1_000),
        };
        assert_eq!(card_used(&window, 999), 100.);
        assert_eq!(card_used(&window, 1_000), 0.);
        assert_eq!(card_used(&window, 5_000), 0.);
    }

    #[test]
    fn supports_quota_matches_subscription_providers_and_pi_billing() {
        for kind in [
            Kind::Claude,
            Kind::Codex,
            Kind::Antigravity,
            Kind::Devin,
            Kind::OpenCode,
        ] {
            assert!(supports_quota(kind, None), "{kind:?} should support quota");
        }
        assert!(supports_quota(Kind::Pi, Some("anthropic/claude-opus-4-6")));
        assert!(supports_quota(Kind::Pi, Some("pi:anthropic/claude-sonnet-4-6")));
        assert!(supports_quota(Kind::Pi, Some("openai-codex/gpt-5")));
        assert!(!supports_quota(Kind::Pi, None));
        assert!(!supports_quota(Kind::Pi, Some("google/gemini-2.5-pro")));
        for kind in [Kind::Cursor, Kind::Grok, Kind::Omp, Kind::Fx, Kind::Hermes] {
            assert!(!supports_quota(kind, Some("any")), "{kind:?} has no quota");
        }
    }

    #[test]
    fn inline_quota_resolves_antigravity_groups_per_model() {
        let now = 1_000_000;
        let snapshot = Snapshot {
            windows: vec![
                usage::Window {
                    group: Some("Gemini Models".into()),
                    minutes: 300,
                    used_percent: 25.,
                    resets_at: Some(now + 2 * 3_600_000),
                },
                usage::Window {
                    group: Some("Gemini Models".into()),
                    minutes: 10_080,
                    used_percent: 40.,
                    resets_at: Some(now + 4 * 86_400_000),
                },
                usage::Window {
                    group: Some("Claude and GPT models".into()),
                    minutes: 10_080,
                    used_percent: 92.,
                    resets_at: Some(now + 3 * 86_400_000),
                },
            ],
            updated_at: now,
            ..Default::default()
        };
        let state = CachedUsage {
            snapshot: Some(snapshot),
            ..Default::default()
        };
        let gemini = QuotaTarget::new(
            Kind::Antigravity,
            Default::default(),
            Some("gemini-4-neon".into()),
            Some("Gemini 4 Neon".into()),
        );
        let Some(InlineQuota::Ready {
            remaining,
            percent_text,
            countdown_text,
            aria,
            ..
        }) = resolve_inline_quota(&gemini, Some(&state), now)
        else {
            panic!("expected ready Gemini quota");
        };
        assert_eq!(remaining, 75.);
        assert_eq!(percent_text, "剩余 75%");
        assert_eq!(countdown_text, "2小时");
        assert!(aria.contains("剩余 75%") && aria.contains("后重置"));

        let claude_3p = QuotaTarget::new(
            Kind::Antigravity,
            Default::default(),
            Some("claude-opus-4-6".into()),
            Some("Claude Opus 4.6".into()),
        );
        let Some(InlineQuota::Ready {
            remaining,
            percent_text,
            countdown_text,
            ..
        }) = resolve_inline_quota(&claude_3p, Some(&state), now)
        else {
            panic!("expected ready 3P quota");
        };
        assert_eq!(remaining, 8.);
        assert_eq!(percent_text, "剩余 8%");
        assert_eq!(countdown_text, "3天");

        // When 3P quota group is absent, a 3P model quietly hides rather than showing Gemini quota.
        let gemini_only = CachedUsage {
            snapshot: Some(Snapshot {
                windows: vec![usage::Window {
                    group: Some("Gemini Models".into()),
                    minutes: 300,
                    used_percent: 10.,
                    resets_at: Some(now + 3_600_000),
                }],
                updated_at: now,
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(resolve_inline_quota(&claude_3p, Some(&gemini_only), now), None);
        let mut third_party_only = state;
        third_party_only
            .snapshot
            .as_mut()
            .unwrap()
            .windows
            .retain(|w| !w.is_gemini());
        assert_eq!(
            resolve_inline_quota(&gemini, Some(&third_party_only), now),
            None
        );
    }

    #[test]
    fn inline_quota_surfaces_low_or_exhausted_weekly_and_handles_reset() {
        let now = 1_000_000;
        let target = QuotaTarget::new(Kind::Codex, Default::default(), None, None);

        // Healthy 5h and healthy weekly -> prefers 5h session window.
        let healthy = CachedUsage {
            snapshot: Some(Snapshot {
                windows: vec![
                    usage::Window {
                        group: None,
                        minutes: 300,
                        used_percent: 20.,
                        resets_at: Some(now + 90 * 60_000),
                    },
                    usage::Window {
                        group: None,
                        minutes: 10_080,
                        used_percent: 45.,
                        resets_at: Some(now + 3 * 86_400_000),
                    },
                ],
                updated_at: now,
                ..Default::default()
            }),
            ..Default::default()
        };
        let Some(InlineQuota::Ready {
            remaining,
            countdown_text,
            ..
        }) = resolve_inline_quota(&target, Some(&healthy), now)
        else {
            panic!("expected ready quota");
        };
        assert_eq!(remaining, 80.);
        assert_eq!(countdown_text, "1小时30分钟");

        // Critically low weekly (>= 80% used) overrides healthy 5h so user sees the bottleneck.
        let weekly_low = CachedUsage {
            snapshot: Some(Snapshot {
                windows: vec![
                    usage::Window {
                        group: None,
                        minutes: 300,
                        used_percent: 10.,
                        resets_at: Some(now + 60 * 60_000),
                    },
                    usage::Window {
                        group: None,
                        minutes: 10_080,
                        used_percent: 85.,
                        resets_at: Some(now + 2 * 86_400_000),
                    },
                ],
                updated_at: now,
                ..Default::default()
            }),
            ..Default::default()
        };
        let Some(InlineQuota::Ready { remaining, .. }) =
            resolve_inline_quota(&target, Some(&weekly_low), now)
        else {
            panic!("expected low weekly quota");
        };
        assert_eq!(remaining, 15.);

        // Exhausted weekly surfaces 0% remaining.
        let weekly_exhausted = CachedUsage {
            snapshot: Some(Snapshot {
                windows: vec![
                    usage::Window {
                        group: None,
                        minutes: 300,
                        used_percent: 0.,
                        resets_at: Some(now + 60 * 60_000),
                    },
                    usage::Window {
                        group: None,
                        minutes: 10_080,
                        used_percent: 100.,
                        resets_at: Some(now + 2 * 86_400_000),
                    },
                ],
                updated_at: now,
                ..Default::default()
            }),
            ..Default::default()
        };
        let Some(InlineQuota::Ready { remaining, .. }) =
            resolve_inline_quota(&target, Some(&weekly_exhausted), now)
        else {
            panic!("expected exhausted weekly quota");
        };
        assert_eq!(remaining, 0.);

        // A window whose reset timestamp already passed resets to 100% remaining and "待重置".
        let passed = CachedUsage {
            snapshot: Some(Snapshot {
                windows: vec![usage::Window {
                    group: None,
                    minutes: 300,
                    used_percent: 100.,
                    resets_at: Some(now),
                }],
                updated_at: now - 10_000,
                ..Default::default()
            }),
            ..Default::default()
        };
        let Some(InlineQuota::Ready {
            remaining,
            percent_text,
            countdown_text,
            ..
        }) = resolve_inline_quota(&target, Some(&passed), now)
        else {
            panic!("expected reset quota");
        };
        assert_eq!(remaining, 100.);
        assert_eq!(percent_text, "剩余 100%");
        assert_eq!(countdown_text, "待重置");
    }

    #[test]
    fn inline_quota_loading_cache_and_unavailable_states() {
        let now = 1_000_000;
        let codex = QuotaTarget::new(Kind::Codex, Default::default(), None, None);
        let opencode = QuotaTarget::new(Kind::OpenCode, Default::default(), None, None);
        let cursor = QuotaTarget::new(Kind::Cursor, Default::default(), None, None);

        assert_eq!(resolve_inline_quota(&codex, None, now), None);
        assert_eq!(
            resolve_inline_quota(&codex, Some(&CachedUsage::default()), now),
            None
        );

        // Fetching with no cache -> Loading placeholder.
        let loading = CachedUsage {
            fetching: true,
            ..Default::default()
        };
        assert_eq!(
            resolve_inline_quota(&codex, Some(&loading), now),
            Some(InlineQuota::Loading)
        );
        assert_eq!(resolve_inline_quota(&cursor, Some(&loading), now), None);

        // Fetching while cached snapshot exists -> keeps showing cached snapshot without flicker.
        let refreshing = CachedUsage {
            fetching: true,
            snapshot: Some(Snapshot {
                windows: vec![usage::Window {
                    group: None,
                    minutes: 300,
                    used_percent: 30.,
                    resets_at: Some(now + 3_600_000),
                }],
                updated_at: now,
                ..Default::default()
            }),
            ..Default::default()
        };
        assert!(matches!(
            resolve_inline_quota(&codex, Some(&refreshing), now),
            Some(InlineQuota::Ready { remaining, .. }) if remaining == 70.
        ));

        // Failed / unavailable: core subscription providers show "—", optional ones stay hidden.
        let failed = CachedUsage {
            error: Some(FetchError::failed("Offline")),
            ..Default::default()
        };
        assert_eq!(
            resolve_inline_quota(&codex, Some(&failed), now),
            Some(InlineQuota::Unavailable)
        );
        assert_eq!(resolve_inline_quota(&opencode, Some(&failed), now), None);
    }
}
