use super::*;
use gpui::{TestAppContext, WindowHandle};
use monocode_core::store::Store;
use std::path::PathBuf;
use std::sync::Mutex;

fn conversation(cx: &mut TestAppContext) -> WindowHandle<Conversation> {
    let store = Store::open(Path::new(":memory:")).unwrap();
    let mut summary = store.create("codex", "/missing/drop-project").unwrap();
    summary.provider = "fixture".into();
    cx.update(|cx| {
        input::bind(cx);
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

fn temp_folder(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("drop-{name}-{}", std::process::id()));
    let folder = root.join("sample docs folder");
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[gpui::test]
fn dropped_folder_is_cited_by_path_instead_of_rejected(cx: &mut TestAppContext) {
    let folder = temp_folder("cite");
    let file = folder.parent().unwrap().join("notes.txt");
    std::fs::write(&file, "notes").unwrap();
    let window = conversation(cx);
    window
        .update(cx, |view, _, cx| {
            view.input
                .update(cx, |input, cx| input.set_text("Summarise".into(), cx));
            view.add_attachments(vec![folder.clone(), file.clone()], cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |view, _, cx| {
            let reference = monocode_core::composer::folder_reference(&folder);
            assert_eq!(
                view.input.read(cx).content.as_ref(),
                format!("Summarise {reference} ")
            );
            assert_eq!(view.attachments, vec![file.clone()]);
            assert_eq!(view.attachment_error, None);
        })
        .unwrap();
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}

#[gpui::test]
fn sending_a_mono_message_clears_a_stale_attachment_error(cx: &mut TestAppContext) {
    let window = conversation(cx);
    window
        .update(cx, |view, _, cx| {
            view.configure_mono(
                monocode_core::mono::Mono::default(),
                "/tmp".into(),
                Default::default(),
                cx,
            );
            view.attachment_error = Some("/tmp/x is not a file.".into());
            view.input
                .update(cx, |input, cx| input.set_text("hello".into(), cx));
            view.send(cx);
            assert_eq!(view.attachment_error, None);
            assert!(view.input.read(cx).content.is_empty());
        })
        .unwrap();
}

#[gpui::test]
fn sending_a_follow_up_clears_a_stale_attachment_error(cx: &mut TestAppContext) {
    let window = conversation(cx);
    window
        .update(cx, |view, _, _cx| {
            view.attachment_error = Some("/tmp/x is not a file.".into());
            let attachments = view.take_composer_attachments();
            assert!(attachments.is_empty());
            assert_eq!(view.attachment_error, None);
        })
        .unwrap();
}

#[gpui::test]
fn clearing_the_composer_dismisses_the_attachment_error(cx: &mut TestAppContext) {
    let window = conversation(cx);
    window
        .update(cx, |view, _, cx| {
            view.input
                .update(cx, |input, cx| input.set_text("draft".into(), cx));
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |view, _, cx| {
            view.attachment_error = Some("/tmp/x is not a file.".into());
            view.input
                .update(cx, |input, cx| input.set_text(String::new(), cx));
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |view, _, _| assert_eq!(view.attachment_error, None))
        .unwrap();
}

#[gpui::test]
fn leaving_the_composer_dismisses_the_attachment_error(cx: &mut TestAppContext) {
    let window = conversation(cx);
    let other = cx.update(|cx| cx.focus_handle());
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    window
        .update(visual, |view, window, cx| {
            window.activate_window();
            window.focus(&view.input.focus_handle(cx), cx);
        })
        .unwrap();
    visual.refresh().unwrap();
    visual.run_until_parked();
    window
        .update(visual, |view, window, cx| {
            assert!(view.input.focus_handle(cx).is_focused(window));
            view.attachment_error = Some("/tmp/x is not a file.".into());
            window.focus(&other, cx);
        })
        .unwrap();
    visual.refresh().unwrap();
    visual.run_until_parked();
    window
        .update(visual, |view, _, _| assert_eq!(view.attachment_error, None))
        .unwrap();
}

#[gpui::test]
fn dropping_only_a_folder_in_mono_chat_cites_it_and_clears_stale_error(cx: &mut TestAppContext) {
    let folder = temp_folder("mono-only");
    let window = conversation(cx);
    window
        .update(cx, |view, _, cx| {
            view.configure_mono(
                monocode_core::mono::Mono::default(),
                "/tmp".into(),
                Default::default(),
                cx,
            );
            view.input
                .update(cx, |input, cx| input.set_text("Check".into(), cx));
            view.attachment_error = Some("/tmp/old is not a file.".into());
            view.add_attachments(vec![folder.clone()], cx);
            // Classifying the drop stats the path, so it waits for the
            // background executor instead of blocking the UI thread.
            assert!(view.attaching);
            assert_eq!(view.input.read(cx).content.as_ref(), "Check");
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |view, _, cx| {
            assert!(!view.attaching);
            let reference = monocode_core::composer::folder_reference(&folder);
            assert_eq!(
                view.input.read(cx).content.as_ref(),
                format!("Check {reference} ")
            );
            assert!(view.attachments.is_empty());
            assert_eq!(view.attachment_error, None);
        })
        .unwrap();
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}

#[gpui::test]
fn clearing_the_composer_dismisses_error_even_with_existing_attachment(cx: &mut TestAppContext) {
    let window = conversation(cx);
    window
        .update(cx, |view, _, cx| {
            view.attachments.push(PathBuf::from("/tmp/existing.txt"));
            view.input
                .update(cx, |input, cx| input.set_text("draft".into(), cx));
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |view, _, cx| {
            view.attachment_error = Some("/tmp/x is not a file.".into());
            view.input
                .update(cx, |input, cx| input.set_text(String::new(), cx));
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |view, _, _| assert_eq!(view.attachment_error, None))
        .unwrap();
}

#[gpui::test]
fn explicit_clear_attachment_error_dismisses_error_on_session_switch(cx: &mut TestAppContext) {
    let window = conversation(cx);
    window
        .update(cx, |view, _, cx| {
            view.attachment_error = Some("/tmp/x is not a file.".into());
            view.clear_attachment_error(cx);
            assert_eq!(view.attachment_error, None);
        })
        .unwrap();
}

#[gpui::test]
fn a_second_drop_while_the_first_is_classified_is_kept_in_order(cx: &mut TestAppContext) {
    let folder = temp_folder("queued");
    let root = folder.parent().unwrap().to_path_buf();
    let first = root.join("first.txt");
    let second = root.join("second.txt");
    std::fs::write(&first, "1").unwrap();
    std::fs::write(&second, "2").unwrap();
    let window = conversation(cx);
    window
        .update(cx, |view, _, cx| {
            view.add_attachments(vec![first.clone()], cx);
            view.add_attachments(vec![folder.clone(), second.clone()], cx);
            assert!(
                view.attachments.is_empty(),
                "nothing is stat'ed on the UI thread"
            );
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |view, _, cx| {
            assert_eq!(view.attachments, vec![first.clone(), second.clone()]);
            let reference = monocode_core::composer::folder_reference(&folder);
            assert_eq!(
                view.input.read(cx).content.as_ref(),
                format!("{reference} ")
            );
            assert!(!view.attaching);
            assert_eq!(view.attachment_error, None);
        })
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
}
