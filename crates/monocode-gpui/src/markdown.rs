//! GPUI port of AgentMarkdown.tsx and its .agent-markdown CSS.
mod cache;
pub(crate) mod mermaid;
mod search;
use crate::markdown_model::{Block, InlineRun, TableAlign};
use crate::syntax::HighlightedDocument;
use crate::theme::*;
use crate::transcript::selection::TextSelection;
pub(crate) use cache::{PreparedRow, RenderCache};
use gpui::Window;
use gpui::{
    AnyElement, App, ClickEvent, Div, FontStyle, FontWeight, HighlightStyle, InteractiveText,
    MouseButton, Pixels, Point, Role, SharedString, StrikethroughStyle, StyledText, div,
    prelude::*, px, rgb,
};
pub(crate) use search::{mark_row, mark_styles, row_text};

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = markdown, no_json)]
pub(crate) struct LinkMenu {
    pub url: String,
    pub position: Point<Pixels>,
}

pub(crate) fn link_menu(url: &str, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    window.dispatch_action(
        Box::new(LinkMenu {
            url: url.into(),
            position,
        }),
        cx,
    );
}

fn activate_link(event: &ClickEvent, selection: Option<&TextSelection>) -> bool {
    event.click_count() == 1
        && !event.modifiers().shift
        && !selection.is_some_and(TextSelection::has_selection)
}

fn activate_double_click(event: &ClickEvent, selection: Option<&TextSelection>) -> bool {
    event.click_count() >= 2
        && !event.modifiers().shift
        && !selection.is_some_and(TextSelection::has_dragged)
}
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
    sync::Arc,
    time::Instant,
};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Tone {
    Normal,
    Work,
    Reasoning,
}
impl Tone {
    fn prose(self) -> f32 {
        match self {
            Self::Normal => 0.78,
            Self::Work => 0.65,
            Self::Reasoning => 0.48,
        }
    }
    fn strong(self) -> f32 {
        match self {
            Self::Normal => 1.,
            Self::Work => 0.8,
            Self::Reasoning => 0.62,
        }
    }
}
const PART_BYTES: usize = 2048;
const PART_LINES: usize = 24;

#[derive(Clone, PartialEq)]
pub(crate) struct Fence {
    pub code: SharedString,
    pub language: String,
    pub label: String,
    pub path: Option<String>,
    pub start_line: usize,
    pub numbered: bool,
    pub lines: Vec<Range<usize>>,
    pub key: u64,
}
impl Fence {
    fn new(info: &str, code: &str) -> Self {
        let mut words = info.split_whitespace();
        let first = words.next().unwrap_or("");
        let mut language = first.to_owned();
        let mut label = first.to_owned();
        let mut path = None;
        let mut start_line = 1;
        let citation: Vec<_> = first.splitn(3, ':').collect();
        if citation.len() == 3
            && let (Ok(start), Ok(_)) = (citation[0].parse::<usize>(), citation[1].parse::<usize>())
        {
            start_line = start;
            label = citation[2].into();
            path = Some(label.clone());
            language = citation[2].rsplit('.').next().unwrap_or("").into();
        } else if first.contains('/') || first.contains('\\') {
            language = first.rsplit('.').next().unwrap_or("").into();
            path = Some(first.to_owned());
        }

        // Match parseCodeFence: language, optional path/title and startLine.
        for word in words {
            if let Some(value) = word.strip_prefix("startLine=") {
                start_line = value.parse().unwrap_or(1);
            } else if let Some(value) = word
                .strip_prefix("title=")
                .or_else(|| word.strip_prefix("file="))
            {
                label = value.trim_matches(['\'', '"']).to_owned();
                path = Some(label.clone());
            } else if word.contains('/') || word.contains('.') {
                label = word.trim_matches(['\'', '"']).to_owned();
                path = Some(label.clone());
            }
        }
        if matches!(language.as_str(), "" | "text" | "plaintext" | "txt") {
            language = "text".into();
        }
        let mut hash = DefaultHasher::new();
        language.hash(&mut hash);
        code.hash(&mut hash);
        let mut at = 0;
        let mut lines = Vec::new();
        for line in code.split_inclusive('\n') {
            let end = at + line.trim_end_matches(['\n', '\r']).len();
            lines.push(at..end);
            at += line.len();
        }
        if lines.is_empty() {
            lines.push(0..0);
        }
        Self {
            code: code.to_owned().into(),
            language,
            label,
            path,
            start_line,
            numbered: !info.contains("noLineNumbers"),
            lines,
            key: hash.finish(),
        }
    }
}

#[derive(Clone, PartialEq)]
pub(crate) enum Part {
    Text {
        runs: Vec<InlineRun>,
        heading: u8,
    },
    Code {
        fence: Arc<Fence>,
        lines: Range<usize>,
    },
    Mermaid {
        fence: Arc<Fence>,
    },
    Table {
        cells: Vec<Vec<Vec<InlineRun>>>,
        columns: Arc<[f32]>,
        align: Vec<TableAlign>,
        header: bool,
        last: bool,
    },
    Rule,
    Math(String),
    Visual {
        id: String,
        caption: String,
    },
}
#[derive(Clone, PartialEq)]
pub(crate) struct MarkdownRow {
    pub part: Part,
    pub indent: usize,
    pub quote: usize,
    pub marker: Option<String>,
    pub gap: f32,
    pub word_start: usize,
}

pub(crate) fn rows(block: &Block) -> Vec<MarkdownRow> {
    let mut rows = Vec::new();
    flatten(block, 0, 0, None, &mut rows);
    rows
}
fn flatten(
    block: &Block,
    indent: usize,
    quote: usize,
    marker: Option<String>,
    out: &mut Vec<MarkdownRow>,
) {
    let first = out.len();
    let mut add = |part, gap| {
        out.push(MarkdownRow {
            part,
            indent,
            quote,
            marker: None,
            gap,
            word_start: 0,
        })
    };
    match block {
        Block::Paragraph { runs } | Block::Heading { runs, .. } => {
            let heading = match block {
                Block::Heading { level, .. } => *level,
                _ => 0,
            };
            for (ix, runs) in split_runs(runs).into_iter().enumerate() {
                add(
                    Part::Text { runs, heading },
                    if ix == 0 {
                        if heading > 0 { 24. } else { 16. }
                    } else {
                        0.
                    },
                );
            }
        }
        Block::CodeBlock { language, code } => {
            let fence = Arc::new(Fence::new(language.as_deref().unwrap_or(""), code));
            if fence.language.eq_ignore_ascii_case("mermaid") {
                add(Part::Mermaid { fence }, 16.);
            } else {
                for at in (0..fence.lines.len()).step_by(PART_LINES) {
                    add(
                        Part::Code {
                            fence: fence.clone(),
                            lines: at..(at + PART_LINES).min(fence.lines.len()),
                        },
                        if at == 0 { 16. } else { 0. },
                    );
                }
            }
        }
        Block::List {
            ordered_start,
            items,
        } => {
            for (ix, children) in items.iter().enumerate() {
                let start = out.len();
                let bullet =
                    ordered_start.map_or_else(|| "•".into(), |n| format!("{}.", n + ix as u64));
                for child in children {
                    flatten(child, indent + 1, quote, None, out);
                }
                if let Some(row) = out.get_mut(start) {
                    row.marker = Some(bullet);
                    row.gap = if ix == 0 { 8. } else { 4. };
                }
            }
        }
        Block::BlockQuote { children } => {
            for child in children {
                flatten(child, indent, quote + 1, None, out);
            }
        }
        Block::Table {
            header,
            rows,
            align,
        } => {
            let all: Vec<_> = std::iter::once(header.clone())
                .chain(rows.iter().cloned())
                .collect();
            let columns = table_column_widths(&all);
            for (ix, cells) in all.chunks(PART_LINES).enumerate() {
                add(
                    Part::Table {
                        cells: cells.to_vec(),
                        columns: columns.clone(),
                        align: align.clone(),
                        header: ix == 0,
                        last: (ix + 1) * PART_LINES >= all.len(),
                    },
                    if ix == 0 { 16. } else { 0. },
                );
            }
        }
        Block::Rule => add(Part::Rule, 24.),
        Block::Math { tex } => add(Part::Math(tex.clone()), 16.),
        Block::Visual { id, caption } => add(
            Part::Visual {
                id: id.clone(),
                caption: caption.clone(),
            },
            16.,
        ),
    }
    if let Some(row) = out.get_mut(first)
        && marker.is_some()
    {
        row.marker = marker;
    }
}

