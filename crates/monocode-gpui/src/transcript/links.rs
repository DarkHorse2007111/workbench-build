//! AgentMarkdown's file-link actions, with browser actions for web links.
use super::*;
use crate::popover::{Menu, MenuAction, MenuEvent, MenuItem, menu_popover};
use gpui::{AnyElement, App, Entity, Point, Subscription, WeakEntity};
use monocode_core::files;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct State {
    pub(super) open: Option<OpenMenu>,
    error: Option<String>,
}
pub(super) struct OpenMenu {
    position: Point<Pixels>,
    menu: Entity<Menu>,
    _events: Subscription,
}
enum Target {
    File {
        path: String,
        location: Option<(usize, usize)>,
        base: Option<String>,
    },
    Web(String),
}
impl Target {
    fn resolve(url: &str, base: Option<&str>) -> Option<Self> {
        let lower = url.to_ascii_lowercase();
        if lower.starts_with("https://")
            || lower.starts_with("http://")
            || lower.starts_with("mailto:")
        {
            return Some(Self::Web(url.into()));
        }
        if url.is_empty()
            || url.starts_with(['#', '?'])
            || (url.contains("://") && !lower.starts_with("file://"))
        {
            return None;
        }
        let (path, location) = crate::file_editor::file_location(url, base.unwrap_or(""));
        if !Path::new(&path).is_absolute() {
            return None;
        }
        Some(Self::File {
            path,
            location,
            base: base.map(str::to_owned),
        })
    }
    fn items(&self) -> Vec<MenuItem> {
        match self {
            Self::Web(_) => vec![
                MenuAction::new("open-web", crate::i18n::t("docs.open_link")).into(),
                MenuAction::new("copy-link", crate::i18n::t("docs.copy_link")).into(),
            ],
            Self::File { base, .. } => {
                let reveal = if cfg!(target_os = "macos") {
                    crate::i18n::t("docs.reveal.finder")
                } else if cfg!(target_os = "windows") {
                    crate::i18n::t("docs.reveal.explorer")
                } else {
                    crate::i18n::t("docs.reveal.folder")
                };
                let mut items = vec![
                    MenuAction::new("open-monocode", crate::i18n::t("docs.open_in_app")).into(),
                    MenuAction::new("open-default", crate::i18n::t("docs.open_default")).into(),
                    MenuAction::new("reveal", reveal).into(),
                    MenuItem::Separator,
                    MenuAction::new("copy-path", crate::i18n::t("docs.copy_path_menu")).into(),
                ];
                if base.is_some() {
                    items.push(
                        MenuAction::new(
                            "copy-relative-path",
                            crate::i18n::t("docs.copy_relative_path"),
                        )
                        .into(),
                    );
                }
                items
            }
        }
    }
}
/// Strings a tool call carries: its JSON arguments (including desktop
/// metadata such as a shell command's `title`), display metadata and output.
fn tool_texts(call: &ToolCall) -> Vec<String> {
    fn json_strings(value: &serde_json::Value, out: &mut Vec<String>) {
        match value {
            serde_json::Value::String(text) => out.push(text.clone()),
            serde_json::Value::Array(items) => {
                for item in items {
                    json_strings(item, out);
                }
            }
            serde_json::Value::Object(map) => {
                for item in map.values() {
                    json_strings(item, out);
                }
            }
            _ => {}
        }
    }
    let mut texts = Vec::new();
    match serde_json::from_str::<serde_json::Value>(&call.input) {
        Ok(value) => json_strings(&value, &mut texts),
        Err(_) => texts.push(call.input.clone()),
    }
    if let Some(display) = &call.display {
        json_strings(display, &mut texts);
    }
    texts.push(call.output.clone());
    texts
}

fn looks_like_path(text: &str) -> bool {
    text.starts_with('/')
        || text.starts_with("~/")
        || text.starts_with("$HOME/")
        || text.starts_with("${HOME}/")
        || text
            .get(..7)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("file://"))
}

