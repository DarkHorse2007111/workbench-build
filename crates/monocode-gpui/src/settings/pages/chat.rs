//! ChatPage.
use crate::i18n::t;
use crate::settings::SettingsView;
use gpui::{AnyElement, Context};

impl SettingsView {
    pub(super) fn chat_page(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.prefs.clone();
        let transcript = vec![
            self.row(
                Some("transcript-layout"),
                true,
                t("settings.chat.transcript_layout.title"),
                Some(t("settings.chat.transcript_layout.desc").into()),
                vec![self.segmented(
                    "transcript-layout",
                    t("settings.chat.transcript_layout.title"),
                    &p.transcript_layout,
                    &[
                        ("full", t("settings.chat.transcript_layout.full")),
                        ("chat", t("settings.chat.transcript_layout.chat")),
                    ],
                    cx,
                    |this, v, cx| this.update(cx, |p| p.transcript_layout = v.into()),
                )],
            ),
            self.row(
                Some("anchor-prompts"),
                false,
                t("settings.chat.anchor_prompts.title"),
                Some(t("settings.chat.anchor_prompts.desc").into()),
                vec![self.toggle(
                    "anchor-prompts",
                    t("settings.chat.anchor_prompts.title"),
                    p.anchor_prompts,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.anchor_prompts = on),
                )],
            ),
            self.row(
                Some("paced-reveal"),
                false,
                t("settings.chat.paced_reveal.title"),
                Some(t("settings.chat.paced_reveal.desc").into()),
                vec![self.toggle(
                    "paced-reveal",
                    t("settings.chat.paced_reveal.title"),
                    p.paced_reveal,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.paced_reveal = on),
                )],
            ),
            self.row(
                Some("collapse-tool-groups"),
                false,
                t("settings.chat.collapse_tool_groups.title"),
                Some(t("settings.chat.collapse_tool_groups.desc").into()),
                vec![self.toggle(
                    "collapse-tool-groups",
                    t("settings.chat.collapse_tool_groups.title"),
                    p.collapse_tool_groups,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.collapse_tool_groups = on),
                )],
            ),
            self.row(
                Some("fold-finished-work"),
                false,
                t("settings.chat.fold_finished_work.title"),
                Some(t("settings.chat.fold_finished_work.desc").into()),
                vec![self.toggle(
                    "fold-finished-work",
                    t("settings.chat.fold_finished_work.title"),
                    p.fold_finished_work,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.fold_finished_work = on),
                )],
            ),
        ];
        let composer = vec![
            self.row(
                Some("model-controls"),
                true,
                t("settings.chat.model_controls.title"),
                Some(t("settings.chat.model_controls.desc").into()),
                vec![self.segmented(
                    "model-controls",
                    t("settings.chat.model_controls.title"),
                    &p.model_controls,
                    &[
                        ("menu", t("settings.chat.model_controls.menu")),
                        ("beside", t("settings.chat.model_controls.beside")),
                    ],
                    cx,
                    |this, v, cx| this.update(cx, |p| p.model_controls = v.into()),
                )],
            ),
            self.row(
                Some("composer-autocorrect"),
                false,
                t("settings.chat.autocorrect.title"),
                Some(t("settings.chat.autocorrect.desc").into()),
                vec![self.toggle(
                    "composer-autocorrect",
                    t("settings.chat.autocorrect.title"),
                    p.autocorrect,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.autocorrect = on),
                )],
            ),
        ];
        let editor = vec![self.row(
            Some("format-on-save"),
            true,
            t("settings.chat.format_on_save.title"),
            Some(t("settings.chat.format_on_save.desc").into()),
            vec![self.toggle(
                "format-on-save",
                t("settings.chat.format_on_save.title"),
                p.format_on_save,
                false,
                cx,
                |this, on, cx| this.update(cx, |p| p.format_on_save = on),
            )],
        )];
        let review = vec![self.row(
            Some("diff-view"),
            true,
            t("settings.chat.diff_view.title"),
            Some(t("settings.chat.diff_view.desc").into()),
            vec![self.segmented(
                "diff-view",
                t("settings.chat.diff_view.title"),
                &p.diff_view,
                &[
                    ("editor", t("settings.chat.diff_view.editor")),
                    ("unified", t("settings.chat.diff_view.unified")),
                ],
                cx,
                |this, v, cx| this.update(cx, |p| p.diff_view = v.into()),
            )],
        )];
        let extras = vec![
            self.row(
                Some("composer-mascot"),
                true,
                t("settings.chat.composer_mascot.title"),
                Some(t("settings.chat.composer_mascot.desc").into()),
                vec![self.toggle(
                    "composer-mascot",
                    t("settings.chat.composer_mascot.title"),
                    p.composer_mascot,
                    false,
                    cx,
                    |this, on, cx| this.update(cx, |p| p.composer_mascot = on),
                )],
            ),
            self.row(
                Some("empty-session"),
                false,
                t("settings.chat.empty_session.title"),
                Some(t("settings.chat.empty_session.desc").into()),
                vec![self.segmented(
                    "empty-session",
                    t("settings.chat.empty_session.title"),
                    &p.empty_session,
                    &[
                        ("ink", t("settings.chat.empty_session.ink")),
                        ("games", t("settings.chat.empty_session.games")),
                        ("none", t("settings.chat.empty_session.off")),
                    ],
                    cx,
                    |this, v, cx| this.update(cx, |p| p.empty_session = v.into()),
                )],
            ),
        ];
        vec![
            self.group(
                None,
                true,
                t("settings.chat.group.transcript"),
                None,
                None,
                transcript,
            ),
            self.group(
                None,
                false,
                t("settings.chat.group.composer"),
                None,
                None,
                composer,
            ),
            self.group(
                None,
                false,
                t("settings.chat.group.editor"),
                None,
                None,
                editor,
            ),
            self.group(
                None,
                false,
                t("settings.chat.group.code_review"),
                None,
                None,
                review,
            ),
            self.group(
                None,
                false,
                t("settings.chat.group.extras"),
                None,
                None,
                extras,
            ),
        ]
    }
}