fn table_column_widths(rows: &[Vec<Vec<InlineRun>>]) -> Arc<[f32]> {
    let count = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let mut widths = vec![160_f32; count];
    // These are preferred flex widths, not fixed cell widths. Sample the whole
    // table once so virtualized chunks use the same columns. Short labels keep
    // the stylesheet's 160px minimum; prose receives more of the available room.
    for row in rows {
        for (col, cell) in row.iter().enumerate() {
            let chars = runs_text(cell)
                .lines()
                .map(|line| line.chars().count())
                .max()
                .unwrap_or(0);
            widths[col] = widths[col].max((chars as f32 * 6. + 20.).clamp(160., 480.));
        }
    }
    widths.into()
}

/// Split text while keeping every byte and its inline style; storage boundaries
/// never become paragraph, list, or code-fence boundaries.
fn split_runs(runs: &[InlineRun]) -> Vec<Vec<InlineRun>> {
    let mut parts = Vec::new();
    let mut part = Vec::new();
    let mut bytes = 0;
    let mut lines = 0;
    for run in runs {
        let mut text = run.text.as_str();
        while !text.is_empty() {
            if bytes >= PART_BYTES || lines >= 12 {
                parts.push(std::mem::take(&mut part));
                bytes = 0;
                lines = 0;
            }
            let mut end = text.len().min(PART_BYTES - bytes);
            while end > 0 && !text.is_char_boundary(end) {
                end -= 1;
            }
            if end == 0 {
                parts.push(std::mem::take(&mut part));
                bytes = 0;
                lines = 0;
                continue;
            }
            if let Some((at, _)) = text[..end].match_indices('\n').nth(11 - lines) {
                end = at + 1;
            }
            let slice = &text[..end];
            part.push(InlineRun {
                text: slice.to_owned(),
                style: run.style.clone(),
            });
            bytes += end;
            lines += slice.matches('\n').count();
            text = &text[end..];
        }
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

pub(crate) fn word_count(row: &MarkdownRow) -> usize {
    let count = |runs: &[InlineRun]| {
        runs.iter()
            .filter(|r| !r.style.code && !r.style.math && r.style.link.is_none())
            .map(|r| r.text.split_whitespace().count())
            .sum::<usize>()
    };
    match &row.part {
        Part::Text { runs, .. } => count(runs),
        Part::Table { cells, .. } => cells.iter().flatten().map(|r| count(r)).sum(),
        _ => 0,
    }
}
#[allow(clippy::too_many_arguments)]
fn inline_selected(
    runs: &[InlineRun],
    id: SharedString,
    tone: Tone,
    fade: Option<&crate::reveal::WordFades>,
    now: Instant,
    word_base: usize,
    font_size: f32,
    selection: Option<TextSelection>,
    prepared: Option<&cache::PreparedInline>,
) -> AnyElement {
    if runs.iter().any(|r| r.style.code) {
        return rich_inline(runs, id, tone, fade, now, word_base, font_size, selection);
    }
    let uncached;
    let prepared = if let Some(prepared) = prepared {
        prepared
    } else {
        uncached = cache::PreparedInline::new(runs, false);
        &uncached
    };
    let mut highlights = Vec::new();
    for run in &prepared.runs {
        let style = &run.style;
        let color = if style.link.is_some() {
            accent_color()
        } else if style.bold || style.italic || style.code {
            content(tone.strong())
        } else {
            content(tone.prose())
        };
        let base_opacity = color.a;
        let mut opaque_color = color;
        opaque_color.a = 1.;
        let highlight = HighlightStyle {
            color: Some(opaque_color),
            background_color: style.search.map(search::search_background),
            fade_out: Some(1. - base_opacity),
            font_weight: style.bold.then_some(FontWeight::SEMIBOLD),
            font_style: style.italic.then_some(FontStyle::Italic),
            strikethrough: style.strikethrough.then_some(StrikethroughStyle {
                thickness: px(1.),
                color: None,
            }),
            ..Default::default()
        };
        if fade.is_some_and(|fade| {
            fade.intersects(word_base + run.word_start..word_base + run.word_start + run.words)
        }) {
            for (range, word) in &run.pieces {
                let mut highlight = highlight;
                if let Some(word) = word {
                    let alpha = fade.map_or(1., |fade| fade.opacity(word_base + *word));
                    highlight.fade_out = Some(1. - (1. - highlight.fade_out.unwrap_or(0.)) * alpha);
                }
                highlights.push((range.clone(), highlight));
            }
        } else {
            highlights.push((run.range.clone(), highlight));
        }
    }
    let text = prepared.text.clone();
    let links = prepared.links.clone();
    let urls = prepared.urls.clone();
    let hover_id = id.clone();
    if let Some(range) = hovered_link(&hover_id).and_then(|ix| links.get(ix)) {
        underline_range(&mut highlights, range.clone());
    }
    let styled = StyledText::new(text.clone())
        .with_highlights(highlights)
        .with_font_family_overrides(prepared.fonts.clone());
    let layout = styled.layout().clone();
    let clicked_selection = selection.clone();
    let clicked_layout = layout.clone();
    let menu_layout = layout.clone();
    let clicked_links = links.clone();
    let menu_links = links.clone();
    let clicked_urls = urls.clone();
    let text_id: SharedString = format!("{id}-text").into();
    let tracker = link_hover_tracker(hover_id, layout.clone(), links.clone());
    let child = div()
        .id(id)
        .child(InteractiveText::new(text_id, styled).on_click(links, |_, _, _| {}))
        .child(tracker)
        .on_click(move |event, window, cx| {
            let double_click = activate_double_click(event, clicked_selection.as_ref());
            let single_click = activate_link(event, clicked_selection.as_ref());
            if !single_click && !double_click {
                return;
            }
            let Ok(byte) = clicked_layout.index_for_position(event.position()) else {
                return;
            };
            if let Some(ix) = clicked_links.iter().position(|range| range.contains(&byte)) {
                // A drag starting on another link must not activate this one.
                if let ClickEvent::Mouse(mouse) = event {
                    let Ok(down) = clicked_layout.index_for_position(mouse.down.position) else {
                        return;
                    };
                    if !clicked_links[ix].contains(&down) {
                        return;
                    }
                }
                let url = &clicked_urls[ix];
                if double_click {
                    if is_local_file_target(url) {
                        if let Some(selection) = &clicked_selection {
                            selection.clear_selection(cx);
                        }
                        cx.stop_propagation();
                        open_link_default_app(url, clicked_selection.as_ref(), window, cx);
                    }
                } else {
                    open_link(url, clicked_selection.as_ref(), window, cx);
                }
            }
        })
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            if let Ok(byte) = menu_layout.index_for_position(event.position)
                && let Some(ix) = menu_links.iter().position(|range| range.contains(&byte))
            {
                link_menu(&urls[ix], event.position, window, cx);
                cx.stop_propagation();
            }
        })
        .into_any_element();
    if let Some(selection) = selection {
        selection.wrap(text, layout, child)
    } else {
        child
    }
}
#[allow(clippy::too_many_arguments)]
fn rich_inline(
    runs: &[InlineRun],
    id: SharedString,
    tone: Tone,
    fade: Option<&crate::reveal::WordFades>,
    _now: Instant,
    mut word: usize,
    font_size: f32,
    selection: Option<TextSelection>,
) -> AnyElement {
    let mut children = Vec::new();
    let mut offset = 0;
    for (run_ix, run) in runs.iter().enumerate() {
        let style = &run.style;
        if style.code {
            let text = run.text.clone();
            let file =
                is_file_chip(&text) || style.link.as_deref().is_some_and(is_local_file_target);
            let styled = StyledText::new(text.clone());
            let layout = styled.layout().clone();
            let selected = selection.as_ref().map(|s| {
                let selected = s.offset(offset);
                if file {
                    selected.with_cursor(gpui::CursorStyle::PointingHand)
                } else {
                    selected
                }
            });
            let clicked_selection = selected.clone();
            let child = styled.into_any_element();
            let child = if let Some(selected) = selected {
                selected.wrap(text.clone().into(), layout, child)
            } else {
                child
            };
            children.push(
                div()
                    .id(SharedString::from(format!("{id}-code-{run_ix}")))
                    .flex()
                    .items_center()
                    .gap_1()
                    .min_h(px(24.))
                    .max_w_full()
                    .px(px(6.))
                    .rounded(px(6.))
                    .bg(style
                        .search
                        .map(search::search_background)
                        .unwrap_or_else(|| content(0.08)))
                    .font_family(crate::fonts::mono())
                    .text_size(px(font_size * 0.8))
                    .line_height(px(24.))
                    .text_color(content(1.))
                    .when(file, |d| {
                        let path = style.link.clone().unwrap_or_else(|| text.clone());
                        let menu_path = path.clone();
                        let icon_target = if text
                            .rsplit('/')
                            .next()
                            .is_some_and(|name| name.contains('.'))
                        {
                            text.clone()
                        } else {
                            path.clone()
                        };
                        d.debug_selector(move || format!("file-chip-{run_ix}"))
                            .cursor(gpui::CursorStyle::PointingHand)
                            .hover(|s| s.bg(content(0.13)))
                            .on_click(move |event, window, cx| {
                                if activate_double_click(event, clicked_selection.as_ref())
                                    && is_local_file_target(&path)
                                {
                                    if let Some(selection) = &clicked_selection {
                                        selection.clear_selection(cx);
                                    }
                                    cx.stop_propagation();
                                    open_link_default_app(
                                        &path,
                                        clicked_selection.as_ref(),
                                        window,
                                        cx,
                                    );
                                } else if activate_link(event, clicked_selection.as_ref()) {
                                    cx.stop_propagation();
                                    open_link(&path, clicked_selection.as_ref(), window, cx);
                                }
                            })
                            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                                link_menu(&menu_path, event.position, window, cx);
                                cx.stop_propagation();
                            })
                            .child(crate::activity::file_icon(&icon_target, 14.))
                    })
                    .child(child)
                    .into_any_element(),
            );
            offset += run.text.len();
            continue;
        }
        for (part_ix, part) in run.text.split_inclusive(char::is_whitespace).enumerate() {
            let text = part.trim_end_matches(char::is_whitespace);
            if !text.is_empty() {
                let alpha = if style.link.is_some() || style.math {
                    1.
                } else {
                    let value = fade.map_or(1., |fade| fade.opacity(word));
                    word += 1;
                    value
                };
                let color = if style.link.is_some() {
                    accent_color()
                } else if style.bold || style.italic {
                    content(tone.strong())
                } else {
                    content(tone.prose())
                };
                let base_opacity = color.a;
                let mut opaque_color = color;
                opaque_color.a = 1.;
                let highlight = HighlightStyle {
                    color: Some(opaque_color),
                    background_color: style.search.map(search::search_background),
                    fade_out: Some(1. - base_opacity),
                    font_weight: style.bold.then_some(FontWeight::SEMIBOLD),
                    font_style: style.italic.then_some(FontStyle::Italic),
                    strikethrough: style.strikethrough.then_some(StrikethroughStyle {
                        thickness: px(1.),
                        color: None,
                    }),
                    ..Default::default()
                };
                let link = style.link.clone();
                let menu_link = link.clone();
                let styled =
                    StyledText::new(text.to_owned()).with_highlights([(0..text.len(), highlight)]);
                let layout = styled.layout().clone();
                let child = styled.into_any_element();
                let selected = selection.as_ref().map(|s| {
                    let selected = s.offset(offset);
                    if link.is_some() {
                        selected.with_cursor(gpui::CursorStyle::PointingHand)
                    } else {
                        selected
                    }
                });
                let clicked_selection = selected.clone();
                let child = if let Some(selected) = selected {
                    selected.wrap(text.to_owned().into(), layout, child)
                } else {
                    child
                };
                children.push(
                    div()
                        .id(SharedString::from(format!("{id}-{run_ix}-{part_ix}")))
                        .debug_selector(move || format!("rich-prose-{run_ix}-{part_ix}"))
                        .max_w_full()
                        .text_size(px(font_size))
                        .line_height(px(24.))
                        .opacity(alpha)
                        .when(link.is_some(), |d| {
                            d.cursor(gpui::CursorStyle::PointingHand)
                                .hover(|s| s.underline())
                        })
                        .child(child)
                        .on_click(move |event, window, cx| {
                            let Some(url) = &link else {
                                return;
                            };
                            if activate_double_click(event, clicked_selection.as_ref())
                                && is_local_file_target(url)
                            {
                                if let Some(selection) = &clicked_selection {
                                    selection.clear_selection(cx);
                                }
                                cx.stop_propagation();
                                open_link_default_app(url, clicked_selection.as_ref(), window, cx);
                            } else if activate_link(event, clicked_selection.as_ref()) {
                                open_link(url, clicked_selection.as_ref(), window, cx);
                            }
                        })
                        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                            if let Some(url) = &menu_link {
                                link_menu(url, event.position, window, cx);
                                cx.stop_propagation();
                            }
                        })
                        .into_any_element(),
                );
            }
            offset += part.len();
            if part.ends_with('\n') {
                children.push(div().w_full().h(px(0.)).into_any_element());
            } else if part.len() > text.len() {
                children.push(div().w(px(font_size * 0.25)).h(px(1.)).into_any_element());
            }
        }
    }
    div()
        .id(id)
        .role(Role::Label)
        .aria_label(runs.iter().map(|run| run.text.as_str()).collect::<String>())
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .children(children)
        .into_any_element()
}
fn has_file_extension(name: &str) -> bool {
    let base = name
        .rsplit_once("#L")
        .map_or(name, |(file, _)| file)
        .split(':')
        .next()
        .unwrap_or(name);
    base.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty()
            && !ext.is_empty()
            && ext.len() <= 16
            && ext.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

fn is_file_chip(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.contains(['\n', '\r']) {
        return false;
    }
    if !trimmed.chars().any(char::is_whitespace) {
        return trimmed
            .rsplit('/')
            .next()
            .is_some_and(|name| name.contains('.'));
    }
    let is_file_url = trimmed
        .get(..7)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("file://"));
    let is_explicit_path = is_file_url
        || trimmed.starts_with("~/")
        || trimmed.starts_with('/')
        || trimmed.contains("/Mobile Documents/");
    if !is_explicit_path {
        return false;
    }
    if trimmed.contains([';', '|', '&', '<', '>', '$', '"', '\'', '`']) || trimmed.contains(" -") {
        return false;
    }
    let leaf = trimmed.rsplit('/').next().unwrap_or("");
    has_file_extension(leaf)
}

