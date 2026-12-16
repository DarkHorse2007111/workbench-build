//! Composer.tsx / MessageQueue.tsx's durable follow-ups and saved user draft.
use super::*;
use monocode_core::follow_up::{Message, State};

fn queue_label(message: &Message) -> String {
    if message.text.trim().is_empty() {
        format!("{} 个附件", message.attachments.len())
    } else {
        message.label()
    }
}

#[derive(Default)]
pub(super) struct FollowUps {
    pub state: State,
    pub motion: super::composer_shelf::Motion,
    pub persisted: u64,
    pub sending: Option<String>,
    pub requested: Option<String>,
    pub continuations: std::collections::VecDeque<String>,
    pub resuming: bool,
    pub draft_selected: bool,
    pub edit: Option<QueueEdit>,
}
pub(super) struct QueueEdit {
    id: String,
    input: Entity<input::Input>,
    _submit: Subscription,
}

impl Conversation {
    pub(super) fn draft_active(&self, cx: &gpui::App) -> bool {
        self.follow_ups.draft_selected
            || monocode_core::composer::consume_command(&self.input.read(cx).content, "draft")
                .is_some()
    }
    pub(super) fn message(
        &mut self,
        text: String,
        attachments: Vec<std::path::PathBuf>,
        mode: Option<String>,
        cx: &gpui::App,
    ) -> Message {
        static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let prepared = self.completion.read(cx).prepare_prompt(&text);
        Message {
            prepared_prompt: (prepared != text).then_some(prepared),
            id: format!(
                "composer-{}-{}-{}",
                self.summary.id,
                monocode_core::time::now_ms(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ),
            text,
            attachments,
            mode,
            ..Default::default()
        }
    }
    pub(super) fn save_follow_ups(&mut self, cx: &mut Context<Self>) {
        self.follow_ups.state.revision += 1;
        let mut snapshot = self.follow_ups.state.clone();
        let revision = snapshot.revision;
        let store = self.store.clone();
        let id = self.summary.id;
        let work = cx.background_executor().spawn(async move {
            let directory = locked(&store)?.data_dir().map(Path::to_path_buf);
            snapshot.retain_attachments(id, directory.as_deref())?;
            locked(&store)?.save_follow_ups(id, &snapshot)?;
            Ok::<_, String>(snapshot)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(snapshot) => {
                        if this.follow_ups.state.revision == revision {
                            this.follow_ups.state = snapshot;
                            let draft = this.follow_ups.state.draft.clone();
                            this.transcript
                                .update(cx, |view, cx| view.set_saved_draft(draft, cx));
                        }
                        this.follow_ups.persisted = this.follow_ups.persisted.max(revision);
                        this.pump_follow_ups(cx);
                    }
                    Err(error) if this.follow_ups.state.revision == revision => {
                        this.follow_ups.state.paused = true;
                        this.status = crate::i18n::tf(
                            "error.save_messages",
                            &[("error", &error.to_string())],
                        );
                        if let Some(head) = this.follow_ups.state.messages.first_mut() {
                            head.error = Some(this.status.clone());
                        }
                    }
                    Err(_) => {}
                }
                cx.emit(SessionChanged);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn enqueue_follow_up(
        &mut self,
        prompt: String,
        mode: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let attachments = self.take_composer_attachments();
        let message = self.message(prompt, attachments, mode, cx);
        self.follow_ups.motion.insert(
            &message.id,
            self.follow_ups.state.messages.is_empty(),
            !cx.reduce_motion(),
        );
        self.follow_ups.state.messages.push(message);
        self.save_follow_ups(cx);
    }
    pub(super) fn save_message_draft(&mut self, cx: &mut Context<Self>) {
        if self.is_remote() {
            self.remote_save_draft(cx);
            return;
        }
        if self.needs_history_restore() {
            self.defer_history_action(|this, cx| this.save_message_draft(cx), cx);
            return;
        }
        if self.busy
            || self.follow_ups.state.draft.is_some()
            || !self.loaded
            || self.attaching
            || self.input.read(cx).is_composing()
        {
            return;
        }
        let raw = self.input.read(cx).content.to_string();
        let text = monocode_core::composer::consume_command(&raw, "draft")
            .unwrap_or(&raw)
            .to_owned();
        if text.trim().is_empty() && self.attachments.is_empty() {
            return;
        }
        self.input.update(cx, |i, cx| i.set_text(String::new(), cx));
        let attachments = self.take_composer_attachments();
        let mut message = self.message(text, attachments, None, cx);
        message.at = self.transcript.read(cx).source_rows().len();
        if self.summary.title.starts_with("New ") {
            self.summary.title = queue_label(&message)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(42)
                .collect();
            let (store, id, title) = (
                self.store.clone(),
                self.summary.id,
                self.summary.title.clone(),
            );
            cx.background_executor()
                .spawn(async move {
                    let _ = locked(&store).and_then(|s| s.title(id, &title));
                })
                .detach();
        }
        if !self.summary.has_messages {
            self.composer_motion.capture(self.composer_anchor.get());
        }
        self.summary.has_messages = true;
        self.follow_ups.draft_selected = false;
        self.settings.plan = false;
        self.settings.operator = false;
        self.settings.orchestrator = false;
        self.save_settings(cx);
        self.follow_ups.state.draft = Some(message.clone());
        self.transcript
            .update(cx, |view, cx| view.introduce_saved_draft(message, cx));
        self.completion
            .update(cx, |completion, cx| completion.dismiss(cx));
        self.save_follow_ups(cx);
        cx.emit(SessionChanged);
    }
    pub(super) fn draft_action(&mut self, send: bool, cx: &mut Context<Self>) {
        if self.is_remote() {
            self.remote_draft_action(send, cx);
            return;
        }
        if self.needs_history_restore() {
            self.defer_history_action(move |this, cx| this.draft_action(send, cx), cx);
            return;
        }
        if send && (!self.loaded || self.preparing_worktree) {
            return;
        }
        let Some(mut message) = self.follow_ups.state.draft.take() else {
            return;
        };
        if send {
            message.steer = false;
            if !self.busy && !self.stopping && self.follow_ups.state.paused {
                self.follow_ups.requested = Some(message.id.clone());
            }
            self.follow_ups.motion.insert(
                &message.id,
                self.follow_ups.state.messages.is_empty(),
                !cx.reduce_motion(),
            );
            self.follow_ups.state.messages.push(message);
        }
        self.summary.has_messages = !self.transcript.read(cx).source_rows().is_empty() || send;
        self.transcript
            .update(cx, |view, cx| view.set_saved_draft(None, cx));
        self.save_follow_ups(cx);
        cx.emit(SessionChanged);
    }
    pub(super) fn follow_up_delivered(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.follow_ups.sending.as_deref() == Some(id) {
            self.follow_ups.sending = None;
        }
        if self.follow_ups.requested.as_deref() == Some(id) {
            self.follow_ups.requested = None;
        }
        self.follow_ups
            .continuations
            .retain(|message| message != id);
        if self.follow_ups.requested.is_none() {
            self.follow_ups.requested = self.follow_ups.continuations.front().cloned();
        }
        let before = self.follow_ups.state.messages.len();
        self.follow_ups
            .state
            .messages
            .retain(|message| message.id != id);
        if before != self.follow_ups.state.messages.len() {
            self.save_follow_ups(cx);
        }
    }
    pub(super) fn fail_follow_up(&mut self, id: &str, error: String, cx: &mut Context<Self>) {
        if let Some(message) = self
            .follow_ups
            .state
            .messages
            .iter_mut()
            .find(|m| m.id == id)
        {
            message.error = Some(error);
            self.follow_ups.state.paused = true;
            if self
                .follow_ups
                .continuations
                .iter()
                .any(|message| message == id)
            {
                self.follow_ups.continuations.clear();
            }
            if self.follow_ups.sending.as_deref() == Some(id) {
                self.follow_ups.sending = None;
            }
            if self.follow_ups.requested.as_deref() == Some(id) {
                self.follow_ups.requested = None;
            }
            self.save_follow_ups(cx);
        }
    }
    pub(super) fn pause_queue_on_failure(
        &mut self,
        stopping: bool,
        history_saved: bool,
        cx: &mut Context<Self>,
    ) {
        // A failure already en route when Send Now was clicked belongs to
        // the old turn. Don't strand the rest of FIFO after the promoted send.
        // A storage failure, manual Stop or existing quota pause still wins.
        let interrupted = stopping && history_saved && self.follow_ups.requested.is_some();
        if self.status != "Ready"
            && !interrupted
            && !self.follow_ups.state.paused
            && !self.follow_ups.state.messages.is_empty()
        {
            self.follow_ups.state.paused = true;
            self.save_follow_ups(cx);
        }
    }
    /// Whether the running turn can be stopped to send a queued message: only
    /// when the pump will be able to launch it once the stop settles.
    fn can_send_queued_now(&self) -> bool {
        self.responding()
            && !self.is_remote()
            && self.loaded
            && !self.preparing_worktree
            && !self.account_switching
            && !self.settings.worktree_removed
            && self.settings.usage_limit.is_none()
            && !self.editing_last_turn.pending()
            && self.follow_ups.sending.is_none()
    }
    /// Promote just this message. Both queues wait for cancellation to settle
    /// before dispatching, then drain the remaining messages in order.
    fn send_queued_now(&mut self, id: &str, generation: u64, cx: &mut Context<Self>) {
        // The click may arrive after the visible turn ended and FIFO started
        // its successor. Never cancel a turn the user didn't click on.
        if self.submission_generation != generation
            || !self.can_send_queued_now()
            || self.editing_queued(id)
        {
            return;
        }
        if self.settings.mono.is_some() {
            if self.mono_queued().any(|m| m.id == id) {
                cx.emit(mono::QueueChanged::SendNow(id.to_owned()));
                self.stop_turn(false, cx);
            }
            return;
        }
        let messages = &mut self.follow_ups.state.messages;
        let Some(index) = messages
            .iter()
            .position(|message| message.id == id && message.error.is_none())
        else {
            return;
        };
        messages[..=index].rotate_right(1);
        messages[0].error = None;
        self.follow_ups.requested = Some(id.to_owned());
        self.stop_turn(false, cx);
        self.save_follow_ups(cx);
    }
    pub(super) fn pump_follow_ups(&mut self, cx: &mut Context<Self>) {
        // Even a restored message marked for steering must wait for its own turn.
        if self.busy || self.stopping || self.editing_last_turn.pending() {
            return;
        }
        if !self.history_ready() {
            // Persistence callbacks can arrive while a hidden history reloads.
            // The load completion pumps the durable queue after restoring rows.
            return;
        }
        if self.settings.usage_limit.is_some()
            || self.settings.worktree_removed
            || self.account_switching
            || self.settings.mono.is_some()
            || !self.loaded
            || self.preparing_worktree
            || (self.follow_ups.state.paused && self.follow_ups.requested.is_none())
            || self.follow_ups.sending.is_some()
            || self.follow_ups.resuming
            || self.follow_ups.persisted < self.follow_ups.state.revision
        {
            return;
        }
        let message = self
            .follow_ups
            .requested
            .as_ref()
            .and_then(|id| self.follow_ups.state.messages.iter().find(|m| &m.id == id))
            .or_else(|| self.follow_ups.state.messages.first());
        let Some(message) = message.cloned() else {
            return;
        };
        if self.editing_queued(&message.id) {
            return;
        }
        if self.settings.new_worktree && self.settings.worktree_cwd.is_none() {
            self.prepare_worktree(cx);
            return;
        }
        self.follow_ups.sending = Some(message.id.clone());
        let message_id = message.id.clone();
        self.settings.mono_message_id = Some(message.id.clone());
        self.launch_message(message, cx);
        self.settings.mono_message_id = None;
        if !self.busy {
            self.fail_follow_up(&message_id, self.status.clone(), cx);
        }
        cx.notify();
    }
    /// Starts `message` with its own one-shot mode, attachments and prompt.
    /// The user's next composer selection must not change a message already
    /// queued, and the message must not take the composer's.
    pub(super) fn launch_message(&mut self, message: Message, cx: &mut Context<Self>) {
        let previous = (
            self.settings.plan,
            self.settings.operator,
            self.settings.orchestrator,
        );
        self.settings.plan = message.mode.as_deref() == Some("plan");
        self.settings.operator = message.mode.as_deref() == Some("operator");
        self.settings.orchestrator = message.mode.as_deref() == Some("orchestrator");
        self.planning_orchestration = self.settings.orchestrator;
        self.orchestration_plan = None;
        self.orchestration_error = None;
        let composer_attachments = std::mem::take(&mut self.attachments);
        self.settings.attachments = message.attachments;
        let previous_prepared = self.settings.prepared_prompt.take();
        self.settings.prepared_prompt = message.prepared_prompt;
        self.launch_prompt(message.text, cx);
        self.settings.prepared_prompt = previous_prepared;
        self.attachments = composer_attachments;
        self.settings.attachments.clear();
        (
            self.settings.plan,
            self.settings.operator,
            self.settings.orchestrator,
        ) = previous;
    }
    fn resume_queue(&mut self, cx: &mut Context<Self>) {
        if self.stopping {
            self.defer_history_action(|this, cx| this.resume_queue(cx), cx);
            return;
        }
        if self.busy || !self.follow_ups.state.paused || self.follow_ups.state.messages.is_empty() {
            return;
        }
        // Resume the interrupted provider turn before releasing its outbox,
        // matching App.tsx's queueStatus = "resuming" continuation.
        self.follow_ups.resuming = true;
        self.launch_prompt("Continue from where you left off.".into(), cx);
        if !self.busy {
            self.follow_ups.resuming = false;
        }
        cx.notify();
    }
    pub(super) fn editing_queued(&self, id: &str) -> bool {
        self.follow_ups
            .edit
            .as_ref()
            .is_some_and(|edit| edit.id == id)
    }
    /// Borrow the session queue or project Mono's outbox for the same card.
    fn queued_messages(&self) -> std::borrow::Cow<'_, [Message]> {
        if self.settings.mono.is_none() {
            return std::borrow::Cow::Borrowed(&self.follow_ups.state.messages);
        }
        self.mono_queued()
            .map(|m| Message {
                id: m.id.clone(),
                text: m.text.clone(),
                attachments: m.attachments.iter().map(std::path::PathBuf::from).collect(),
                ..Default::default()
            })
            .collect()
    }
    fn remove_queued(&mut self, id: &str, cx: &mut Context<Self>) {
        // A render-time enabled button may now refer to an in-flight send.
        if self.follow_ups.sending.as_deref() == Some(id) || self.editing_queued(id) {
            return;
        }
        if self.settings.mono.is_some() {
            if self.mono_queued().any(|m| m.id == id) {
                cx.emit(mono::QueueChanged::Remove(id.to_owned()));
            }
            return;
        }
        self.follow_ups.state.messages.retain(|m| m.id != id);
        self.follow_ups.continuations.retain(|queued| queued != id);
        if self.follow_ups.requested.as_deref() == Some(id) {
            self.follow_ups.requested = self.follow_ups.continuations.front().cloned();
        }
        self.save_follow_ups(cx);
    }
    fn edit_queued(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.follow_ups.sending.as_ref() == Some(&id) || self.follow_ups.edit.is_some() {
            return;
        }
        let Some(text) = self
            .queued_messages()
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.text.clone())
        else {
            return;
        };
        let input = cx.new(|cx| {
            let mut input = input::Input::queued_message(cx);
            input.set_text(text, cx);
            input
        });
        let submit = cx.subscribe_in(
            &input,
            window,
            |this, _, _: &input::Submitted, window, cx| this.finish_queue_edit(true, window, cx),
        );
        window.focus(&input.focus_handle(cx), cx);
        self.follow_ups.edit = Some(QueueEdit {
            id,
            input,
            _submit: submit,
        });
        cx.notify();
    }
    fn finish_queue_edit(&mut self, save: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = &self.follow_ups.edit else {
            return;
        };
        if edit.input.read(cx).is_composing() {
            return;
        }
        if save {
            let text = edit.input.read(cx).content.to_string();
            if self.settings.mono.is_some() {
                if let Some(message) = self.mono_queued().find(|m| m.id == edit.id) {
                    if text.trim().is_empty() && message.attachments.is_empty() {
                        return;
                    }
                    cx.emit(mono::QueueChanged::Edit {
                        id: edit.id.clone(),
                        text,
                    });
                }
            } else if let Some(message) = self
                .follow_ups
                .state
                .messages
                .iter_mut()
                .find(|m| m.id == edit.id)
            {
                if text.trim().is_empty() && message.attachments.is_empty() {
                    return;
                }
                let prepared = self.completion.read(cx).prepare_prompt(&text);
                message.replace_text(text, prepared);
                message.error = None;
            }
        }
        self.follow_ups.edit = None;
        window.focus(&self.input.focus_handle(cx), cx);
        if self.settings.mono.is_none() {
            if save {
                self.save_follow_ups(cx);
            } else {
                self.pump_follow_ups(cx);
            }
        }
        cx.notify();
    }
    pub(super) fn message_queue(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let width = self.composer_anchor.get().map(|bounds| bounds.size.width);
        let messages = self.queued_messages();
        let mono = self.settings.mono.is_some();
        let paused = !mono && self.follow_ups.state.paused && !self.follow_ups.resuming;
        self.follow_ups.motion.retain(
            messages.iter().map(|message| message.id.as_str()),
            !cx.reduce_motion() && width.is_some(),
        );
        if messages.is_empty() {
            return div().into_any_element();
        }
        let card_width = (width.unwrap_or_default() - px(16.)).max(px(0.));
        let row_width = (card_width - px(22.)).max(px(0.));
        let failed = messages.iter().any(|m| m.error.is_some());
        let card = composer_shelf::card("message-queue-card", self.classic_layout)
            .when(paused, |d| {
                d.child(
                    div()
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .gap_2()
                        .border_b_1()
                        .border_color(content(0.1))
                        .child(icon("queue-pause", 14.))
                        .child(div().flex_1().min_w_0().truncate().child(if failed {
                            "有一条消息未能发送"
                        } else {
                            "你已中断回复，队列已暂停"
                        }))
                        .child(
                            queue_button(
                                "queue-resume",
                                if failed {
                                    "重试队列"
                                } else {
                                    "继续处理队列"
                                },
                                "queue-play",
                            )
                            .w_auto()
                            .px(px(6.))
                            .gap(px(6.))
                            .child(if failed { "重试" } else { "继续" })
                            .on_click(cx.listener(|this, _, _, cx| this.resume_queue(cx))),
                        ),
                )
            })
            .children(messages.iter().enumerate().map(|(index, message)| {
                let id = message.id.clone();
                let editing = self.follow_ups.edit.as_ref().filter(|edit| edit.id == id);
                let sending = self.follow_ups.sending.as_ref() == Some(&id);
                div()
                    .id(SharedString::from(format!("queued-{id}")))
                    .role(Role::Group)
                    .aria_label(crate::i18n::tf(
                        "run.queued_label",
                        &[("message", &queue_label(message))],
                    ))
                    .min_h(px(32.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .when(index > 0, |d| d.border_t_1().border_color(content(0.05)))
                    .child(icon("queue-list", 14.).text_color(content(0.35)))
                    .map(|row| {
                        if let Some(edit) = editing {
                            row.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded_md()
                                    .border_1()
                                    .border_color(content(0.3))
                                    .bg(content(0.05))
                                    .on_action(cx.listener(
                                        |this, _: &crate::shell::DismissMenu, window, cx| {
                                            this.finish_queue_edit(false, window, cx);
                                            cx.stop_propagation();
                                        },
                                    ))
                                    .child(edit.input.clone()),
                            )
                            .child(
                                queue_button(
                                    "queue-save",
                                    crate::i18n::t("run.queue_save"),
                                    "check",
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| this.finish_queue_edit(true, window, cx),
                                )),
                            )
                            .child(
                                queue_button(
                                    "queue-cancel",
                                    crate::i18n::t("run.queue_cancel"),
                                    "close",
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| this.finish_queue_edit(false, window, cx),
                                )),
                            )
                        } else {
                            let waiting =
                                (self.busy || self.stopping) && !sending && message.error.is_none();
                            // A paused queue only releases messages explicitly asked for.
                            let held = paused
                                && self.follow_ups.requested.as_ref() != Some(&id)
                                && !self.follow_ups.continuations.contains(&id);
                            let hint = crate::i18n::t(if held {
                                "run.queued_held_hint"
                            } else {
                                "run.queued_hint"
                            });
                            let generation = self.submission_generation;
                            let send_now = waiting && self.can_send_queued_now();
                            let can_edit = !sending && self.follow_ups.edit.is_none();
                            let now = id.clone();
                            let (edit, remove) = (id.clone(), id);
                            row.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .py_1()
                                    .child(
                                        div()
                                            .id("queued-message-text")
                                            .role(Role::Label)
                                            .aria_label(queue_label(message))
                                            .truncate()
                                            .text_color(content(0.75))
                                            .child(queue_label(message)),
                                    )
                                    .when_some(message.error.clone(), |d, error| {
                                        d.child(
                                            div()
                                                .id("queue-error")
                                                .role(Role::Alert)
                                                .text_color(gpui::rgb(0xf87171))
                                                .child(
                                                    crate::i18n::message_label(&error).to_owned(),
                                                ),
                                        )
                                    })
                                    .when(waiting, |d| {
                                        d.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .text_size(px(11.))
                                                .child(
                                                    div()
                                                        .id("queued-hint")
                                                        .debug_selector(|| "queued-hint".into())
                                                        .role(Role::Label)
                                                        .aria_label(hint)
                                                        .min_w_0()
                                                        .truncate()
                                                        .text_color(content(0.5))
                                                        .child(hint),
                                                )
                                                .when(send_now, |d| {
                                                    d.child(
                                                        queue_button(
                                                            "queue-send-now",
                                                            crate::i18n::t("run.queued_send_now"),
                                                            "send",
                                                        )
                                                        .w_auto()
                                                        .px_2()
                                                        .gap(px(6.))
                                                        .child(crate::i18n::t(
                                                            "run.queued_send_now",
                                                        ))
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.send_queued_now(
                                                                    &now, generation, cx,
                                                                )
                                                            },
                                                        )),
                                                    )
                                                }),
                                        )
                                    }),
                            )
                            .child(
                                queue_button("queue-edit", "编辑排队中的消息", "pencil-edit")
                                    .opacity(if can_edit { 1. } else { 0.4 })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if can_edit {
                                            this.edit_queued(edit.clone(), window, cx);
                                        }
                                    })),
                            )
                            .child(
                                queue_button("queue-remove", "移除排队中的消息", "trash")
                                    .opacity(if sending { 0.4 } else { 1. })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !sending {
                                            this.remove_queued(&remove, cx);
                                        }
                                    })),
                            )
                        }
                    })
                    .map(|row| {
                        self.follow_ups
                            .motion
                            .row(&message.id, row, row_width, window)
                    })
            }));
        composer_shelf::shelf("message-queue")
            .child(self.follow_ups.motion.card(card, card_width, window))
            .into_any_element()
    }
}

