//! The native menu bar, after the Tauri app's `menu.rs`. Items dispatch GPUI
//! actions, so their shortcuts follow the live keymap and items the focused
//! view cannot handle are disabled.
use crate::{
    Quit,
    file_editor::{Find, Format, ReloadFile, Replace, Save, ToggleAutosave, ToggleWordWrap},
    i18n::t,
    input,
    shell::*,
};
use gpui::{App, KeyBinding, Menu, MenuItem, actions};

actions!(application, [Hide, HideOthers, ShowAll]);

/// Opens a Help menu link in the browser.
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = application, no_json)]
pub(crate) struct OpenUrl(pub &'static str);

const REPO: &str = "https://github.com/hardbeat920/monocode";

pub(crate) fn bind(cx: &mut App) {
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|action: &OpenUrl, cx| cx.open_url(action.0));
    cx.on_action(|action: &crate::file_editor::OpenPath, cx| {
        if crate::file_editor::prefers_default_app_raw(&action.0) {
            crate::file_editor::open_path_with_default_app_or_search(&action.0, "", cx);
        } else {
            crate::file_editor::open_path_with_default_app(&action.0, "", cx);
        }
    });
    cx.on_action(|action: &crate::file_editor::OpenPathWithDefaultApp, cx| {
        crate::file_editor::open_path_with_default_app_or_search(&action.0, "", cx);
    });
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-h", Hide, None),
            KeyBinding::new("cmd-alt-h", HideOthers, None),
            KeyBinding::new("cmd-m", MinimizeWindow, None),
        ]);
    }
}

/// Set once the first window has presented a frame.
struct MenuReady;
impl gpui::Global for MenuReady {}

/// Installs the menu bar, called after the first frame is on screen. Setting
/// the main menu makes AppKit check for Writing Tools, which loads a framework
/// on the main thread (about 70 ms), so launch must not wait for it.
pub(crate) fn ready(cx: &mut App) {
    cx.set_global(MenuReady);
    if let Some(prefs) = cx.try_global::<crate::settings::Preferences>().cloned() {
        install(&prefs, cx);
    }
}