pub(crate) fn is_local_file_target(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.starts_with(['#', '?']) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")
    {
        return false;
    }
    if crate::web_links::has_blocked_scheme(trimmed) {
        return false;
    }
    !trimmed.contains("://") || lower.starts_with("file://")
}

/// Bind preview links to their document, independent of the focused pane.
pub(crate) fn resolve_file_links(row: &mut MarkdownRow, base: &str) {
    fn resolve(runs: &mut [InlineRun], base: &str) {
        for run in runs {
            let target =
                run.style.link.clone().or_else(|| {
                    (run.style.code && is_file_chip(&run.text)).then(|| run.text.clone())
                });
            if let Some(target) = target
                && is_local_file_target(&target)
            {
                let (path, location) = crate::file_editor::file_location(&target, base);
                run.style.link = Some(location.map_or_else(
                    || path.clone(),
                    |(line, col)| format!("{path}:{line}:{col}"),
                ));
            }
        }
    }
    match &mut row.part {
        Part::Text { runs, .. } => resolve(runs, base),
        Part::Table { cells, .. } => {
            for runs in cells.iter_mut().flatten() {
                resolve(runs, base);
            }
        }
        _ => {}
    }
}

thread_local! {
    /// The link under the pointer: its text element's id and link index.
    static HOVERED_LINK: std::cell::RefCell<Option<(SharedString, usize)>> =
        const { std::cell::RefCell::new(None) };
}