/// Absolute paths mentioned in free text such as a shell command, tool output
/// or a reply: quoted spans first, since iCloud paths hold spaces
/// (`"/Users/me/Library/Mobile Documents/…"`), then bare tokens.
fn mentioned_paths(text: &str) -> Vec<String> {
    const QUOTES: [(char, char); 6] = [
        ('"', '"'),
        ('\'', '\''),
        ('`', '`'),
        ('“', '”'),
        ('「', '」'),
        ('『', '』'),
    ];
    let mut found: Vec<String> = Vec::new();
    for (open, close) in QUOTES {
        let mut rest = text;
        while let Some(start) = rest.find(open) {
            let after = &rest[start + open.len_utf8()..];
            let Some(end) = after.find(close) else {
                break;
            };
            let span = after[..end].trim();
            if !span.contains('\n') && looks_like_path(span) {
                found.push(span.to_owned());
            }
            rest = &after[end + close.len_utf8()..];
        }
    }
    // Shell-escaped spaces (`Mobile\ Documents`) stay inside one token.
    let unescaped = text.replace("\\ ", "\u{1}");
    const BREAKS: [char; 19] = [
        '"', '\'', '`', '(', ')', '[', ']', '<', '>', ',', ';', '|', '&', '“', '”', '「', '」',
        '『', '』',
    ];
    const TRAILING: [char; 14] = [
        '.', ',', ':', ';', '*', '!', '?', '。', '，', '、', '；', '：', '！', '？',
    ];
    for token in unescaped.split(|c: char| c.is_whitespace() || BREAKS.contains(&c)) {
        let token = token.rsplit_once('=').map_or(token, |(_, value)| value);
        let token = token
            .trim_start_matches('*')
            .trim_end_matches(TRAILING)
            .replace('\u{1}', " ");
        if looks_like_path(&token) && !found.contains(&token) {
            found.push(token);
        }
    }
    found
}

/// An absolute path from a mentioned path string, expanding `~`, `$HOME`,
/// `file://` and percent escapes.
fn mentioned_path(raw: &str, home: Option<&Path>) -> Option<PathBuf> {
    let home_relative = raw
        .strip_prefix("$HOME/")
        .or_else(|| raw.strip_prefix("${HOME}/"));
    let path = if let Some(rest) = home_relative {
        home?.join(rest)
    } else {
        PathBuf::from(crate::file_editor::file_location(raw, "").0)
    };
    let path = PathBuf::from(path.to_string_lossy().trim_end_matches('/'));
    (path.is_absolute() && !files::remote::is_remote(&path)).then_some(path)
}

/// Finder breadcrumbs that name a folder by its place in the sidebar, such
/// as `iCloud 云盘 › 归档资料 › 示例项目` or `iCloud Drive > A > B`, mapped to
/// real folders under `home`, deepest first.
fn breadcrumb_dirs(text: &str, home: &Path) -> Vec<PathBuf> {
    const ICLOUD: &str = "Library/Mobile Documents/com~apple~CloudDocs";
    const ROOTS: [(&str, &str); 15] = [
        ("iCloud 云盘", ICLOUD),
        ("iCloud云盘", ICLOUD),
        ("iCloud 雲碟", ICLOUD),
        ("iCloud 云端硬盘", ICLOUD),
        ("iCloud Drive", ICLOUD),
        ("桌面", "Desktop"),
        ("Desktop", "Desktop"),
        ("デスクトップ", "Desktop"),
        ("下载", "Downloads"),
        ("下載", "Downloads"),
        ("Downloads", "Downloads"),
        ("ダウンロード", "Downloads"),
        ("文稿", "Documents"),
        ("Documents", "Documents"),
        ("書類", "Documents"),
    ];
    const SEPARATORS: [char; 6] = ['›', '>', '»', '▸', '→', '/'];
    let mut dirs = Vec::new();
    for line in text.lines() {
        for (label, root) in ROOTS {
            let mut rest = line;
            while let Some(at) = rest.find(label) {
                rest = &rest[at + label.len()..];
                let crumb = rest
                    .split(['`', '"', '“', '”', '「', '」', '。', '|'])
                    .next()
                    .unwrap_or("")
                    .trim_start();
                if !crumb.starts_with(SEPARATORS) {
                    continue;
                }
                let mut dir = home.join(root);
                let mut chain = vec![dir.clone()];
                for part in crumb.split(SEPARATORS) {
                    let part = part
                        .trim()
                        .trim_matches('*')
                        .trim_end_matches([':', '：', ',', '，'])
                        .trim();
                    if part.is_empty() || part == "." || part == ".." {
                        continue;
                    }
                    dir = dir.join(part);
                    chain.push(dir.clone());
                }
                if chain.len() > 1 {
                    dirs.extend(chain.into_iter().rev());
                }
            }
        }
    }
    dirs
}

