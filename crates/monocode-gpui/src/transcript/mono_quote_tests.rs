//! Regressions from a Mono chat where a quoted follow-up, a provider
//! handoff and a trailing tool step left the reply blank. The rows mirror the
//! saved session: user (quoted) → empty assistant → providerHandoff tool →
//! full answer → reasoning step → next user message.
use super::*;
use gpui::TestAppContext;

fn row(role: &str, text: &str) -> Row {
    Row {
        role: role.into(),
        text: text.into(),
        first: true,
        sent_at: None,
    }
}

fn handoff() -> String {
    let mut call = ToolCall::new("provider-handoff", monocode_core::tool::HANDOFF);
    call.input = r#"{"from":"Gemini 4 Carbon"}"#.into();
    call.state = ToolState::Completed;
    serde_json::to_string(&call).unwrap()
}

const ANSWER: &str = "我马上查看后台子代理存下的记录。\n\n核查结果已经全部整理完：两版草稿如下。";

fn mono(cx: &mut TestAppContext) -> gpui::Entity<TranscriptView> {
    cx.update(|cx| cx.set_reduce_motion(true));
    cx.new(|_| {
        let mut view = TranscriptView::new();
        view.mono_mode("invader", 0x459cf7, "小助手");
        view
    })
}

/// The assistant prose the transcript draws for the message at `at`.
fn prose(view: &TranscriptView, at: usize) -> String {
    view.rows
        .iter()
        .filter(|r| r.key.0 == at)
        .filter_map(|r| match &r.body {
            Body::Markdown(md) => Some(markdown::row_text(md)),
            Body::Plain(t) => Some(t.to_string()),
            _ => None,
        })
        .collect()
}

#[gpui::test]
fn a_reply_after_a_tool_call_and_before_a_trailing_step_shows_whole(cx: &mut TestAppContext) {
    let view = mono(cx);
    view.update(cx, |view, cx| {
        view.patch(
            0,
            vec![
                row("user", "进度呢"),
                row("assistant", "我已经并行启动了两个 Pro 子代理。"),
                row("user", "> 我已经并行启动了两个 Pro 子代理。\n\n结果呢"),
                row("assistant", ""),
                row("tool", &handoff()),
                row("assistant", ANSWER),
                row("reasoning", "🔧 运行命令：ls"),
                row("user", "？"),
                row("assistant", "怎么啦？"),
            ],
            cx,
        );
        assert!(
            !view.mono_prose_hidden(5),
            "the settled run's answer must not be folded into its work"
        );
        let shown = prose(view, 5);
        assert!(
            shown.contains("我马上查看后台子代理存下的记录。"),
            "{shown:?}"
        );
        assert!(
            shown.contains("两版草稿如下。"),
            "the whole answer renders: {shown:?}"
        );
        assert!(
            prose(view, 3).trim().is_empty(),
            "the empty handoff row draws no bubble"
        );
        assert!(!view.mono_prose_hidden(8));
    });
    // Settling a live run rebuilds from the final rows and keeps the answer.
    view.update(cx, |view, cx| {
        view.streaming(true, cx);
        view.patch(9, vec![row("user", "再给我发一遍")], cx);
        view.patch(10, vec![row("assistant", "")], cx);
        view.patch(11, vec![row("tool", &handoff())], cx);
        view.patch(12, vec![row("assistant", ANSWER)], cx);
        view.patch(13, vec![row("reasoning", "🔧 读取：a.md")], cx);
        view.streaming(false, cx);
        assert!(!view.mono_prose_hidden(12));
        assert!(prose(view, 12).contains("两版草稿如下。"));
    });
}