fn hovered_link(id: &SharedString) -> Option<usize> {
    HOVERED_LINK.with(|hovered| {
        hovered
            .borrow()
            .as_ref()
            .and_then(|(owner, ix)| (owner == id).then_some(*ix))
    })
}

/// Underline `range` over existing highlights, splitting them at its edges.
fn underline_range(highlights: &mut Vec<(Range<usize>, HighlightStyle)>, range: Range<usize>) {
    let underline = gpui::UnderlineStyle {
        thickness: px(1.),
        color: None,
        wavy: false,
    };
    let mut out = Vec::with_capacity(highlights.len() + 2);
    let mut covered = Vec::new();
    for (r, style) in highlights.drain(..) {
        let (start, end) = (r.start.max(range.start), r.end.min(range.end));
        if start >= end {
            out.push((r, style));
            continue;
        }
        if r.start < start {
            out.push((r.start..start, style));
        }
        let mut inner = style;
        inner.underline = Some(underline);
        out.push((start..end, inner));
        covered.push(start..end);
        if end < r.end {
            out.push((end..r.end, style));
        }
    }
    // Parts of the link no highlight covered still get the underline.
    let mut at = range.start;
    covered.sort_by_key(|r| r.start);
    for r in covered
        .iter()
        .chain(std::iter::once(&(range.end..range.end)))
    {
        if r.start > at {
            out.push((
                at..r.start,
                HighlightStyle {
                    underline: Some(underline),
                    ..Default::default()
                },
            ));
        }
        at = at.max(r.end);
    }
    out.sort_by_key(|(r, _)| r.start);
    *highlights = out;
}

/// Tracks which of a text's link ranges is under the pointer, so the
/// next render underlines it. Re-renders the owning view only when the
/// hovered link changes.
fn link_hover_tracker(
    id: SharedString,
    layout: gpui::TextLayout,
    links: Vec<Range<usize>>,
) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            if links.is_empty() {
                return;
            }
            let view = window.current_view();
            window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, _, cx| {
                if phase != gpui::DispatchPhase::Bubble {
                    return;
                }
                let now = layout
                    .bounds()
                    .contains(&event.position)
                    .then(|| layout.index_for_position(event.position).ok())
                    .flatten()
                    .and_then(|byte| links.iter().position(|range| range.contains(&byte)));
                let changed = HOVERED_LINK.with(|hovered| {
                    let mut hovered = hovered.borrow_mut();
                    let mine = hovered
                        .as_ref()
                        .and_then(|(owner, ix)| (*owner == id).then_some(*ix));
                    match now {
                        Some(ix) if mine != Some(ix) => {
                            *hovered = Some((id.clone(), ix));
                            true
                        }
                        None if mine.is_some() => {
                            *hovered = None;
                            true
                        }
                        _ => false,
                    }
                });
                if changed {
                    cx.notify(view);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// Link colors for `links`, to merge with search marks via [`mark_styles`].
pub(crate) fn link_styles(links: &[(Range<usize>, String)]) -> Vec<(Range<usize>, HighlightStyle)> {
    links
        .iter()
        .map(|(range, _)| {
            (
                range.clone(),
                HighlightStyle {
                    color: Some(accent_color()),
                    ..Default::default()
                },
            )
        })
        .collect()
}

/// Plain text (a user's message) with its web links clickable. `links` come
/// from [`crate::web_links::plain_text_links`] relative to `text`, and
/// `highlights` already include their [`link_styles`].
pub(crate) fn linked_plain_text(
    id: SharedString,
    text: SharedString,
    mut highlights: Vec<(Range<usize>, HighlightStyle)>,
    links: Vec<(Range<usize>, String)>,
    selection: Option<TextSelection>,
) -> AnyElement {
    let (links, urls): (Vec<Range<usize>>, Vec<String>) = links.into_iter().unzip();
    if let Some(range) = hovered_link(&id).and_then(|ix| links.get(ix)) {
        underline_range(&mut highlights, range.clone());
    }
    let styled = StyledText::new(text.clone()).with_highlights(highlights);
    let layout = styled.layout().clone();
    if links.is_empty() {
        let child = styled.into_any_element();
        return match selection {
            Some(selection) => selection.wrap(text, layout, child),
            None => child,
        };
    }
    let clicked_selection = selection.clone();
    let clicked_layout = layout.clone();
    let menu_layout = layout.clone();
    let clicked_links = links.clone();
    let menu_links = links.clone();
    let clicked_urls = urls.clone();
    let text_id: SharedString = format!("{id}-text").into();
    let tracker = link_hover_tracker(id.clone(), layout.clone(), links.clone());
    let child = div()
        .id(id)
        .child(InteractiveText::new(text_id, styled).on_click(links, |_, _, _| {}))
        .child(tracker)
        .on_click(move |event, _, cx| {
            if !activate_link(event, clicked_selection.as_ref()) {
                return;
            }
            let Ok(byte) = clicked_layout.index_for_position(event.position()) else {
                return;
            };
            if let Some(ix) = clicked_links.iter().position(|range| range.contains(&byte)) {
                // A drag starting on another link must not activate this one.
                if let ClickEvent::Mouse(mouse) = event {
                    let Ok(down) = clicked_layout.index_for_position(mouse.down.position) else {
                        return;
                    };
                    if !clicked_links[ix].contains(&down) {
                        return;
                    }
                }
                let url = &clicked_urls[ix];
                if crate::web_links::is_web_url(url) {
                    open_web_url(url, cx);
                }
            }
        })
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            if let Ok(byte) = menu_layout.index_for_position(event.position)
                && let Some(ix) = menu_links.iter().position(|range| range.contains(&byte))
            {
                link_menu(&urls[ix], event.position, window, cx);
                cx.stop_propagation();
            }
        })
        .into_any_element();
    match selection {
        Some(selection) => selection.wrap(text, layout, child),
        None => child,
    }
}