/// Looks for a wanted file inside or beside the folders a conversation names.
/// A mentioned folder may hold it; a mentioned file's folder usually holds
/// its siblings, which is how a listed `表格.pdf` follows an earlier
/// `open -R "$D/手册.pdf"`.
struct NearbyFinder<'a> {
    wanted: &'a std::ffi::OsStr,
    relative: Option<&'a Path>,
    home: Option<PathBuf>,
    seen: HashSet<PathBuf>,
    budget: usize,
}
impl<'a> NearbyFinder<'a> {
    fn new(wanted: &'a std::ffi::OsStr, relative: Option<&'a Path>, home: Option<PathBuf>) -> Self {
        Self {
            wanted,
            relative,
            home,
            seen: HashSet::new(),
            budget: 4096,
        }
    }
    fn in_dir(&mut self, dir: &Path) -> Option<PathBuf> {
        if self.budget == 0 || !self.seen.insert(dir.to_path_buf()) {
            return None;
        }
        self.budget -= 1;
        if let Some(relative) = self.relative {
            let candidate = dir.join(relative);
            if candidate.exists() {
                return Some(candidate);
            }
        }
        let candidate = dir.join(self.wanted);
        candidate.exists().then_some(candidate)
    }
    fn near(&mut self, path: &Path) -> Option<PathBuf> {
        if path.file_name() == Some(self.wanted) && path.exists() {
            return Some(path.to_path_buf());
        }
        if path.is_dir()
            && let Some(found) = self.in_dir(path)
        {
            return Some(found);
        }
        let parent = path.parent()?;
        if parent.as_os_str().is_empty() || !parent.is_dir() {
            return None;
        }
        self.in_dir(parent)
    }
    fn in_text(&mut self, text: &str) -> Option<PathBuf> {
        for raw in mentioned_paths(text) {
            if let Some(path) = mentioned_path(&raw, self.home.as_deref())
                && let Some(found) = self.near(&path)
            {
                return Some(found);
            }
        }
        let home = self.home.clone()?;
        for dir in breadcrumb_dirs(text, &home) {
            if let Some(found) = self.in_dir(&dir) {
                return Some(found);
            }
        }
        None
    }
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
}

/// Route a file link to the transcript that rendered it. `window.dispatch_action`
/// follows keyboard focus, which is usually still in the composer when someone
/// double-clicks a chip above it, so the action would skip the transcript and
/// reach a pane that only knows the project folder. Falls back to the focused
/// pane when the transcript is gone or leaves the link to the editor.
pub(crate) fn open_transcript_file(
    view: &WeakEntity<TranscriptView>,
    raw: &str,
    default_app: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let handled = view
        .update(cx, |view, cx| {
            view.open_conversation_file(raw, default_app, window, cx)
        })
        .unwrap_or(false);
    if handled {
        return;
    }
    let raw = raw.trim().to_owned();
    if default_app {
        window.dispatch_action(
            Box::new(crate::file_editor::OpenPathWithDefaultApp(raw)),
            cx,
        );
    } else {
        window.dispatch_action(Box::new(crate::file_editor::OpenPath(raw)), cx);
    }
}

impl TranscriptView {
    pub(super) fn resolve_conversation_file_path(&self, raw: &str) -> Option<PathBuf> {
        self.resolve_conversation_file_path_in(raw, home_dir())
    }

