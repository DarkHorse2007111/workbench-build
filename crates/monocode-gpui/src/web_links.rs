//! Web links in chat text: bare `http(s)://` addresses, Markdown
//! `[text](url)` and `<url>` autolinks. Only `http`, `https` and `mailto`
//! open in the browser; other schemes such as `javascript:` stay plain text.
use std::ops::Range;

/// Whether `url` is a web address the system browser may open.
pub(crate) fn is_web_url(url: &str) -> bool {
    let url = url.trim();
    if let Some(rest) = strip_prefix_ignore_case(url, "mailto:") {
        return rest.contains('@') && !rest.starts_with('@') && !rest.contains(char::is_whitespace);
    }
    let rest = strip_prefix_ignore_case(url, "https://")
        .or_else(|| strip_prefix_ignore_case(url, "http://"));
    rest.is_some_and(|rest| has_host(rest) && !rest.contains(char::is_whitespace))
}

/// A URI scheme other than the web schemes and `file:`, such as
/// `javascript:alert(1)` or `data:text/html,…`. `main.rs:12` and `C:\x` are
/// paths, not schemes.
pub(crate) fn has_blocked_scheme(url: &str) -> bool {
    let url = url.trim();
    let Some(colon) = url.find(':') else {
        return false;
    };
    let scheme = &url[..colon];
    let mut chars = scheme.chars();
    if scheme.len() < 2
        || !chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        || !chars.all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-')
    {
        return false;
    }
    // `Makefile:12` names a line, not a scheme.
    if url[colon + 1..].starts_with(|c: char| c.is_ascii_digit()) {
        return false;
    }
    !matches!(
        scheme.to_ascii_lowercase().as_str(),
        "http" | "https" | "mailto" | "file"
    )
}

/// Byte ranges of bare `http(s)://` addresses in plain prose, without the
/// punctuation that ends a sentence around them (`。`, `，`, `)`, `」`, `.` …).
pub(crate) fn bare_urls(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let Some(offset) = text[at..]
            .char_indices()
            .find(|(i, _)| {
                let rest = &text[at + i..];
                starts_with_ignore_case(rest, "https://") || starts_with_ignore_case(rest, "http://")
            })
            .map(|(i, _)| i)
        else {
            break;
        };
        let start = at + offset;
        let scheme_len = if starts_with_ignore_case(&text[start..], "https://") {
            8
        } else {
            7
        };
        // `xhttp://` or `git+https://` is not a link that starts here.
        let glued = text[..start]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.' | '/' | '@'));
        let mut end = start + scheme_len;
        while end < bytes.len() && is_url_byte(bytes[end]) {
            end += 1;
        }
        let end = start + trim_url_end(&text[start..end]);
        if !glued && end > start + scheme_len && has_host(&text[start + scheme_len..end]) {
            found.push(start..end);
            at = end;
        } else {
            at = start + scheme_len;
        }
    }
    found
}

/// Whether `text` could hold any link this module finds: every kind needs an
/// `http`/`https` or `mailto` scheme. A linear pre-check, so the common
/// message without links costs one pass and no allocation.
fn may_contain_link(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.windows(4).any(|w| w.eq_ignore_ascii_case(b"http"))
        || bytes.windows(7).any(|w| w.eq_ignore_ascii_case(b"mailto:"))
}

/// Parsed messages, by content. Messages are parsed on every frame they are
/// painted; a long one is not re-scanned while it stays unchanged.
const LINK_CACHE_ENTRIES: usize = 256;
/// Short texts are cheaper to scan than to hash and look up.
const LINK_CACHE_MIN_BYTES: usize = 256;

type Links = Vec<(Range<usize>, String)>;

thread_local! {
    static LINK_CACHE: std::cell::RefCell<std::collections::HashMap<(u64, usize), Links>> =
        Default::default();
}

/// Links in a plain-text message: `[text](url)` (the whole span opens `url`),
/// `<url>` (the address inside the brackets) and bare addresses. Sorted and
/// non-overlapping.
pub(crate) fn plain_text_links(text: &str) -> Links {
    if !may_contain_link(text) {
        return Vec::new();
    }
    if text.len() < LINK_CACHE_MIN_BYTES {
        return parse_links(text);
    }
    let key = {
        use std::hash::{BuildHasher, Hash, Hasher};
        static STATE: std::sync::OnceLock<std::collections::hash_map::RandomState> =
            std::sync::OnceLock::new();
        let mut hasher = STATE.get_or_init(Default::default).build_hasher();
        text.hash(&mut hasher);
        (hasher.finish(), text.len())
    };
    if let Some(links) = LINK_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return links;
    }
    let links = parse_links(text);
    LINK_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= LINK_CACHE_ENTRIES {
            cache.clear();
        }
        cache.insert(key, links.clone());
    });
    links
}