pub(crate) fn encode_web_url(url: &str) -> String {
    let mut encoded = String::with_capacity(url.len());
    for byte in url.as_bytes() {
        if *byte <= 0x20
            || *byte >= 0x7f
            || matches!(*byte, b'"' | b'<' | b'>' | b'`' | b'{' | b'}' | b'|' | b'^')
        {
            use std::fmt::Write;
            let _ = write!(&mut encoded, "%{byte:02X}");
        } else {
            encoded.push(*byte as char);
        }
    }
    encoded
}

pub(crate) fn open_web_url(url: &str, cx: &mut App) {
    let encoded = encode_web_url(url.trim());
    cx.open_url(&encoded);
}

/// A file link opens through the transcript that rendered it when there is
/// one: `window.dispatch_action` follows keyboard focus, which is usually still
/// in the composer, and would skip the transcript's conversation-aware lookup.
fn open_link_default_app(
    url: &str,
    selection: Option<&TextSelection>,
    window: &mut Window,
    cx: &mut App,
) {
    let trimmed = url.trim();
    if !is_local_file_target(trimmed) {
        return;
    }
    if let Some(selection) = selection {
        selection.open_file(trimmed, true, window, cx);
    } else {
        window.dispatch_action(
            Box::new(crate::file_editor::OpenPathWithDefaultApp(trimmed.into())),
            cx,
        );
    }
}

fn open_link(url: &str, selection: Option<&TextSelection>, window: &mut Window, cx: &mut App) {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")
    {
        if crate::web_links::is_web_url(trimmed) {
            open_web_url(trimmed, cx);
        }
    } else if is_local_file_target(trimmed) {
        if let Some(selection) = selection {
            selection.open_file(trimmed, false, window, cx);
        } else if crate::file_editor::prefers_default_app_raw(trimmed) {
            open_link_default_app(trimmed, None, window, cx);
        } else {
            window.dispatch_action(Box::new(crate::file_editor::OpenPath(trimmed.into())), cx);
        }
    }
}

pub(crate) fn body(
    row: &MarkdownRow,
    id: SharedString,
    tone: Tone,
    fade: Option<&crate::reveal::WordFades>,
    now: Instant,
) -> AnyElement {
    body_selected(row, id, tone, fade, now, None, None)
}
pub(crate) fn body_selected(
    row: &MarkdownRow,
    id: SharedString,
    tone: Tone,
    fade: Option<&crate::reveal::WordFades>,
    now: Instant,
    selection: Option<TextSelection>,
    prepared: Option<&PreparedRow>,
) -> AnyElement {
    // Share one logical row across its styled fragments. Selection boundaries
    // then span inline code and formatting without scanning transcript history.
    let selection = selection.map(|selection| {
        selection.with_text(prepared.map_or_else(
            || selection_text(row).into(),
            |prepared| prepared.selection.clone(),
        ))
    });
    let mut body = div()
        .w_full()
        .min_w_0()
        .text_size(px(14.))
        .line_height(px(24.));
    match &row.part {
        Part::Text { runs, heading } => {
            let mut runs = std::borrow::Cow::Borrowed(runs.as_slice());
            if *heading > 0 && prepared.and_then(|p| p.inline.as_ref()).is_none() {
                for run in runs.to_mut() {
                    run.style.bold = true;
                }
            }
            let heading = if tone == Tone::Work { 0 } else { *heading };
            if heading > 0 {
                body = body
                    .text_size(px(match heading {
                        1 => 22.,
                        2 => 18.,
                        _ => 16.,
                    }))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(if heading == 1 { 30. } else { 27. }));
            }
            body.child(inline_selected(
                &runs,
                id,
                tone,
                fade,
                now,
                row.word_start,
                match heading {
                    1 => 22.,
                    2 => 18.,
                    0 => 14.,
                    _ => 16.,
                },
                selection,
                prepared.and_then(|prepared| prepared.inline.as_ref()),
            ))
            .into_any_element()
        }
        Part::Rule => body
            .py_2()
            .child(div().w_full().h(px(1.)).bg(content(0.1)))
            .into_any_element(),
        // Only the transcript can draw a session's visuals; elsewhere the
        // caption stands in for it.
        Part::Visual { caption, .. } => body
            .text_color(content(0.5))
            .child(if caption.is_empty() {
                "图表".to_owned()
            } else {
                caption.clone()
            })
            .into_any_element(),
        Part::Math(tex) => {
            let styled = StyledText::new(tex.clone());
            let layout = styled.layout().clone();
            let child = styled.into_any_element();
            let child = if let Some(selection) = selection {
                selection.wrap(tex.clone().into(), layout, child)
            } else {
                child
            };
            body.font_family(crate::fonts::mono())
                .text_color(content(0.78))
                .child(child)
                .into_any_element()
        }
        Part::Table {
            cells,
            columns,
            align,
            header,
            last,
        } => body
            .id(id.clone())
            .overflow_x_scroll()
            .rounded_t(px(if *header { 10. } else { 0. }))
            .rounded_b(px(if *last { 10. } else { 0. }))
            .border_1()
            .border_color(content(0.1))
            .bg(content(0.06))
            .child(
                div()
                    .w_full()
                    .min_w(px(columns.len() as f32 * 160.))
                    .flex()
                    .flex_col()
                    .children(cells.iter().enumerate().map(|(ix, cells)| {
                        div()
                            .w_full()
                            .flex()
                            .when(ix > 0 || !*header, |d| {
                                d.border_t_1().border_color(content(0.05))
                            })
                            .children(columns.iter().enumerate().map(|(col, width)| {
                                let cell = cells.get(col).map(Vec::as_slice).unwrap_or_default();
                                div()
                                    .w(px(*width))
                                    .min_w(px(160.))
                                    .flex_grow(*width)
                                    .flex_shrink_1()
                                    .px(px(10.))
                                    .py_2()
                                    .text_size(px(12.))
                                    .line_height(px(18.))
                                    .when(*header && ix == 0, |d| {
                                        d.font_weight(FontWeight::SEMIBOLD)
                                    })
                                    .when(align.get(col) == Some(&TableAlign::Center), |d| {
                                        d.text_center()
                                    })
                                    .when(align.get(col) == Some(&TableAlign::Right), |d| {
                                        d.text_right()
                                    })
                                    .child(inline_selected(
                                        cell,
                                        format!("{id}-{ix}-{col}").into(),
                                        tone,
                                        None,
                                        now,
                                        0,
                                        12.,
                                        selection.as_ref().map(|selection| {
                                            selection.offset(table_offset(&row.part, ix, col))
                                        }),
                                        None,
                                    ))
                            }))
                    })),
            )
            .into_any_element(),
        Part::Code { .. } => body.into_any_element(),
        Part::Mermaid { fence } => body
            .child(mermaid::Diagram {
                id,
                fence: fence.clone(),
                selection,
            })
            .into_any_element(),
    }
}