fn queue_button(
    id: &'static str,
    label: &'static str,
    glyph: &'static str,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .role(Role::Button)
        .aria_label(label)
        .size(px(24.))
        .flex_shrink_0()
        .rounded_md()
        .flex()
        .items_center()
        .justify_center()
        .text_color(content(0.5))
        .hover(|s| s.bg(content(0.08)).text_color(content(0.9)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(icon(glyph, 14.))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, WindowHandle};
    use monocode_core::store::Store;
    use std::sync::Mutex;

    fn conversation(cx: &mut TestAppContext) -> WindowHandle<Conversation> {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let summary = store.create("codex", "/tmp").unwrap();
        cx.update(|cx| {
            input::bind(cx);
            cx.set_global(crate::settings::Preferences {
                follow_up: "queue".into(),
                ..Default::default()
            });
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| {
                    let mut view = Conversation::new(summary, Arc::new(Mutex::new(store)), cx);
                    view.loaded = true;
                    view
                })
            })
            .unwrap()
        })
    }

    #[gpui::test]
    fn queue_entrances_slide_above_a_stationary_composer_for_the_first_and_later_messages(
        cx: &mut TestAppContext,
    ) {
        use std::time::Duration;
        let window = conversation(cx);
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                view.summary.has_messages = true;
                view.busy = true;
                view.follow_ups.state.paused = true;
                cx.notify();
            })
            .unwrap();
        cx.refresh().unwrap();
        let bounds = |window: WindowHandle<Conversation>, cx: &mut TestAppContext| {
            window
                .update(cx, |view, window, _| {
                    let composer = window
                        .painted_quads()
                        .into_iter()
                        .find(|quad| {
                            (quad.corner_radii.top_left.0 / window.scale_factor() - 12.).abs() < 0.1
                                && quad.bounds.size.width.0 / window.scale_factor() > 300.
                        })
                        .expect("the composer surface must be painted");
                    (
                        f32::from(view.composer_anchor.get().unwrap().top()),
                        composer.bounds.top().0 / window.scale_factor(),
                    )
                })
                .unwrap()
        };
        let (mut queue_top, input_top) = bounds(window, cx);
        for (index, text) in ["First queued message", "A second queued message"]
            .into_iter()
            .enumerate()
        {
            window
                .update(cx, |view, _, cx| {
                    view.enqueue_follow_up(text.into(), None, cx);
                    view.follow_ups.motion.elapsed(Duration::ZERO);
                    cx.notify();
                })
                .unwrap();
            cx.refresh().unwrap();
            let (starting, composer) = bounds(window, cx);
            assert!(
                (composer - input_top).abs() < 1.,
                "the input must stay still"
            );
            assert!(
                (starting - queue_top).abs() < 8.,
                "the entrance starts behind the input"
            );

            window
                .update(cx, |view, _, cx| {
                    view.follow_ups.motion.elapsed(Duration::from_millis(40));
                    cx.notify();
                })
                .unwrap();
            cx.refresh().unwrap();
            let (middle, composer) = bounds(window, cx);
            assert!((composer - input_top).abs() < 1.);
            assert!(middle < starting - 5., "the queue must slide upward");

            window
                .update(cx, |view, _, cx| {
                    view.follow_ups.motion.elapsed(Duration::from_secs(1));
                    cx.notify();
                })
                .unwrap();
            cx.refresh().unwrap();
            let (settled, composer) = bounds(window, cx);
            assert!((composer - input_top).abs() < 1.);
            assert!(
                settled < middle - 5.,
                "the spring must settle into the full row height"
            );
            assert!(queue_top - settled >= if index == 0 { 60. } else { 30. });
            queue_top = settled;
        }
        cx.update(|cx| cx.set_reduce_motion(true));
        window
            .update(cx, |view, _, cx| {
                view.enqueue_follow_up("Reduced motion".into(), None, cx);
                cx.notify();
            })
            .unwrap();
        cx.refresh().unwrap();
        let (settled, composer) = bounds(window, cx);
        assert!((composer - input_top).abs() < 1.);
        assert!(
            queue_top - settled >= 30.,
            "Reduce Motion must reveal the full row immediately"
        );
    }

    #[gpui::test]
    fn submitted_modes_clear_after_queueing_and_do_not_leak_into_the_next_message(
        cx: &mut TestAppContext,
    ) {
        for mode in ["operator", "orchestrator", "plan"] {
            let window = conversation(cx);
            cx.run_until_parked();
            window
                .update(cx, |view, _, cx| {
                    view.busy = true;
                    view.follow_ups.state.paused = true;
                    view.toggle_mode(mode, cx);
                    let selected = view.input.read(cx).content.clone();
                    view.send(cx);
                    assert_eq!(
                        view.input.read(cx).content,
                        selected,
                        "an empty submission keeps its mode"
                    );
                    view.input
                        .update(cx, |i, cx| i.set_text(format!("/{mode} first message"), cx));
                    view.send(cx);
                    assert!(view.input.read(cx).content.is_empty());
                    assert!(
                        !view.settings.plan
                            && !view.settings.operator
                            && !view.settings.orchestrator
                    );
                    view.input
                        .update(cx, |i, cx| i.set_text("ordinary follow-up".into(), cx));
                    view.send(cx);
                    let messages = &view.follow_ups.state.messages;
                    assert_eq!(messages[0].mode.as_deref(), Some(mode));
                    assert_eq!(messages[0].text, "first message");
                    assert_eq!(messages[1].mode, None);
                    assert_eq!(messages[1].text, "ordinary follow-up");
                })
                .unwrap();
            cx.run_until_parked();
            window
                .update(cx, |view, _, _| {
                    let store = locked(&view.store).unwrap();
                    let saved = store.agent_settings(view.summary.id).unwrap().unwrap();
                    assert!(!saved.plan && !saved.operator && !saved.orchestrator);
                    let queue = store.follow_ups(view.summary.id).unwrap();
                    assert_eq!(queue.messages[0].mode.as_deref(), Some(mode));
                    assert_eq!(queue.messages[1].mode, None);
                })
                .unwrap();
        }
    }

    #[gpui::test]
    fn busy_sends_keep_their_order_attachments_and_edits_until_accepted(cx: &mut TestAppContext) {
        let window = conversation(cx);
        let (controls, received) = std::sync::mpsc::channel();
        window
            .update(cx, |view, _, cx| {
                view.busy = true;
                view.controls = Some(controls);
                view.input
                    .update(cx, |i, cx| i.set_text("first".into(), cx));
                view.attachments.push("/tmp/image.png".into());
                view.send(cx);
                view.input
                    .update(cx, |i, cx| i.set_text("second".into(), cx));
                view.send(cx);
                assert!(view.input.read(cx).content.is_empty());
                assert_eq!(
                    view.follow_ups
                        .state
                        .messages
                        .iter()
                        .map(|m| m.text.as_str())
                        .collect::<Vec<_>>(),
                    ["first", "second"]
                );
            })
            .unwrap();
        cx.run_until_parked();
        assert!(received.try_recv().is_err());
        window
            .update(cx, |view, w, cx| {
                let id = view.follow_ups.state.messages[0].id.clone();
                view.edit_queued(id, w, cx);
                view.follow_ups
                    .edit
                    .as_ref()
                    .unwrap()
                    .input
                    .update(cx, |i, cx| i.set_text("edited 🙂\nwith detail".into(), cx));
                view.busy = false;
                view.summary.provider = "fixture".into();
                view.pump_follow_ups(cx);
                assert!(
                    received.try_recv().is_err(),
                    "editing the head must block delivery"
                );
                assert!(!view.busy);
                view.busy = true;
                view.finish_queue_edit(true, w, cx);
            })
            .unwrap();
        cx.run_until_parked();
        assert!(received.try_recv().is_err());
        window
            .update(cx, |view, _, cx| {
                let message = view.follow_ups.state.messages[0].clone();
                assert_eq!(message.text, "edited 🙂\nwith detail");
                assert_eq!(
                    message.attachments,
                    [std::path::PathBuf::from("/tmp/image.png")]
                );
                view.busy = false;
                view.pump_follow_ups(cx);
                assert_eq!(view.follow_ups.sending.as_ref(), Some(&message.id));
                assert_eq!(view.follow_ups.state.messages.len(), 2);
                view.follow_up_delivered(&message.id, cx);
                assert_eq!(view.follow_ups.state.messages[0].text, "second");
                assert!(view.follow_ups.sending.is_none());
            })
            .unwrap();
    }

    #[gpui::test]
    fn stale_queue_controls_cannot_stop_the_next_turn_or_discard_unsaved_edits(
        cx: &mut TestAppContext,
    ) {
        let window = conversation(cx);
        window
            .update(cx, |view, w, cx| {
                view.busy = true;
                view.enqueue_follow_up("第一条".into(), None, cx);
                view.enqueue_follow_up("第二条".into(), None, cx);
                let first = view.follow_ups.state.messages[0].id.clone();
                let second = view.follow_ups.state.messages[1].id.clone();
                let old = view.submission_generation;
                view.submission_generation += 1;
                assert!(view.can_send_queued_now());
                view.send_queued_now(&second, old, cx);
                assert!(view.busy && !view.stopping);
                assert_eq!(view.follow_ups.state.messages[0].id, first);
                view.edit_queued(second.clone(), w, cx);
                view.edit_queued(first.clone(), w, cx);
                view.remove_queued(&second, cx);
                assert!(view.editing_queued(&second));
                view.follow_ups.sending = Some(first.clone());
                view.remove_queued(&first, cx);
                assert_eq!(view.follow_ups.state.messages.len(), 2);
            })
            .unwrap();
    }

    #[gpui::test]
    fn stop_pauses_the_queue_and_retires_its_controls(cx: &mut TestAppContext) {
        let window = conversation(cx);
        let (controls, received) = std::sync::mpsc::channel();
        window
            .update(cx, |view, _, cx| {
                view.busy = true;
                view.controls = Some(controls);
                view.input
                    .update(cx, |input, cx| input.set_text("keep this".into(), cx));
                view.send(cx);
                view.stop(cx);
                assert!(view.stopping);
                assert!(view.follow_ups.state.paused);
                assert!(view.controls.is_none());
                assert_eq!(view.follow_ups.state.messages[0].text, "keep this");
            })
            .unwrap();
        cx.run_until_parked();
        assert!(matches!(
            received.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Disconnected)
        ));
    }

    #[gpui::test]
    fn every_provider_queues_without_painting_a_prompt(cx: &mut TestAppContext) {
        let window = conversation(cx);
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            cx.update_global::<crate::settings::Preferences, _>(|prefs, _| {
                prefs.follow_up = "steer".into();
            });
        });
        for kind in Kind::ALL {
            let (controls, received) = std::sync::mpsc::channel();
            window
                .update(cx, |view, _, cx| {
                    view.summary.provider = kind.id().into();
                    view.summary.has_messages = true;
                    view.busy = true;
                    assert_eq!(view.follow_up_action(), Some(("排队", "queue-list")));
                    view.controls = Some(controls);
                    view.input.update(cx, |input, cx| {
                        input.set_text("刚刚为什么卡这么久".into(), cx)
                    });
                    view.send(cx);
                })
                .unwrap();
            cx.run_until_parked();
            let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
            visual.refresh().unwrap();
            for selector in [
                "queued-hint",
                "queue-send-now",
                "queue-edit",
                "queue-remove",
            ] {
                assert!(
                    visual.debug_bounds(selector).is_some(),
                    "{kind:?}: {selector}"
                );
            }
            assert!(visual.debug_bounds("queue-steer").is_none());
            window
                .update(visual, |view, _, cx| {
                    assert_eq!(view.follow_ups.state.messages.len(), 1);
                    assert!(!view.follow_ups.state.messages[0].steer);
                    assert!(view.follow_ups.sending.is_none());
                    assert!(received.try_recv().is_err());
                    assert!(view.transcript.read(cx).source_rows().is_empty());
                    let id = view.follow_ups.state.messages[0].id.clone();
                    view.remove_queued(&id, cx);
                })
                .unwrap();
        }
        window
            .update(cx, |view, _, cx| {
                view.summary.provider = "antigravity".into();
                view.enqueue_follow_up("下一回合".into(), None, cx);
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                view.busy = false;
                // Stop at provider lookup, after the real queue pump submits.
                view.summary.provider = "fixture".into();
                view.pump_follow_ups(cx);
                assert!(view.busy);
                assert_eq!(view.transcript.read(cx).source_rows()[0].text, "下一回合");
            })
            .unwrap();
    }

    #[gpui::test]
    fn send_now_stops_the_turn_and_requests_only_that_message(cx: &mut TestAppContext) {
        let window = conversation(cx);
        cx.update(|cx| cx.set_reduce_motion(true));
        window
            .update(cx, |view, _, cx| {
                view.summary.provider = "codex".into();
                view.summary.has_messages = true;
                view.busy = true;
                view.enqueue_follow_up("紧急消息".into(), None, cx);
            })
            .unwrap();
        cx.run_until_parked();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("queued-hint").is_some());
        let button = visual.debug_bounds("queue-send-now").unwrap();
        visual.simulate_click(button.center(), Default::default());
        visual.run_until_parked();
        window
            .update(visual, |view, _, cx| {
                let id = view.follow_ups.state.messages[0].id.clone();
                assert!(view.stopping);
                assert!(view.cancel.load(Ordering::Relaxed));
                assert!(!view.follow_ups.state.paused);
                assert_eq!(view.follow_ups.requested.as_ref(), Some(&id));
                assert!(view.transcript.read(cx).source_rows().is_empty());
                view.stopping = false;
                view.summary.provider = "fixture".into();
                view.pump_follow_ups(cx);
                assert!(view.busy);
                assert_eq!(view.transcript.read(cx).source_rows()[0].text, "紧急消息");
            })
            .unwrap();
    }

    #[gpui::test]
    fn a_failed_queued_send_keeps_its_text_for_retry(cx: &mut TestAppContext) {
        let window = conversation(cx);
        cx.update(|cx| {
            cx.update_global::<crate::settings::Preferences, _>(|prefs, _| {
                prefs.follow_up = "steer".into()
            });
        });
        let (controls, received) = std::sync::mpsc::channel();
        window
            .update(cx, |view, _, cx| {
                view.busy = true;
                view.controls = Some(controls);
                view.input
                    .update(cx, |input, cx| input.set_text("keep this".into(), cx));
                view.send(cx);
            })
            .unwrap();
        cx.run_until_parked();
        assert!(received.try_recv().is_err());
        window
            .update(cx, |view, _, cx| {
                let id = view.follow_ups.state.messages[0].id.clone();
                view.fail_follow_up(&id, "Rejected by provider".into(), cx);
                assert!(view.follow_ups.state.paused);
                assert_eq!(view.follow_ups.state.messages[0].text, "keep this");
                assert_eq!(
                    view.follow_ups.state.messages[0].error.as_deref(),
                    Some("Rejected by provider")
                );
            })
            .unwrap();
    }

    fn alternate_send(cx: &mut TestAppContext, follow_up: &str, text: &str) -> bool {
        let window = conversation(cx);
        cx.update(|cx| {
            cx.update_global::<crate::settings::Preferences, _>(|prefs, _| {
                prefs.follow_up = follow_up.into()
            })
        });
        window
            .update(cx, |view, window, cx| {
                view.busy = true;
                view.input
                    .update(cx, |input, cx| input.set_text(text.into(), cx));
                window.focus(&view.input.focus_handle(cx), cx);
            })
            .unwrap();
        cx.run_until_parked();
        let modifier = if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        };
        cx.simulate_keystrokes(window.into(), &format!("{modifier}-enter"));
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                assert!(view.input.read(cx).content.is_empty());
                let messages = &view.follow_ups.state.messages;
                assert_eq!(messages.len(), 1);
                assert!(text.ends_with(messages[0].text.as_str()));
                messages[0].steer
            })
            .unwrap()
    }

    #[gpui::test]
    fn the_submit_icon_queues_even_during_a_provider_handoff(cx: &mut TestAppContext) {
        let window = conversation(cx);
        window
            .update(cx, |view, _, cx| {
                assert_eq!(view.follow_up_action(), None);
                view.busy = true;
                view.settings.pending_provider_switch = Some(Default::default());
                assert_eq!(view.follow_up_action(), Some(("排队", "queue-list")));
                view.input
                    .update(cx, |input, cx| input.set_text("下一条".into(), cx));
                view.send(cx);
                assert!(view.busy && !view.stopping);
                assert!(!view.cancel.load(Ordering::Relaxed));
                assert_eq!(view.follow_ups.state.messages.len(), 1);
            })
            .unwrap();
    }

    #[gpui::test]
    fn restored_steer_flags_never_bypass_fifo(cx: &mut TestAppContext) {
        let window = conversation(cx);
        let (controls, received) = std::sync::mpsc::channel();
        window
            .update(cx, |view, _, cx| {
                view.busy = true;
                view.controls = Some(controls);
                view.enqueue_follow_up("第一条".into(), None, cx);
                view.enqueue_follow_up("第二条".into(), None, cx);
                view.follow_ups.state.messages[1].steer = true;
                view.save_follow_ups(cx);
            })
            .unwrap();
        cx.run_until_parked();
        assert!(received.try_recv().is_err());
        window
            .update(cx, |view, _, cx| {
                assert!(view.transcript.read(cx).source_rows().is_empty());
                view.busy = false;
                view.summary.provider = "fixture".into();
                view.pump_follow_ups(cx);
                view.pump_follow_ups(cx);
                assert_eq!(view.submission_generation, 1);
                assert_eq!(view.transcript.read(cx).source_rows()[0].text, "第一条");
            })
            .unwrap();
    }

    #[gpui::test]
    fn send_now_promotes_one_message_and_keeps_the_remaining_queue_active(cx: &mut TestAppContext) {
        let window = conversation(cx);
        window
            .update(cx, |view, _, cx| {
                view.busy = true;
                for text in ["甲", "乙", "丙"] {
                    view.enqueue_follow_up(text.into(), None, cx);
                }
                let id = view.follow_ups.state.messages[1].id.clone();
                view.send_queued_now(&id, view.submission_generation, cx);
                view.send_queued_now(&id, view.submission_generation, cx);
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                assert!(view.stopping && !view.busy);
                assert_eq!(view.submission_generation, 0);
                view.status = "old turn timed out".into();
                view.pause_queue_on_failure(true, true, cx);
                assert!(!view.follow_ups.state.paused);
                let messages = &view.follow_ups.state.messages;
                assert_eq!(
                    messages.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
                    ["乙", "甲", "丙"]
                );
                view.stopping = false;
                view.summary.provider = "fixture".into();
                view.pump_follow_ups(cx);
                let id = view.follow_ups.sending.clone().unwrap();
                view.follow_up_delivered(&id, cx);
                view.pump_follow_ups(cx);
                assert_eq!(view.submission_generation, 1);
                assert_eq!(view.transcript.read(cx).source_rows()[0].text, "乙");
                assert_eq!(view.follow_ups.state.messages[0].text, "甲");
                assert!(!view.follow_ups.state.paused);
                view.status = "next turn failed".into();
                view.pause_queue_on_failure(false, true, cx);
                assert!(view.follow_ups.state.paused);
            })
            .unwrap();
    }

    #[gpui::test]
    fn modifier_click_queues_for_both_legacy_preferences(cx: &mut TestAppContext) {
        for preference in ["steer", "queue"] {
            let window = conversation(cx);
            cx.update(|cx| {
                cx.update_global::<crate::settings::Preferences, _>(|prefs, _| {
                    prefs.follow_up = preference.into()
                })
            });
            window
                .update(cx, |view, _, cx| {
                    view.summary.has_messages = true;
                    view.busy = true;
                    view.input
                        .update(cx, |input, cx| input.set_text("message".into(), cx));
                    cx.notify();
                })
                .unwrap();
            let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
            visual.refresh().unwrap();
            let bounds = visual.debug_bounds("send-or-stop").unwrap();
            let modifiers = gpui::Modifiers {
                platform: cfg!(target_os = "macos"),
                control: !cfg!(target_os = "macos"),
                ..Default::default()
            };
            visual.simulate_click(bounds.center(), modifiers);
            visual.run_until_parked();
            window
                .update(visual, |view, _, _| {
                    assert!(!view.follow_ups.state.messages[0].steer)
                })
                .unwrap();
        }
    }

    #[gpui::test]
    fn cmd_enter_queues_when_follow_ups_steer(cx: &mut TestAppContext) {
        assert!(!alternate_send(cx, "steer", "after this turn"));
    }

    #[gpui::test]
    fn cmd_enter_queues_when_follow_ups_queue(cx: &mut TestAppContext) {
        assert!(!alternate_send(cx, "queue", "change course"));
    }

    #[gpui::test]
    fn cmd_enter_cannot_steer_a_mode_turn(cx: &mut TestAppContext) {
        assert!(!alternate_send(cx, "queue", "/plan sketch it first"));
    }

    #[gpui::test]
    fn draft_commands_save_without_starting_an_agent_and_remove_restores_a_blank(
        cx: &mut TestAppContext,
    ) {
        let window = conversation(cx);
        window
            .update(cx, |view, _, cx| {
                view.input.update(cx, |i, cx| {
                    i.set_text(" /DRAFT Explore this later".into(), cx)
                });
                view.attachments.push("/tmp/note.txt".into());
                view.send(cx);
                assert!(!view.busy);
                assert!(view.summary.has_messages);
                assert!(
                    view.transcript.read(cx).source_rows().is_empty(),
                    "saved drafts must never enter provider history"
                );
                assert_eq!(
                    view.follow_ups.state.draft.as_ref().unwrap().text,
                    "Explore this later"
                );
                assert!(view.input.read(cx).content.is_empty());
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                let saved = locked(&view.store)
                    .unwrap()
                    .follow_ups(view.summary.id)
                    .unwrap();
                assert_eq!(
                    saved.draft.unwrap().attachments,
                    [std::path::PathBuf::from("/tmp/note.txt")]
                );
                view.input
                    .update(cx, |i, cx| i.set_text("my next message".into(), cx));
                view.draft_action(false, cx);
                assert!(!view.summary.has_messages);
                assert_eq!(view.input.read(cx).content, "my next message");
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, _, _| {
                assert!(!locked(&view.store).unwrap().sessions().unwrap()[0].has_messages);
            })
            .unwrap();
    }

    #[gpui::test]
    fn sending_a_saved_draft_preserves_the_new_composer(cx: &mut TestAppContext) {
        let window = conversation(cx);
        cx.update(|cx| {
            cx.update_global::<crate::settings::Preferences, _>(|prefs, _| {
                prefs.follow_up = "steer".into()
            })
        });
        let (controls, received) = std::sync::mpsc::channel();
        window
            .update(cx, |view, _, cx| {
                view.input
                    .update(cx, |i, cx| i.set_text("/draft send later".into(), cx));
                view.send(cx);
                view.busy = true;
                view.controls = Some(controls);
                view.input
                    .update(cx, |i, cx| i.set_text("keep typing".into(), cx));
                view.attachments.push("/tmp/new-file.txt".into());
                view.draft_action(true, cx);
            })
            .unwrap();
        cx.run_until_parked();
        assert!(received.try_recv().is_err());
        window
            .update(cx, |view, _, cx| {
                let message = &view.follow_ups.state.messages[0];
                assert!(!message.steer);
                assert_eq!(message.text, "send later");
                assert!(message.attachments.is_empty());
                assert_eq!(view.input.read(cx).content, "keep typing");
                assert_eq!(
                    view.attachments,
                    [std::path::PathBuf::from("/tmp/new-file.txt")]
                );
                assert!(view.follow_ups.state.draft.is_none());
            })
            .unwrap();
    }
}