#[gpui::test]
fn direct_reply_progress_updates_show_live_and_after_settle_while_work_stays_hidden(
    cx: &mut TestAppContext,
) {
    let view = mono(cx);
    view.update(cx, |view, cx| {
        view.streaming(true, cx);
        view.patch(
            0,
            vec![
                row("user", "帮我装一下这个仓库"),
                row("reasoning", "先看看仓库里有没有现成安装包"),
                row(
                    "assistant",
                    "好，我先去看看这个仓库的内容和有没有现成的安装包。",
                ),
            ],
            cx,
        );
        assert!(
            view.mono_prose_hidden(2),
            "a live direct message waits until it is whole"
        );
        assert!(prose(view, 2).is_empty());

        view.patch(3, vec![row("tool", &handoff())], cx);
        assert!(
            !view.mono_prose_hidden(2),
            "the opening sentence shows as soon as work begins"
        );
        assert!(prose(view, 2).contains("先去看看"));

        // A blank placeholder between steps never renders.
        view.patch(4, vec![row("assistant", "   ")], cx);
        view.patch(
            5,
            vec![row(
                "assistant",
                "发现没有现成安装包，准备通过 GitHub Actions 云端构建。",
            )],
            cx,
        );
        assert!(
            view.mono_prose_hidden(4),
            "blank assistant rows stay hidden"
        );
        assert!(
            view.mono_prose_hidden(5),
            "the mid-turn progress update waits until it is whole"
        );

        view.patch(6, vec![row("tool", &handoff())], cx);
        assert!(
            !view.mono_prose_hidden(5),
            "the completed progress update appears live while the next tool runs"
        );
        assert!(prose(view, 5).contains("GitHub Actions"));

        view.patch(
            7,
            vec![row("assistant", "已经开始 fork 仓库并推送云端构建配置。")],
            cx,
        );
        assert!(view.mono_prose_hidden(7));
        view.patch(8, vec![row("tool", &handoff())], cx);
        assert!(
            !view.mono_prose_hidden(7),
            "later progress updates also show live during the same turn"
        );
        assert!(prose(view, 7).contains("fork 仓库"));

        view.patch(9, vec![row("assistant", "云端构建完成，已安装好。")], cx);
        assert!(view.mono_prose_hidden(9));
        view.streaming(false, cx);

        assert!(
            !view.mono_prose_hidden(2),
            "the opening sentence stays visible"
        );
        assert!(
            view.mono_prose_hidden(4),
            "blank rows remain hidden after settle"
        );
        assert!(
            !view.mono_prose_hidden(5),
            "mid-turn progress updates stay visible after settle"
        );
        assert!(!view.mono_prose_hidden(7));
        assert!(!view.mono_prose_hidden(9), "the final answer shows");
        assert!(prose(view, 2).contains("先去看看"));
        assert!(prose(view, 4).is_empty());
        assert!(prose(view, 5).contains("GitHub Actions"));
        assert!(prose(view, 7).contains("fork 仓库"));
        assert!(prose(view, 9).contains("已安装好"));
        assert!(
            !view
                .rows
                .iter()
                .any(|r| matches!(r.body, Body::Tool { .. } | Body::Reasoning)),
            "tool and reasoning rows stay out of the chat"
        );
    });
}

#[gpui::test]
fn internal_notification_interim_prose_still_folds_into_the_work(cx: &mut TestAppContext) {
    let view = mono(cx);
    view.update(cx, |view, cx| {
        view.streaming(true, cx);
        view.patch(
            0,
            vec![
                row("mono-system", "[Scheduled Mono report]"),
                row("reasoning", "想一想"),
                row("assistant", "先看看文件。"),
                row("tool", &handoff()),
                row("assistant", "中间的话。"),
                row("tool", &handoff()),
                row("assistant", "最终结论。"),
            ],
            cx,
        );
        assert!(view.mono_prose_hidden(2));
        assert!(view.mono_prose_hidden(4));
        assert!(view.mono_prose_hidden(6));

        view.streaming(false, cx);
        assert!(
            view.mono_prose_hidden(2),
            "internal notification opening commentary stays hidden"
        );
        assert!(
            view.mono_prose_hidden(4),
            "internal notification interim commentary stays hidden"
        );
        assert!(
            !view.mono_prose_hidden(6),
            "internal notification shows only its final report"
        );
        assert!(prose(view, 2).is_empty());
        assert!(prose(view, 4).is_empty());
        assert!(prose(view, 6).contains("最终结论"));
    });
}

#[gpui::test]
fn a_lone_card_event_never_leaves_an_empty_frame(cx: &mut TestAppContext) {
    let view = mono(cx);
    view.update(cx, |view, cx| {
        view.patch(
            0,
            vec![
                row("user", "发个卡片"),
                row("mono-card", "{}"),
                row("mono-card", "not json"),
                row("mono-card", "  "),
                row("mono-card", r#"{"type":"habit","title":"每天背单词"}"#),
            ],
            cx,
        );
        let cards: Vec<_> = view
            .rows
            .iter()
            .filter(|r| (1..=4).contains(&r.key.0))
            .map(|r| match &r.body {
                Body::MonoCard(v) => format!("card {}", v["title"]),
                Body::Plain(t) => format!("plain {t}"),
                _ => "other".into(),
            })
            .collect();
        assert_eq!(
            cards,
            vec![
                format!("plain {CARD_UNREADABLE}"),
                format!("plain {CARD_UNREADABLE}"),
                "card \"每天背单词\"".to_string(),
            ],
            "unreadable cards say so, blank ones draw nothing"
        );
    });
}

#[gpui::test]
fn a_quoted_prompt_keeps_the_users_words_out_of_the_quote(cx: &mut TestAppContext) {
    let view = mono(cx);
    view.update(cx, |view, cx| {
        view.patch(
            0,
            vec![
                row("user", "进度呢"),
                row("assistant", "我已经并行启动了两个 Pro 子代理。"),
                row("user", "> 我已经并行启动了两个 Pro 子代理。\n\n结果呢"),
                row("assistant", "结果在这里。"),
            ],
            cx,
        );
        let message = view.messages.iter().find(|m| m.start == 2).unwrap();
        assert_eq!(
            message.quote.as_deref(),
            Some("我已经并行启动了两个 Pro 子代理。")
        );
        let bubble = prose(view, 2);
        assert_eq!(
            bubble.trim(),
            "结果呢",
            "the bubble holds only the user's words"
        );
        assert!(
            view.messages
                .iter()
                .find(|m| m.start == 0)
                .unwrap()
                .quote
                .is_none()
        );
    });
}