pub(crate) fn code_lines(
    fence: &Fence,
    range: Range<usize>,
    highlighted: Option<&HighlightedDocument>,
    query: &str,
    current: bool,
) -> Div {
    code_lines_selected(fence, range, highlighted, query, current, None)
}
pub(crate) fn code_lines_selected(
    fence: &Fence,
    range: Range<usize>,
    highlighted: Option<&HighlightedDocument>,
    query: &str,
    current: bool,
    selection: Option<TextSelection>,
) -> Div {
    let selection = selection.map(|selection| {
        selection.with_text(
            range
                .clone()
                .map(|ix| fence.code[fence.lines[ix].clone()].to_owned())
                .collect::<Vec<_>>()
                .join("\n")
                .into(),
        )
    });
    let start = range.start;
    let longest = fence
        .lines
        .iter()
        .map(|r| fence.code[r.clone()].chars().count())
        .max()
        .unwrap_or(0);
    div()
        .w(px(longest as f32 * 7.3 + 48.))
        .min_w_full()
        .flex()
        .flex_col()
        .children(range.map(|ix| {
            let line = &fence.code[fence.lines[ix].clone()];
            let styles = highlighted
                .and_then(|h| h.lines.get(ix))
                .into_iter()
                .flatten()
                .map(|span| {
                    (
                        span.range.clone(),
                        HighlightStyle {
                            color: Some(rgb(span.color).into()),
                            ..Default::default()
                        },
                    )
                })
                .collect();
            let styles = mark_styles(line, styles, query, current);
            let text: SharedString = if line.is_empty() {
                " ".into()
            } else {
                line.to_owned().into()
            };
            let styled = StyledText::new(text.clone()).with_highlights(styles);
            let layout = styled.layout().clone();
            let child = styled.into_any_element();
            let child = if let Some(selection) = selection.as_ref() {
                let offset = (start..ix).map(|line| fence.lines[line].len() + 1).sum();
                selection.offset(offset).wrap(text, layout, child)
            } else {
                child
            };
            div()
                .flex()
                .min_w_full()
                .line_height(px(20.))
                .text_size(px(12.))
                .font_family(crate::fonts::mono())
                .when(fence.numbered, |d| {
                    d.child(
                        div()
                            .w(px(24.))
                            .mr_2()
                            .flex_shrink_0()
                            .text_right()
                            .text_size(px(10.))
                            .text_color(content(0.35))
                            .child((ix + fence.start_line).to_string()),
                    )
                })
                .when(!fence.numbered, |d| d.pl(px(10.)))
                .child(child)
        }))
}

fn table_offset(part: &Part, row: usize, col: usize) -> usize {
    let Part::Table { cells, .. } = part else {
        return 0;
    };
    cells
        .iter()
        .take(row)
        .map(|row| {
            row.iter().map(|cell| runs_text(cell).len()).sum::<usize>()
                + row.len().saturating_sub(1)
                + 1
        })
        .sum::<usize>()
        + cells[row]
            .iter()
            .take(col)
            .map(|cell| runs_text(cell).len() + 1)
            .sum::<usize>()
}
fn runs_text(runs: &[InlineRun]) -> String {
    let rich = runs.iter().any(|run| run.style.code);
    runs.iter()
        .map(|run| {
            format!(
                "{}{}",
                if rich {
                    String::new()
                } else {
                    run.style.task.as_ref().map_or(String::new(), |task| {
                        if task.checked {
                            "☑ ".into()
                        } else {
                            "☐ ".into()
                        }
                    })
                },
                run.text
            )
        })
        .collect()
}
pub(crate) fn selection_text(row: &MarkdownRow) -> String {
    match &row.part {
        Part::Text { runs, .. } => runs_text(runs),
        Part::Table { cells, .. } => cells
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| runs_text(cell))
                    .collect::<Vec<_>>()
                    .join("\t")
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => row_text(row),
    }
}

#[cfg(test)]
mod file_link_tests {
    use super::*;
    use crate::markdown_model::InlineStyle;
    #[test]
    fn preview_links_keep_their_document_base_and_display_text() {
        let runs = vec![
            InlineRun {
                text: "source".into(),
                style: InlineStyle {
                    link: Some("../main.rs:5".into()),
                    ..Default::default()
                },
            },
            InlineRun {
                text: "src/lib.rs".into(),
                style: InlineStyle {
                    code: true,
                    ..Default::default()
                },
            },
            InlineRun {
                text: "web".into(),
                style: InlineStyle {
                    link: Some("https://example.com".into()),
                    ..Default::default()
                },
            },
        ];
        let mut row = rows(&Block::Paragraph { runs }).remove(0);
        resolve_file_links(&mut row, "/project/docs");
        let Part::Text { runs, .. } = row.part else {
            panic!()
        };
        assert_eq!(runs[0].text, "source");
        assert_eq!(runs[0].style.link.as_deref(), Some("/project/main.rs:5:1"));
        assert_eq!(runs[1].text, "src/lib.rs");
        assert_eq!(
            runs[1].style.link.as_deref(),
            Some("/project/docs/src/lib.rs")
        );
        assert_eq!(runs[2].style.link.as_deref(), Some("https://example.com"));
    }