fn parse_links(text: &str) -> Links {
    let mut links: Vec<(Range<usize>, String)> = Vec::new();
    let overlaps = |links: &[(Range<usize>, String)], range: &Range<usize>| {
        links
            .iter()
            .any(|(r, _)| r.start < range.end && range.start < r.end)
    };
    // [text](url)
    let mut search = 0;
    while let Some(found) = text[search..].find("](") {
        let close = search + found;
        search = close + 2;
        let Some(open) = text[..close].rfind('[') else {
            continue;
        };
        if text[open + 1..close].contains(['[', ']', '\n']) || open + 1 == close {
            continue;
        }
        let url_start = close + 2;
        let mut depth = 0usize;
        let mut url_end = None;
        // A destination is one token; bounding it keeps many unclosed `](`
        // in one long token from rescanning the rest of the text each time.
        for (i, c) in text[url_start..].char_indices().take(MAX_URL_CHARS) {
            match c {
                '(' => depth += 1,
                ')' if depth == 0 => {
                    url_end = Some(url_start + i);
                    break;
                }
                ')' => depth -= 1,
                c if c.is_whitespace() => break,
                _ => {}
            }
        }
        let Some(url_end) = url_end else {
            continue;
        };
        let url = text[url_start..url_end].trim_start_matches('<').trim_end_matches('>');
        let range = open..url_end + 1;
        if is_web_url(url) && !overlaps(&links, &range) {
            links.push((range, url.to_owned()));
            search = url_end + 1;
        }
    }
    // <url>. An autolink cannot contain `<` or a line break, so each scan
    // stops at the next `<`: the text is walked once however many `<` it has.
    let mut search = 0;
    while let Some(found) = text[search..].find('<') {
        let open = search + found;
        search = open + 1;
        let Some(len) = text[open + 1..].find(['<', '>', '\n']) else {
            break;
        };
        if text.as_bytes()[open + 1 + len] != b'>' {
            continue;
        }
        let inner = open + 1..open + 1 + len;
        let url = &text[inner.clone()];
        if is_web_url(url) && !overlaps(&links, &(open..inner.end + 1)) {
            links.push((inner.clone(), url.to_owned()));
            search = inner.end + 1;
        }
    }
    for range in bare_urls(text) {
        if !overlaps(&links, &range) {
            links.push((range.clone(), text[range].to_owned()));
        }
    }
    links.sort_by_key(|(range, _)| range.start);
    links
}

/// Longest `[text](url)` destination considered, in characters.
const MAX_URL_CHARS: usize = 4096;

fn is_url_byte(byte: u8) -> bool {
    // Any non-ASCII character ends a bare address, so `网址https://a.com的` and
    // full-width punctuation split where a reader expects.
    byte.is_ascii_graphic() && !matches!(byte, b'<' | b'>' | b'"' | b'\'' | b'`' | b'|' | b'\\')
}

/// Length of `url` without trailing sentence punctuation or an unmatched
/// closing bracket.
fn trim_url_end(url: &str) -> usize {
    let mut end = url.len();
    loop {
        let Some(last) = url[..end].chars().next_back() else {
            return end;
        };
        let trim = match last {
            '.' | ',' | ':' | ';' | '!' | '?' | '*' | '_' | '~' => true,
            ')' => count(&url[..end], '(') < count(&url[..end], ')'),
            ']' => count(&url[..end], '[') < count(&url[..end], ']'),
            '}' => count(&url[..end], '{') < count(&url[..end], '}'),
            _ => false,
        };
        if !trim {
            return end;
        }
        end -= last.len_utf8();
    }
}

fn count(text: &str, c: char) -> usize {
    text.chars().filter(|&x| x == c).count()
}

/// Whether the part after `scheme://` begins with a host name.
fn has_host(rest: &str) -> bool {
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    !host.is_empty()
        && !host.starts_with(['.', '-'])
        && host.chars().any(|c| c.is_alphanumeric())
        && host
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '[' | ']'))
}

fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    starts_with_ignore_case(text, prefix).then(|| &text[prefix.len()..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bare(text: &str) -> Vec<&str> {
        bare_urls(text).into_iter().map(|r| &text[r]).collect()
    }

    #[test]
    fn finds_bare_urls_in_list_items() {
        let text = "- 商品名\n  链接：https://www.amazon.co.jp/dp/B079YRLNQP\n- 下一项";
        assert_eq!(bare(text), ["https://www.amazon.co.jp/dp/B079YRLNQP"]);
        assert_eq!(bare("HTTP://Example.com/A"), ["HTTP://Example.com/A"]);
        assert_eq!(
            bare("two http://a.com/x and https://b.org/y?q=1&r=2#top"),
            ["http://a.com/x", "https://b.org/y?q=1&r=2#top"]
        );
    }

    #[test]
    fn trailing_chinese_and_english_punctuation_is_not_part_of_the_link() {
        for (text, want) in [
            ("见https://example.com/a。", "https://example.com/a"),
            ("见 https://example.com/a，然后", "https://example.com/a"),
            ("（https://example.com/a）", "https://example.com/a"),
            ("【https://example.com/a】", "https://example.com/a"),
            ("「https://example.com/a」", "https://example.com/a"),
            ("https://example.com/a的页面", "https://example.com/a"),
            ("see https://example.com/a.", "https://example.com/a"),
            ("see https://example.com/a, ok", "https://example.com/a"),
            ("(see https://example.com/a)", "https://example.com/a"),
            ("(https://en.wikipedia.org/wiki/Rust_(language))", "https://en.wikipedia.org/wiki/Rust_(language)"),
            ("is it https://example.com/?", "https://example.com/"),
            ("**https://example.com/a**", "https://example.com/a"),
            ("\"https://example.com/a\"", "https://example.com/a"),
        ] {
            assert_eq!(bare(text), [want], "{text}");
        }
        assert_eq!(
            bare("网址https://example.com/a、https://b.com/x。"),
            ["https://example.com/a", "https://b.com/x"]
        );
    }

    #[test]
    fn rejects_glued_or_hostless_text() {
        assert!(bare("https://").is_empty());
        assert!(bare("https://。").is_empty());
        assert!(bare("http:///path").is_empty());
        assert!(bare("git+https://example.com/x").is_empty());
        assert!(bare("xhttps://example.com").is_empty());
        assert!(bare("ftp://example.com").is_empty());
    }

    #[test]
    fn only_web_schemes_open_in_the_browser() {
        assert!(is_web_url("https://example.com"));
        assert!(is_web_url("http://localhost:3000/x"));
        assert!(is_web_url("mailto:someone@example.com"));
        assert!(!is_web_url("mailto:"));
        assert!(!is_web_url("javascript:alert(1)"));
        assert!(!is_web_url("file:///etc/hosts"));
        assert!(!is_web_url("https://"));
        assert!(has_blocked_scheme("javascript:alert(1)"));
        assert!(has_blocked_scheme("JavaScript:void(0)"));
        assert!(has_blocked_scheme("data:text/html,hi"));
        assert!(has_blocked_scheme("vbscript:x"));
        assert!(has_blocked_scheme("ftp://example.com"));
        assert!(!has_blocked_scheme("https://example.com"));
        assert!(!has_blocked_scheme("mailto:a@b.c"));
        assert!(!has_blocked_scheme("file:///tmp/a.md"));
        assert!(!has_blocked_scheme("src/main.rs:12"));
        assert!(!has_blocked_scheme("Makefile:12"));
        assert!(!has_blocked_scheme("C:\\Users\\a.txt"));
        assert!(!has_blocked_scheme("docs/a.md"));
    }

    #[test]
    fn plain_text_finds_markdown_angle_and_bare_links() {
        let text = "看[亚马逊](https://www.amazon.co.jp/dp/B079YRLNQP)和<https://a.com/x>，还有https://b.com/y。";
        let links = plain_text_links(text);
        let got: Vec<(&str, &str)> = links
            .iter()
            .map(|(r, url)| (&text[r.clone()], url.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                (
                    "[亚马逊](https://www.amazon.co.jp/dp/B079YRLNQP)",
                    "https://www.amazon.co.jp/dp/B079YRLNQP"
                ),
                ("https://a.com/x", "https://a.com/x"),
                ("https://b.com/y", "https://b.com/y"),
            ]
        );
        let text = "[x](javascript:alert(1)) <file:///etc/passwd> [m](mailto:a@b.c)";
        let links = plain_text_links(text);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].1, "mailto:a@b.c");
    }

    #[test]
    fn text_without_a_scheme_is_skipped_and_angle_brackets_scan_linearly() {
        assert!(plain_text_links("no links here < > [a](b) <c>").is_empty());
        assert!(!may_contain_link("plain text"));
        assert!(may_contain_link("HTTPS://A.COM"));
        assert!(may_contain_link("MailTo:a@b.c"));
        // Many `<` before a single `>` used to rescan to the end each time.
        let text = format!("{}<https://a.com/x>", "a < b ".repeat(200_000));
        let started = std::time::Instant::now();
        let links = plain_text_links(&text);
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].1, "https://a.com/x");
        // A `<` inside an autolink ends it, as in CommonMark.
        let text = "<https://a.com/x<https://b.com/y>";
        let links = plain_text_links(text);
        let urls: Vec<_> = links.iter().map(|(_, url)| url.as_str()).collect();
        assert_eq!(urls, ["https://a.com/x", "https://b.com/y"]);
        // The first is only a bare address now, not a `<…>` span to the end.
        assert_eq!(&text[links[0].0.clone()], "https://a.com/x");
        // Line breaks end an autolink too.
        assert!(plain_text_links("<https://a.com\n>").iter().all(|(_, url)| url != "https://a.com\n"));
    }

    #[test]
    fn long_messages_are_parsed_once_and_reused() {
        let text = format!("{} see https://example.com/a", "word ".repeat(100));
        let first = plain_text_links(&text);
        let second = plain_text_links(&text);
        assert_eq!(first, second);
        assert_eq!(first[0].1, "https://example.com/a");
        // A different text of the same length is not confused with it.
        let other = text.replace("example", "exampla");
        assert_eq!(plain_text_links(&other)[0].1, "https://exampla.com/a");
    }
}