    /// `home` anchors `~`, `$HOME` and Finder breadcrumbs such as `iCloud 云盘 › …`.
    fn resolve_conversation_file_path_in(
        &self,
        raw: &str,
        home: Option<PathBuf>,
    ) -> Option<PathBuf> {
        let raw = raw.trim();
        let base = self.file_link_base.as_deref().unwrap_or("");
        if let Some(path) = crate::file_editor::resolve_existing_local_path(raw, base) {
            return Some(path);
        }
        if !markdown::is_local_file_target(raw) {
            return None;
        }
        let (candidate, _) = crate::file_editor::file_location(raw, base);
        let candidate = PathBuf::from(candidate);
        let wanted = candidate.file_name()?;
        // `归档资料/手册.pdf` keeps its folders when joined under a mention.
        let relative: Option<&Path> = if candidate.is_relative() {
            Some(candidate.as_path())
        } else if !base.is_empty() {
            candidate.strip_prefix(base).ok()
        } else {
            None
        };
        let relative = relative.filter(|relative| {
            relative.components().count() > 1
                && relative
                    .components()
                    .all(|part| matches!(part, std::path::Component::Normal(_)))
        });
        for message in self.messages.iter().rev() {
            for attachment in message.attachments.iter().rev() {
                if let Some(path) = attachment.path()
                    && path.file_name() == Some(wanted)
                    && let Some(existing) = crate::file_editor::resolve_existing_local_path(
                        &path.to_string_lossy(),
                        base,
                    )
                {
                    return Some(existing);
                }
            }
        }
        let mut finder = NearbyFinder::new(wanted, relative, home);
        // Newest first across tool calls and replies, folded or not: a
        // finished turn folds its tools out of `rows`, but `source` keeps them.
        for row in self.source.iter().rev() {
            if row.role == "tool"
                && let Ok(call) = serde_json::from_str::<ToolCall>(&row.text)
            {
                let shown = call.presentation_in(self.file_link_base.as_deref());
                let paths = shown.file_path.iter().chain(
                    shown
                        .steps
                        .iter()
                        .filter_map(|step| step.file_path.as_ref()),
                );
                for path_str in paths {
                    let (path, _) = crate::file_editor::file_location(path_str, base);
                    let path = PathBuf::from(path);
                    if path.is_absolute()
                        && let Some(found) = finder.near(&path)
                    {
                        return Some(found);
                    }
                }
                for text in tool_texts(&call) {
                    if let Some(found) = finder.in_text(&text) {
                        return Some(found);
                    }
                }
            } else if let Some(found) = finder.in_text(&row.text) {
                return Some(found);
            }
        }
        None
    }

    /// Open a file link from this conversation, resolving names the reply
    /// only mentioned in passing. Returns whether the link was handled here.
    pub(super) fn open_conversation_file(
        &mut self,
        raw: &str,
        default_app: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let raw = raw.trim();
        if !markdown::is_local_file_target(raw) {
            return false;
        }
        if default_app || crate::file_editor::prefers_default_app_raw(raw) {
            if let Some(path) = self.resolve_conversation_file_path(raw) {
                crate::file_editor::open_resolved_path_with_default_app(path, cx);
                return true;
            }
            if let Some(name) = crate::file_editor::spotlight_file_name(raw) {
                self.open_with_spotlight(name, cx);
                return true;
            }
            return false;
        }
        let base = self.file_link_base.clone().unwrap_or_default();
        let (candidate, location) = crate::file_editor::file_location(raw, &base);
        if Path::new(&candidate).exists() {
            return false;
        }
        let Some(found) = self.resolve_conversation_file_path(raw) else {
            return false;
        };
        let found = found.to_string_lossy().into_owned();
        let target = location.map_or_else(
            || found.clone(),
            |(line, column)| format!("{found}:{line}:{column}"),
        );
        window.dispatch_action(Box::new(crate::file_editor::OpenPath(target)), cx);
        true
    }