pub(crate) fn install(prefs: &crate::settings::Preferences, cx: &mut App) {
    if !cx.has_global::<MenuReady>() {
        return;
    }
    cx.set_menus(vec![
        Menu::new("Monocode Native").items([
            MenuItem::action(t("menu.app.about"), About),
            MenuItem::separator(),
            MenuItem::action(t("menu.app.settings"), OpenSettings),
            MenuItem::action(t("menu.app.check_updates"), CheckForUpdates),
            MenuItem::separator(),
            MenuItem::action(t("menu.app.hide"), Hide),
            MenuItem::action(t("menu.app.hide_others"), HideOthers),
            MenuItem::action(t("menu.app.show_all"), ShowAll),
            MenuItem::separator(),
            MenuItem::action(t("menu.app.quit"), Quit),
        ]),
        Menu::new(t("menu.file")).items([
            MenuItem::action(t("menu.file.open_project"), OpenProject),
            MenuItem::action(t("menu.file.search"), FocusSearch),
            MenuItem::action(t("menu.file.go_to_file"), GoToFile),
            MenuItem::action(t("menu.file.command_palette"), OpenCommandPalette),
            MenuItem::action(t("menu.file.find_in_files"), SearchFiles),
            MenuItem::separator(),
            MenuItem::action(t("menu.file.save"), Save),
            MenuItem::action(t("menu.file.reload_file"), ReloadFile),
            MenuItem::action(t("menu.file.autosave"), ToggleAutosave).checked(prefs.autosave),
            MenuItem::separator(),
            MenuItem::action(t("menu.file.new_tab"), NewCodex),
            MenuItem::action(t("menu.file.new_claude_tab"), NewClaude),
            MenuItem::action(t("menu.file.new_terminal"), NewTerminal),
            MenuItem::action(t("menu.file.split_terminal_right"), SplitTerminal),
            MenuItem::action(t("menu.file.split_pane_right"), SplitRight),
            MenuItem::action(t("menu.file.split_pane_down"), SplitDown),
            MenuItem::action(t("menu.file.close_pane"), CloseTab),
            MenuItem::action(t("menu.file.close_other_tabs"), CloseOtherTabs),
            MenuItem::action(t("menu.file.close_all_tabs"), CloseAllTabs),
            MenuItem::separator(),
            MenuItem::action(t("menu.file.previous_tab"), PreviousTab),
            MenuItem::action(t("menu.file.next_tab"), NextTab),
            MenuItem::action(t("menu.file.back"), VisitBack),
            MenuItem::action(t("menu.file.forward"), VisitForward),
        ]),
        Menu::new(t("menu.edit")).items([
            MenuItem::action(t("menu.edit.undo"), input::Undo),
            MenuItem::action(t("menu.edit.redo"), input::Redo),
            MenuItem::separator(),
            MenuItem::action(t("menu.edit.cut"), input::Cut),
            MenuItem::action(t("menu.edit.copy"), input::Copy),
            MenuItem::action(t("menu.edit.paste"), input::Paste),
            MenuItem::action(t("menu.edit.select_all"), input::SelectAll),
            MenuItem::separator(),
            MenuItem::action(t("menu.edit.find"), Find),
            MenuItem::action(t("menu.edit.replace"), Replace),
            MenuItem::action(t("menu.edit.format_document"), Format),
            MenuItem::action(t("menu.edit.word_wrap"), ToggleWordWrap)
                .checked(prefs.file_word_wrap),
            MenuItem::separator(),
            MenuItem::action(t("menu.edit.fold"), input::FoldCode),
            MenuItem::action(t("menu.edit.unfold"), input::UnfoldCode),
            MenuItem::action(t("menu.edit.fold_all"), input::FoldAll),
            MenuItem::action(t("menu.edit.unfold_all"), input::UnfoldAll),
        ]),
        Menu::new(t("menu.view")).items([
            MenuItem::action(t("menu.view.toggle_sidebar"), ToggleSidebar),
            MenuItem::action(t("menu.view.toggle_session_sidebar"), ToggleRightPanel),
            MenuItem::action(t("menu.view.toggle_layout"), ToggleLayout),
            MenuItem::action(t("menu.view.toggle_workspace_style"), ToggleWorkspaceStyle),
            MenuItem::action(t("menu.view.inbox"), OpenInbox),
            MenuItem::action(t("menu.view.notes"), OpenNotes),
            MenuItem::action(t("menu.view.toggle_terminal"), ToggleTerminal),
            MenuItem::action(t("menu.view.switch_model"), SwitchModel),
            MenuItem::separator(),
            MenuItem::action(t("menu.view.previous_session"), PreviousSession),
            MenuItem::action(t("menu.view.next_session"), NextSession),
            MenuItem::action(t("menu.view.previous_project"), PreviousProject),
            MenuItem::action(t("menu.view.next_project"), NextProject),
            MenuItem::separator(),
            MenuItem::action(t("menu.view.focus_left"), FocusPaneLeft),
            MenuItem::action(t("menu.view.focus_right"), FocusPaneRight),
            MenuItem::action(t("menu.view.focus_up"), FocusPaneUp),
            MenuItem::action(t("menu.view.focus_down"), FocusPaneDown),
            MenuItem::separator(),
            MenuItem::action(t("menu.view.zoom_in"), ZoomIn),
            MenuItem::action(t("menu.view.zoom_out"), ZoomOut),
            MenuItem::action(t("menu.view.reset_zoom"), ResetZoom),
            MenuItem::action(t("menu.view.reload"), Reload),
            MenuItem::separator(),
            MenuItem::action(t("menu.view.sidebar_appearance"), SidebarAppearance),
        ]),
        Menu::new(t("menu.window")).items([
            MenuItem::action(t("menu.window.minimize"), MinimizeWindow),
            MenuItem::action(t("menu.window.zoom"), ZoomWindow),
        ]),
        Menu::new(t("menu.help")).items([
            MenuItem::action(t("menu.help.website"), OpenUrl("https://usemono.dev")),
            MenuItem::action(t("menu.help.github"), OpenUrl(REPO)),
            MenuItem::separator(),
            MenuItem::action(
                t("menu.help.report_bug"),
                OpenUrl(concat!(
                    "https://github.com/hardbeat920/monocode",
                    "/issues/new?template=bug_report.yml"
                )),
            ),
            MenuItem::action(
                t("menu.help.request_feature"),
                OpenUrl(concat!(
                    "https://github.com/hardbeat920/monocode",
                    "/issues/new?template=feature_request.yml"
                )),
            ),
        ]),
    ]);
}