    #[test]
    fn file_chip_recognizes_icloud_spaces_and_encoded_cjk_pdfs() {
        assert!(is_file_chip("手册_示例_文档.pdf"));
        assert!(is_file_chip("表格_全9页_示例.pdf"));
        assert!(is_file_chip(
            "~/Library/Mobile Documents/com~apple~CloudDocs/手册_示例_文档.pdf"
        ));
        assert!(is_file_chip(
            "/Users/alice/Library/Mobile Documents/com~apple~CloudDocs/表格 全9页 示例.pdf"
        ));
        assert!(!is_file_chip("git commit -m foo.txt"));
        assert!(!is_file_chip("/usr/bin/grep -n foo.rs"));

        let runs = vec![
            InlineRun {
                text: "手册_示例_文档.pdf".into(),
                style: InlineStyle {
                    code: true,
                    link: Some(
                        "file:///Users/alice/Library/Mobile%20Documents/com~apple~CloudDocs/%E6%89%8B%E5%86%8C_%E7%A4%BA%E4%BE%8B_%E6%96%87%E6%A1%A3.pdf"
                            .into(),
                    ),
                    ..Default::default()
                },
            },
            InlineRun {
                text: "/Users/alice/Library/Mobile Documents/com~apple~CloudDocs/表格_全9页_示例.pdf"
                    .into(),
                style: InlineStyle {
                    code: true,
                    ..Default::default()
                },
            },
        ];
        let mut row = rows(&Block::Paragraph { runs }).remove(0);
        resolve_file_links(&mut row, "/project");
        let Part::Text { runs, .. } = row.part else {
            panic!()
        };
        assert_eq!(
            runs[0].style.link.as_deref(),
            Some("/Users/alice/Library/Mobile Documents/com~apple~CloudDocs/手册_示例_文档.pdf")
        );
        assert_eq!(
            runs[1].style.link.as_deref(),
            Some("/Users/alice/Library/Mobile Documents/com~apple~CloudDocs/表格_全9页_示例.pdf")
        );
    }
}

#[cfg(test)]
mod fence_highlight_tests {
    use super::Fence;
    use crate::syntax::{HighlightRequest, highlight};

    #[test]
    fn prose_fences_do_not_carry_regex_or_string_colors_after_paths() {
        let source = "Don't open ~/Library, or docs/ROADMAP.md.\nThe owner's next step.\n";
        for tag in ["", "text", "plaintext", "txt"] {
            let fence = Fence::new(tag, source);
            assert_eq!(fence.language, "text");
            let result = highlight(HighlightRequest {
                source,
                path: None,
                fence_tag: Some(&fence.language),
            })
            .unwrap();
            assert_eq!(result.lines.len(), 2);
            for line in result.lines {
                assert!(!line.is_empty());
                assert!(line.iter().all(|span| span.color == 0xD4D4D4));
            }
        }
        assert_eq!(Fence::new("javascript", source).language, "javascript");
    }
}

#[cfg(test)]
mod rich_wrap_tests {
    use super::*;
    use crate::markdown_model::InlineStyle;
    use gpui::{Context, TestAppContext};

    struct Fixture;
    impl gpui::Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let runs = vec![
                InlineRun {
                    text: "メモには".into(),
                    style: InlineStyle::default(),
                },
                InlineRun {
                    text: "example".into(),
                    style: InlineStyle {
                        code: true,
                        ..Default::default()
                    },
                },
                InlineRun {
                    text: "午後は近所を散歩してから部屋に戻り夕方まで穏やかな時間を過ごしました"
                        .repeat(4),
                    style: InlineStyle::default(),
                },
            ];
            div()
                .w(px(220.))
                .debug_selector(|| "rich-wrap".into())
                .child(rich_inline(
                    &runs,
                    "fixture".into(),
                    Tone::Normal,
                    None,
                    Instant::now(),
                    0,
                    14.,
                    None,
                ))
        }
    }
    #[gpui::test]
    fn cjk_prose_with_inline_code_wraps_within_column(cx: &mut TestAppContext) {
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| cx.new(|_| Fixture))
                .unwrap()
        });
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        visual.refresh().unwrap();
        let bounds = visual.debug_bounds("rich-wrap").unwrap();
        let prose = visual.debug_bounds("rich-prose-2-0").unwrap();
        assert!(
            prose.right() <= bounds.right(),
            "prose {prose:?} exceeds {bounds:?}"
        );
        assert!(
            prose.size.height > px(24.),
            "long prose did not wrap: {prose:?}"
        );
    }
}

#[cfg(test)]
mod link_click_tests {
    use super::*;
    use crate::markdown_model::InlineStyle;
    use gpui::{Context, Modifiers, TestAppContext};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn encode_web_url_preserves_ascii_and_encodes_non_ascii_and_spaces() {
        assert_eq!(
            encode_web_url("https://github.com/example/workbench/releases/tag/v1.0.1"),
            "https://github.com/example/workbench/releases/tag/v1.0.1"
        );
        assert_eq!(
            encode_web_url("https://example.com/工作台 1.0?q=中文"),
            "https://example.com/%E5%B7%A5%E4%BD%9C%E5%8F%B0%201.0?q=%E4%B8%AD%E6%96%87"
        );
    }

    struct PlainLinkFixture;