    /// Nothing in the conversation says where the file lives: ask Spotlight
    /// off the UI thread, and say so if it finds nothing.
    fn open_with_spotlight(&mut self, name: String, cx: &mut Context<Self>) {
        if !crate::file_editor::should_search_spotlight(&name) {
            return;
        }
        let work = cx
            .background_executor()
            .spawn(async move { crate::file_editor::spotlight_open(&name) });
        cx.spawn(async move |this, cx| {
            if let Err(error) = work.await {
                let _ = this.update(cx, |this, cx| {
                    let action = crate::i18n::t("error.action_open_default");
                    this.links.error = Some(crate::i18n::tf(
                        "error.link_action",
                        &[("action", action), ("error", &error)],
                    ));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn open_path_with_default_app(
        &mut self,
        request: &crate::file_editor::OpenPathWithDefaultApp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open_conversation_file(&request.0, true, window, cx) {
            cx.stop_propagation();
            return;
        }
        let base = self.file_link_base.as_deref().unwrap_or("");
        let (resolved, _) = crate::file_editor::file_location(&request.0, base);
        if self.file_link_base.is_some() || Path::new(&resolved).is_absolute() {
            cx.stop_propagation();
        }
    }

    /// A single click reaching the transcript through focus: resolve a name
    /// the conversation mentioned before the pane opens it against its cwd.
    pub(super) fn open_path(
        &mut self,
        request: &crate::file_editor::OpenPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open_conversation_file(&request.0, false, window, cx) {
            cx.stop_propagation();
        }
    }

    pub(super) fn open_link_menu(
        &mut self,
        request: &markdown::LinkMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = match Target::resolve(&request.url, self.file_link_base.as_deref()) {
            Some(Target::File {
                mut path,
                location,
                base,
            }) => {
                if !Path::new(&path).exists()
                    && let Some(found) = self.resolve_conversation_file_path(&request.url)
                {
                    path = found.to_string_lossy().into_owned();
                }
                Target::File {
                    path,
                    location,
                    base,
                }
            }
            Some(web) => web,
            None => {
                let Some(found) = self.resolve_conversation_file_path(&request.url) else {
                    return;
                };
                Target::File {
                    path: found.to_string_lossy().into_owned(),
                    location: None,
                    base: self.file_link_base.clone(),
                }
            }
        };
        self.selection.hide_menu();
        self.links.error = None;
        self.links.open = None;
        // Replacing an open menu must restore to the transcript, rather than
        // retaining a focus handle owned by the menu that is being discarded.
        if let Some(focus) = &self.selection_focus {
            window.focus(focus, cx);
        }
        let label = if matches!(&target, Target::File { .. }) {
            crate::i18n::t("docs.file_link_actions")
        } else {
            crate::i18n::t("docs.link_actions")
        };
        let menu = cx.new(|cx| Menu::new(label, target.items(), window, cx));
        let events = cx.subscribe_in(
            &menu,
            window,
            move |this, _, event: &MenuEvent, window, cx| {
                this.links.open = None;
                if let MenuEvent::Picked(id, _) = event {
                    this.run_link_action(id, &target, window, cx);
                }
                cx.notify();
            },
        );
        self.links.open = Some(OpenMenu {
            position: request.position,
            menu,
            _events: events,
        });
        cx.stop_propagation();
        cx.notify();
    }
    fn run_link_action(
        &mut self,
        action: &str,
        target: &Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (action, target) {
            ("open-web", Target::Web(url)) => markdown::open_web_url(url, cx),
            ("copy-link", Target::Web(url)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(url.clone()))
            }
            ("open-monocode", Target::File { path, location, .. }) => {
                let target = location.map_or_else(
                    || path.clone(),
                    |(line, column)| format!("{path}:{line}:{column}"),
                );
                window.dispatch_action(Box::new(crate::file_editor::OpenPath(target)), cx);
            }
            ("copy-path", Target::File { path, .. }) => {
                cx.write_to_clipboard(ClipboardItem::new_string(path.clone()))
            }
            ("copy-relative-path", Target::File { path, base, .. }) => cx.write_to_clipboard(
                ClipboardItem::new_string(files::display_path(path, base.as_deref())),
            ),
            ("open-default" | "reveal", Target::File { path, .. }) => {
                let path = path.clone();
                let external = action == "open-default";
                // Nothing at the link's path: let Spotlight find the original.
                let search = if Path::new(&path).exists() {
                    None
                } else {
                    crate::file_editor::spotlight_file_name(&path)
                };
                let work = cx.background_executor().spawn(async move {
                    let path = search
                        .and_then(|name| crate::file_editor::spotlight_find(&name))
                        .unwrap_or_else(move || PathBuf::from(path));
                    if external {
                        files::open_path_with_default_app(&path)
                    } else {
                        files::reveal_path(&path)
                    }
                });
                cx.spawn(async move |this, cx| {
                    if let Err(error) = work.await {
                        let _ = this.update(cx, |this, cx| {
                            let action = if external {
                                crate::i18n::t("error.action_open_default")
                            } else {
                                crate::i18n::t("error.action_file")
                            };
                            this.links.error = Some(crate::i18n::tf(
                                "error.link_action",
                                &[("action", action), ("error", &error.to_string())],
                            ));
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
            _ => {}
        }
    }
    pub(super) fn link_overlays(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .absolute()
            .inset_0()
            .when_some(self.links.open.as_ref(), |d, open| {
                d.child(
                    menu_popover(&open.menu, Anchor::Point(open.position), cx)
                        .allow_outside_press(),
                )
            })
            .when_some(self.links.error.as_ref(), |d, error| {
                d.child(
                    div()
                        .id("transcript-link-error")
                        .role(Role::Alert)
                        .absolute()
                        .bottom(px(16.))
                        .right(px(16.))
                        .max_w(px(384.))
                        .flex()
                        .items_start()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .rounded(px(12.))
                        .border_1()
                        .border_color(rgb(0xf87171))
                        .bg(rgb(0x252525))
                        .text_size(px(12.))
                        .text_color(rgb(0xfca5a5))
                        .child(error.clone())
                        .child(
                            div()
                                .id("dismiss-link-error")
                                .role(Role::Button)
                                .aria_label(crate::i18n::t("docs.dismiss_file_error"))
                                .flex_shrink_0()
                                .cursor_pointer()
                                .child(crate::i18n::t("common.dismiss"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.links.error = None;
                                    cx.notify();
                                })),
                        ),
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    fn bare_pdf_chip_resolves_attached_icloud_file_in_conversation(cx: &mut TestAppContext) {
        let root = std::env::temp_dir().join(format!(
            "monocode-transcript-icloud-{} Mobile Documents",
            std::process::id()
        ));
        let docs = root.join("com~apple~CloudDocs");
        std::fs::create_dir_all(&docs).unwrap();
        let pdf = docs.join("手册_示例_文档.pdf");
        std::fs::write(&pdf, b"%PDF-1.4\n").unwrap();

        let manifest = serde_json::json!([{
            "name": "手册_示例_文档.pdf",
            "path": pdf.to_string_lossy(),
            "mimeType": "application/pdf",
        }])
        .to_string();

        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|_| TranscriptView::new())
            })
            .unwrap()
        });
        window
            .update(cx, |view, _, cx| {
                view.file_link_base = Some("/unrelated/workspace".into());
                view.patch(
                    0,
                    vec![
                        Row {
                            role: "user".into(),
                            text: "请帮我看一下这份手册".into(),
                            first: true,
                            sent_at: None,
                        },
                        Row {
                            role: monocode_core::transcript::attachments::ROLE.into(),
                            text: manifest,
                            first: false,
                            sent_at: None,
                        },
                    ],
                    cx,
                );
                assert_eq!(
                    view.resolve_conversation_file_path("手册_示例_文档.pdf"),
                    Some(pdf.clone())
                );
                assert_eq!(
                    view.resolve_conversation_file_path(
                        "/unrelated/workspace/手册_示例_文档.pdf"
                    ),
                    Some(pdf.clone())
                );
                assert_eq!(view.resolve_conversation_file_path("不存在_示例.pdf"), None);
            })
            .unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A fake home holding a nested iCloud folder, so a test never depends on
    /// what the machine running it has on disk.
    struct SampleIcloudFolder {
        root: std::path::PathBuf,
        home: std::path::PathBuf,
        dir: std::path::PathBuf,
    }
    impl SampleIcloudFolder {
        fn new(tag: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "monocode-links-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            let home = root.join("home");
            let dir = home
                .join("Library/Mobile Documents/com~apple~CloudDocs")
                .join("归档资料")
                .join("示例项目（第一期）");
            std::fs::create_dir_all(&dir).unwrap();
            for name in [
                "手册_示例_文档.pdf",
                "表格_全9页_示例.pdf",
                "附件_示例_文档.pdf",
                "清单一览_封面.pdf",
                "notes_sample.txt",
            ] {
                std::fs::write(dir.join(name), b"%PDF-1.4\n").unwrap();
            }
            std::fs::create_dir_all(home.join("cwd")).unwrap();
            Self { root, home, dir }
        }
        fn cwd(&self) -> String {
            self.home.join("cwd").to_string_lossy().into_owned()
        }
        /// The bash call and the reply from a sample conversation.
        fn rows(&self) -> Vec<Row> {
            let command = format!(
                "D=\"{}\" && open -R \"$D/手册_示例_文档.pdf\" && echo SELECTED",
                self.dir.display()
            );
            let mut call = ToolCall::new("call-open", "Bash");
            call.input = serde_json::json!({
                "__desktop": { "title": command, "kind": "other" },
                "rawInput": { "command": command },
            })
            .to_string();
            call.output = "SELECTED\n".into();
            call.state = ToolState::Completed;
            vec![
                Row {
                    role: "user".into(),
                    text: "帮我在访达里找到示例项目的手册".into(),
                    first: true,
                    sent_at: None,
                },
                Row {
                    role: "tool".into(),
                    text: serde_json::to_string(&call).unwrap(),
                    first: true,
                    sent_at: None,
                },
                Row {
                    role: "assistant".into(),
                    text: REPLY.into(),
                    first: true,
                    sent_at: None,
                },
            ]
        }
    }
    impl Drop for SampleIcloudFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
    const REPLY: &str = "访达已经打开，`手册_示例_文档.pdf` 处于选中状态。\n\n位置：`iCloud 云盘 › 归档资料 › 示例项目（第一期）`\n\n同一个文件夹里还有：\n- `手册_示例_文档.pdf`：13 页的完整说明手册，注意事项在第 8 页\n- `表格_全9页_示例.pdf`：全套空白表格\n- `附件_示例_文档.pdf`：单独抽出来的附件那一页\n- `清单一览_封面.pdf`：文件清单的封面\n";

    #[test]
    fn mentioned_paths_keep_quoted_icloud_folders_with_spaces_and_cjk() {
        let dir = "/Users/alice/Library/Mobile Documents/com~apple~CloudDocs/归档资料/示例项目（第一期）";
        let command =
            format!("D=\"{dir}\" && open -R \"$D/手册_示例_文档.pdf\" && echo SELECTED");
        let paths = mentioned_paths(&command);
        assert!(paths.iter().any(|path| path == dir), "{paths:?}");
        let escaped = mentioned_paths(
            "ls ~/Library/Mobile\\ Documents/com~apple~CloudDocs/归档资料, then 'file:///tmp/a%20b/x.pdf'.",
        );
        assert!(
            escaped
                .iter()
                .any(|path| path == "~/Library/Mobile Documents/com~apple~CloudDocs/归档资料"),
            "{escaped:?}"
        );
        assert!(escaped.iter().any(|path| path == "file:///tmp/a%20b/x.pdf"));
        assert!(mentioned_paths("手册_示例_文档.pdf と notes.txt").is_empty());
    }

    #[test]
    fn finder_breadcrumbs_map_to_icloud_and_home_folders() {
        let home = Path::new("/Users/someone");
        let icloud = home.join("Library/Mobile Documents/com~apple~CloudDocs");
        let dirs = breadcrumb_dirs(
            "位置：`iCloud 云盘 › 归档资料 › 示例项目（第一期）`",
            home,
        );
        assert_eq!(
            dirs,
            vec![
                icloud.join("归档资料").join("示例项目（第一期）"),
                icloud.join("归档资料"),
                icloud.clone(),
            ]
        );
        let english = breadcrumb_dirs("Saved to iCloud Drive > Apps > Forms.", home);
        assert_eq!(english.first(), Some(&icloud.join("Apps").join("Forms.")));
        assert!(english.contains(&icloud.join("Apps")));
        let desktop = breadcrumb_dirs("放在 桌面 › 项目材料 里了", home);
        assert!(desktop.contains(&home.join("Desktop").join("项目材料 里了")));
        assert!(breadcrumb_dirs("iCloud 云盘里没有这个文件", home).is_empty());
    }

    #[gpui::test]
    fn bash_quoted_icloud_folder_resolves_sibling_pdfs_listed_in_reply(cx: &mut TestAppContext) {
        let folder = SampleIcloudFolder::new("bash");
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|_| TranscriptView::new())
            })
            .unwrap()
        });
        window
            .update(cx, |view, _, cx| {
                view.file_link_base = Some(folder.cwd());
                view.patch(0, folder.rows(), cx);
                // No home: only the bash command can say where the folder is.
                for name in [
                    "表格_全9页_示例.pdf",
                    "附件_示例_文档.pdf",
                    "清单一览_封面.pdf",
                    "手册_示例_文档.pdf",
                ] {
                    assert_eq!(
                        view.resolve_conversation_file_path_in(name, None),
                        Some(folder.dir.join(name)),
                        "bare {name}"
                    );
                    // Chips arrive already joined to the session's cwd.
                    assert_eq!(
                        view.resolve_conversation_file_path_in(
                            &format!("{}/{name}", folder.cwd()),
                            None
                        ),
                        Some(folder.dir.join(name)),
                        "cwd-joined {name}"
                    );
                }
                assert_eq!(
                    view.resolve_conversation_file_path_in("不存在_示例.pdf", None),
                    None
                );
            })
            .unwrap();
    }

    #[gpui::test]
    fn icloud_breadcrumb_in_reply_resolves_listed_pdf(cx: &mut TestAppContext) {
        let folder = SampleIcloudFolder::new("crumb");
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|_| TranscriptView::new())
            })
            .unwrap()
        });
        window
            .update(cx, |view, _, cx| {
                view.file_link_base = Some(folder.cwd());
                // The reply alone, without the bash call that opened Finder.
                let rows = folder.rows().into_iter().filter(|row| row.role != "tool");
                view.patch(0, rows.collect(), cx);
                assert_eq!(
                    view.resolve_conversation_file_path_in(
                        "表格_全9页_示例.pdf",
                        Some(folder.home.clone())
                    ),
                    Some(folder.dir.join("表格_全9页_示例.pdf"))
                );
                assert_eq!(
                    view.resolve_conversation_file_path_in("表格_全9页_示例.pdf", None),
                    None
                );
            })
            .unwrap();
    }

