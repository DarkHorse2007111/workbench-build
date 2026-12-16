use super::*;
use gpui::{EntityInputHandler, TestAppContext};

#[gpui::test]
fn replace_is_one_undo_and_autosave_formats_with_original_encoding(cx: &mut TestAppContext) {
    let path = std::env::temp_dir().join(format!(
        "monocode-editor-parity-{}.json",
        std::process::id()
    ));
    let original = "\u{feff}{\"word\":\"hello\",\"other\":\"hello\"}\r\n";
    std::fs::write(&path, original).unwrap();
    cx.update(|cx| cx.set_global(crate::settings::Preferences::default()));
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), |_, cx| {
            let git = cx
                .new(|cx| ProjectGit::new(std::env::temp_dir().to_string_lossy().into_owned(), cx));
            cx.new(|cx| FileEditor::new(path.to_string_lossy().into_owned(), git, cx))
        })
        .unwrap()
    });
    cx.run_until_parked();
    window
        .update(cx, |e, w, cx| {
            e.open_search(w, cx);
            e.replace_open = true;
            e.search.update(cx, |i, cx| i.set_text("hello".into(), cx));
            e.replacement
                .update(cx, |i, cx| i.set_text("world".into(), cx));
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |e, _, cx| {
            assert_eq!(e.matches.len(), 2);
            e.replace_matches(true, cx);
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    window
        .update(cx, |e, w, cx| {
            assert!(e.dirty);
            e.dismiss_search(w, cx);
            w.dispatch_action(Box::new(input::Undo), cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |e, w, cx| {
            assert!(!e.dirty);
            e.open_search(w, cx);
            e.find_matches(cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |e, _, cx| {
            assert_eq!(e.matches.len(), 2);
            e.replace_matches(true, cx);
        })
        .unwrap();
    cx.run_until_parked();
    cx.update(|cx| cx.update_global::<crate::settings::Preferences, _>(|p, _| p.autosave = true));
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(999));
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    cx.executor().advance_clock(Duration::from_millis(1));
    cx.run_until_parked();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "\u{feff}{ \"word\": \"world\", \"other\": \"world\" }\r\n"
    );
    window
        .update(cx, |e, _, _| assert!(!e.dirty && !e.saving))
        .unwrap();
    std::fs::remove_file(path).unwrap();
}

#[gpui::test]
fn autosave_refuses_external_edits_even_before_the_file_poll(cx: &mut TestAppContext) {
    let path = std::env::temp_dir().join(format!(
        "monocode-autosave-conflict-{}.txt",
        std::process::id()
    ));
    std::fs::write(&path, "original\n").unwrap();
    cx.update(|cx| {
        cx.set_global(crate::settings::Preferences {
            autosave: true,
            ..Default::default()
        })
    });
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), |_, cx| {
            let git = cx
                .new(|cx| ProjectGit::new(std::env::temp_dir().to_string_lossy().into_owned(), cx));
            cx.new(|cx| FileEditor::new(path.to_string_lossy().into_owned(), git, cx))
        })
        .unwrap()
    });
    cx.run_until_parked();
    window
        .update(cx, |e, w, cx| {
            e.input
                .update(cx, |i, cx| i.replace_text_in_range(None, "draft ", w, cx))
        })
        .unwrap();
    cx.run_until_parked();
    std::fs::write(&path, "external\n").unwrap();
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    window
        .update(cx, |e, _, _| {
            assert!(e.dirty);
            assert!(e.error.as_ref().unwrap().contains("changed on disk"));
        })
        .unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "external\n");
    std::fs::remove_file(path).unwrap();
}

#[gpui::test]
fn saving_a_clean_file_still_applies_the_format_on_save_preference(cx: &mut TestAppContext) {
    let path =
        std::env::temp_dir().join(format!("monocode-clean-format-{}.json", std::process::id()));
    std::fs::write(&path, "{\"value\":1}").unwrap();
    cx.update(|cx| cx.set_global(crate::settings::Preferences::default()));
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), |_, cx| {
            let git = cx
                .new(|cx| ProjectGit::new(std::env::temp_dir().to_string_lossy().into_owned(), cx));
            cx.new(|cx| FileEditor::new(path.to_string_lossy().into_owned(), git, cx))
        })
        .unwrap()
    });
    cx.run_until_parked();
    window
        .update(cx, |e, _, cx| {
            assert!(!e.dirty);
            e.save(cx);
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "{ \"value\": 1 }\n"
    );
    std::fs::remove_file(path).unwrap();
}

#[test]
fn spotlight_query_escapes_quotes_and_wildcards() {
    assert_eq!(spotlight_query("a.txt"), "kMDItemFSName == \"a.txt\"");
    assert_eq!(
        spotlight_query("x\"*\\.md"),
        "kMDItemFSName == \"x\\\"\\*\\\\.md\""
    );
}

#[test]
fn spotlight_ranking_prefers_exact_visible_home_files() {
    let home = PathBuf::from("/Users/me");
    let older = std::time::SystemTime::UNIX_EPOCH;
    let newer = older + std::time::Duration::from_secs(60);
    let pick = |candidates: Vec<(&str, Option<std::time::SystemTime>)>| {
        rank_spotlight_matches(
            "plan.md",
            Some(&home),
            candidates
                .into_iter()
                .map(|(path, time)| (PathBuf::from(path), time))
                .collect(),
        )
    };
    // Trash, hidden folders and relative paths never win.
    assert_eq!(
        pick(vec![
            ("/Users/me/.Trash/plan.md", Some(newer)),
            ("/Users/me/.cache/plan.md", Some(newer)),
            ("plan.md", Some(newer)),
        ]),
        None
    );
    // Exact name beats tier; iCloud beats home; home beats Library and others.
    assert_eq!(
        pick(vec![
            ("/Users/me/Library/Mobile Documents/com~apple~CloudDocs/Plan.MD", None),
            ("/opt/plan.md", None),
        ]),
        Some(PathBuf::from("/opt/plan.md"))
    );
    assert_eq!(
        pick(vec![
            ("/opt/plan.md", Some(newer)),
            ("/Users/me/Library/App/plan.md", Some(newer)),
            ("/Users/me/docs/plan.md", Some(older)),
            ("/Users/me/Library/Mobile Documents/com~apple~CloudDocs/plan.md", Some(older)),
        ]),
        Some(PathBuf::from(
            "/Users/me/Library/Mobile Documents/com~apple~CloudDocs/plan.md"
        ))
    );
    // Within a tier the newest copy wins.
    assert_eq!(
        pick(vec![
            ("/Users/me/a/plan.md", Some(older)),
            ("/Users/me/b/plan.md", Some(newer)),
        ]),
        Some(PathBuf::from("/Users/me/b/plan.md"))
    );
}

#[test]
fn disk_stamp_tracks_size_and_skips_what_it_cannot_stat() {
    let path = std::env::temp_dir().join(format!("monocode-disk-stamp-{}.txt", std::process::id()));
    std::fs::write(&path, "one\n").unwrap();
    let first = disk_stamp(&path).unwrap();
    assert_eq!(disk_stamp(&path), Some(first));
    std::fs::write(&path, "two lines\n").unwrap();
    assert_ne!(disk_stamp(&path), Some(first));
    std::fs::remove_file(&path).unwrap();
    assert_eq!(disk_stamp(&path), None);
    assert_eq!(disk_stamp(&std::env::temp_dir()), None);
    assert_eq!(disk_stamp(std::path::Path::new("remote://env/file.txt")), None);
}