    impl gpui::Render for PlainLinkFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let text: SharedString = "https://example.com/a。后面的中文".into();
            let links = crate::web_links::plain_text_links(&text);
            let highlights = link_styles(&links);
            div()
                .w(px(600.))
                .child(
                    div()
                        .debug_selector(|| "plain-link-box".into())
                        .child(linked_plain_text(
                            "plain-link".into(),
                            text,
                            highlights,
                            links,
                            None,
                        )),
                )
        }
    }

    #[gpui::test]
    fn clicking_a_bare_link_in_plain_text_opens_the_browser(cx: &mut TestAppContext) {
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| cx.new(|_| PlainLinkFixture))
                .unwrap()
        });
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        visual.refresh().unwrap();
        let bounds = visual.debug_bounds("plain-link-box").unwrap();
        // The Chinese text after the link is not part of it.
        let after = gpui::point(bounds.right() - px(4.), bounds.top() + px(8.));
        visual.simulate_click(after, Modifiers::default());
        visual.run_until_parked();
        assert_eq!(visual.opened_url(), None);
        let on_link = gpui::point(bounds.left() + px(12.), bounds.top() + px(8.));
        visual.simulate_click(on_link, Modifiers::default());
        visual.run_until_parked();
        assert_eq!(
            visual.opened_url().as_deref(),
            Some("https://example.com/a")
        );
    }

    struct LinkFixture {
        focus: gpui::FocusHandle,
        opened_paths: Rc<RefCell<Vec<String>>>,
    }

    impl gpui::Render for LinkFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let opened = self.opened_paths.clone();
            let web_runs = vec![InlineRun {
                text: "工作台仓库".into(),
                style: InlineStyle {
                    link: Some("https://github.com/example/workbench".into()),
                    ..Default::default()
                },
            }];
            let file_runs = vec![InlineRun {
                text: "usage.md".into(),
                style: InlineStyle {
                    link: Some("file:///Users/alice/Developer/workbench/docs/usage.md".into()),
                    ..Default::default()
                },
            }];
            div()
                .track_focus(&self.focus)
                .w(px(300.))
                .flex()
                .flex_col()
                .gap_2()
                .on_action(move |action: &crate::file_editor::OpenPath, _, _| {
                    opened.borrow_mut().push(action.0.clone());
                })
                .child(
                    div()
                        .debug_selector(|| "web-link-box".into())
                        .child(inline_selected(
                            &web_runs,
                            "web-link".into(),
                            Tone::Normal,
                            None,
                            Instant::now(),
                            0,
                            14.,
                            None,
                            None,
                        )),
                )
                .child(
                    div()
                        .debug_selector(|| "file-link-box".into())
                        .child(inline_selected(
                            &file_runs,
                            "file-link".into(),
                            Tone::Normal,
                            None,
                            Instant::now(),
                            0,
                            14.,
                            None,
                            None,
                        )),
                )
        }
    }

    #[gpui::test]
    fn clicking_blue_web_and_file_links_activates_them(cx: &mut TestAppContext) {
        let opened_paths = Rc::new(RefCell::new(Vec::new()));
        let paths = opened_paths.clone();
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                cx.new(|_| LinkFixture {
                    focus,
                    opened_paths: paths,
                })
            })
            .unwrap()
        });
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        visual.refresh().unwrap();

        let web_bounds = visual.debug_bounds("web-link-box").unwrap();
        let web_point = gpui::point(web_bounds.left() + px(12.), web_bounds.center().y);
        visual.simulate_click(web_point, Modifiers::default());
        visual.run_until_parked();
        assert_eq!(
            visual.opened_url().as_deref(),
            Some("https://github.com/example/workbench")
        );

        let file_bounds = visual.debug_bounds("file-link-box").unwrap();
        let file_point = gpui::point(file_bounds.left() + px(12.), file_bounds.top() + px(8.));
        visual.simulate_click(file_point, Modifiers::default());
        visual.run_until_parked();
        assert_eq!(
            opened_paths.borrow().as_slice(),
            &["file:///Users/alice/Developer/workbench/docs/usage.md"]
        );
    }

    struct UnfocusedLinkFixture;

    impl gpui::Render for UnfocusedLinkFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let file_runs = vec![InlineRun {
                text: "usage.md".into(),
                style: InlineStyle {
                    link: Some("file:///Users/alice/Developer/workbench/docs/usage.md".into()),
                    ..Default::default()
                },
            }];
            div()
                .w(px(300.))
                .debug_selector(|| "file-link-box".into())
                .child(inline_selected(
                    &file_runs,
                    "file-link".into(),
                    Tone::Normal,
                    None,
                    Instant::now(),
                    0,
                    14.,
                    None,
                    None,
                ))
        }
    }

    #[gpui::test]
    fn clicking_blue_file_link_without_focus_reaches_global_fallback(cx: &mut TestAppContext) {
        let global_paths = Rc::new(RefCell::new(Vec::new()));
        let captured = global_paths.clone();
        cx.update(|cx| {
            cx.on_action(move |action: &crate::file_editor::OpenPath, _| {
                captured.borrow_mut().push(action.0.clone());
            });
        });
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| cx.new(|_| UnfocusedLinkFixture))
                .unwrap()
        });
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        visual.refresh().unwrap();

        let file_bounds = visual.debug_bounds("file-link-box").unwrap();
        let file_point = gpui::point(file_bounds.left() + px(12.), file_bounds.top() + px(8.));
        visual.simulate_click(file_point, Modifiers::default());
        visual.run_until_parked();
        assert_eq!(
            global_paths.borrow().as_slice(),
            &["file:///Users/alice/Developer/workbench/docs/usage.md"]
        );
    }

    struct ChipFixture {
        focus: gpui::FocusHandle,
        opened_editor: Rc<RefCell<Vec<String>>>,
        opened_default: Rc<RefCell<Vec<String>>>,
    }

    impl gpui::Render for ChipFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let editor = self.opened_editor.clone();
            let default_app = self.opened_default.clone();
            let runs = vec![
                InlineRun {
                    text: "手册_示例_文档.pdf".into(),
                    style: InlineStyle {
                        code: true,
                        link: Some(
                            "file:///Users/alice/Library/Mobile%20Documents/com~apple~CloudDocs/%E6%89%8B%E5%86%8C_%E7%A4%BA%E4%BE%8B_%E6%96%87%E6%A1%A3.pdf"
                                .into(),
                        ),
                        ..Default::default()
                    },
                },
                InlineRun {
                    text: " ".into(),
                    style: InlineStyle::default(),
                },
                InlineRun {
                    text: "usage.md".into(),
                    style: InlineStyle {
                        code: true,
                        link: Some("file:///Users/alice/Developer/workbench/docs/usage.md".into()),
                        ..Default::default()
                    },
                },
            ];
            div()
                .track_focus(&self.focus)
                .w(px(480.))
                .on_action(move |action: &crate::file_editor::OpenPath, _, _| {
                    editor.borrow_mut().push(action.0.clone());
                })
                .on_action(
                    move |action: &crate::file_editor::OpenPathWithDefaultApp, _, _| {
                        default_app.borrow_mut().push(action.0.clone());
                    },
                )
                .child(rich_inline(
                    &runs,
                    "chip-row".into(),
                    Tone::Normal,
                    None,
                    Instant::now(),
                    0,
                    14.,
                    None,
                ))
        }
    }

    #[gpui::test]
    fn double_clicking_file_chips_opens_default_app_and_preserves_editor_single_click(
        cx: &mut TestAppContext,
    ) {
        let opened_editor = Rc::new(RefCell::new(Vec::new()));
        let opened_default = Rc::new(RefCell::new(Vec::new()));
        let editor = opened_editor.clone();
        let default_app = opened_default.clone();
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                cx.new(|_| ChipFixture {
                    focus,
                    opened_editor: editor,
                    opened_default: default_app,
                })
            })
            .unwrap()
        });
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        visual.refresh().unwrap();

        let pdf_point = visual.debug_bounds("file-chip-0").unwrap().center();
        for click_count in [1, 2] {
            visual.simulate_event(gpui::MouseDownEvent {
                position: pdf_point,
                button: MouseButton::Left,
                click_count,
                first_mouse: false,
                modifiers: Modifiers::default(),
            });
            visual.simulate_event(gpui::MouseUpEvent {
                position: pdf_point,
                button: MouseButton::Left,
                click_count,
                modifiers: Modifiers::default(),
            });
        }
        visual.run_until_parked();
        assert!(
            opened_editor.borrow().is_empty(),
            "PDF chip must not open built-in editor: {:?}",
            opened_editor.borrow()
        );
        assert!(
            opened_default
                .borrow()
                .iter()
                .any(|path| path.contains("%E6%89%8B%E5%86%8C")),
            "expected default-app dispatch for PDF chip, got {:?}",
            opened_default.borrow()
        );

        let md_point = visual.debug_bounds("file-chip-2").unwrap().center();
        visual.simulate_event(gpui::MouseDownEvent {
            position: md_point,
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
            modifiers: Modifiers::default(),
        });
        visual.simulate_event(gpui::MouseUpEvent {
            position: md_point,
            button: MouseButton::Left,
            click_count: 1,
            modifiers: Modifiers::default(),
        });
        visual.run_until_parked();
        assert_eq!(
            opened_editor.borrow().as_slice(),
            &["file:///Users/alice/Developer/workbench/docs/usage.md"]
        );

        visual.simulate_event(gpui::MouseDownEvent {
            position: md_point,
            button: MouseButton::Left,
            click_count: 2,
            first_mouse: false,
            modifiers: Modifiers::default(),
        });
        visual.simulate_event(gpui::MouseUpEvent {
            position: md_point,
            button: MouseButton::Left,
            click_count: 2,
            modifiers: Modifiers::default(),
        });
        visual.run_until_parked();
        assert_eq!(
            opened_default.borrow().last().map(String::as_str),
            Some("file:///Users/alice/Developer/workbench/docs/usage.md")
        );
    }
}