    /// The pane around a transcript: its composer keeps keyboard focus, as it
    /// does when someone finishes typing and double-clicks a chip above.
    struct ComposerHost {
        transcript: Entity<TranscriptView>,
        composer: gpui::FocusHandle,
        editor: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
        default_app: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    }
    impl gpui::Render for ComposerHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let editor = self.editor.clone();
            let default_app = self.default_app.clone();
            let composer = self.composer.clone();
            div()
                .size_full()
                .flex()
                .flex_col()
                .on_action(move |action: &crate::file_editor::OpenPath, _, _| {
                    editor.borrow_mut().push(action.0.clone());
                })
                .on_action(
                    move |action: &crate::file_editor::OpenPathWithDefaultApp, _, _| {
                        default_app.borrow_mut().push(action.0.clone());
                    },
                )
                // The pane hands focus back to its composer after any click.
                .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                    window.focus(&composer, cx);
                })
                .child(div().flex_1().min_h_0().child(self.transcript.clone()))
                .child(
                    div()
                        .id("composer")
                        .track_focus(&self.composer)
                        .h(px(40.))
                        .child("composer"),
                )
        }
    }

    #[gpui::test]
    fn double_clicking_chip_while_composer_has_focus_opens_resolved_original(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| cx.set_reduce_motion(true));
        crate::file_editor::TEST_DEFAULT_APP_OPENS.with(|opens| opens.borrow_mut().clear());
        let folder = SampleIcloudFolder::new("focus");
        let mut rows = folder.rows();
        rows.pop();
        rows.push(Row {
            role: "assistant".into(),
            text: "同一个文件夹里还有 `表格_全9页_示例.pdf` 和 `notes_sample.txt`".into(),
            first: true,
            sent_at: None,
        });
        let editor = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let default_app = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let (host_editor, host_default_app) = (editor.clone(), default_app.clone());
        let cwd = folder.cwd();
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                let transcript = cx.new(|_| TranscriptView::new());
                transcript.update(cx, |view, cx| {
                    view.file_link_base = Some(cwd);
                    view.patch(0, rows, cx);
                });
                let composer = cx.focus_handle();
                window.focus(&composer, cx);
                cx.new(|_| ComposerHost {
                    transcript,
                    composer,
                    editor: host_editor,
                    default_app: host_default_app,
                })
            })
            .unwrap()
        });
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        visual.refresh().unwrap();
        visual.run_until_parked();

        let click = |visual: &mut gpui::VisualTestContext, selector: &'static str, count| {
            let point = visual.debug_bounds(selector).expect(selector).center();
            for click_count in 1..=count {
                visual.simulate_event(gpui::MouseDownEvent {
                    position: point,
                    button: gpui::MouseButton::Left,
                    click_count,
                    first_mouse: false,
                    modifiers: gpui::Modifiers::default(),
                });
                visual.simulate_event(gpui::MouseUpEvent {
                    position: point,
                    button: gpui::MouseButton::Left,
                    click_count,
                    modifiers: gpui::Modifiers::default(),
                });
            }
            visual.run_until_parked();
        };

        click(visual, "file-chip-1", 2);
        let composer_focused = window
            .update(visual, |host, window, _| host.composer.is_focused(window))
            .unwrap();
        assert!(
            composer_focused,
            "the composer must keep focus for this repro"
        );
        let opened = crate::file_editor::TEST_DEFAULT_APP_OPENS.with(|opens| opens.take());
        assert_eq!(opened, vec![folder.dir.join("表格_全9页_示例.pdf")]);

        click(visual, "file-chip-3", 2);
        let opened = crate::file_editor::TEST_DEFAULT_APP_OPENS.with(|opens| opens.take());
        assert_eq!(opened, vec![folder.dir.join("notes_sample.txt")]);
        // The single click of that double-click opens the resolved file, not
        // the missing `<cwd>/notes_sample.txt`.
        assert_eq!(
            editor.borrow().as_slice(),
            &[folder
                .dir
                .join("notes_sample.txt")
                .to_string_lossy()
                .into_owned()]
        );
        assert!(
            default_app.borrow().is_empty(),
            "transcript links must not fall through to the pane: {:?}",
            default_app.borrow()
        );
    }
}
