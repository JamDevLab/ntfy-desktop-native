//! Tiny Markdown subset for ntfy messages: headings, bullet/numbered lists, **bold**, *italic*,
//! `code` and links. Images are never loaded (tracking, RAM): they show as their alt text.
//! shortcut: no nesting (bold inside italic), no code fences or `_italic_`, each line is its own
//! block; upgrade to a real parser only if users ask for more.

use crate::ntfy::is_safe_link;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    /// Only set for links that pass `is_safe_link`; others render as plain text.
    pub link: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(Vec<Span>),
    /// `marker` is "•" or the original "1.".
    Item {
        marker: String,
        spans: Vec<Span>,
    },
    Para(Vec<Span>),
}

pub fn parse(src: &str) -> Vec<Block> {
    src.lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .map(block)
        .collect()
}

/// Body without markup for toasts: one line per block, items prefixed with their marker.
pub fn plain_text(src: &str) -> String {
    let join = |spans: &[Span]| spans.iter().map(|s| s.text.as_str()).collect::<String>();
    parse(src)
        .iter()
        .map(|b| match b {
            Block::Heading(s) | Block::Para(s) => join(s),
            Block::Item { marker, spans } => format!("{marker} {}", join(spans)),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn block(line: &str) -> Block {
    let t = line.trim_start();
    let hashes = t.chars().take_while(|&c| c == '#').count();
    if (1..=6).contains(&hashes)
        && let Some(rest) = t[hashes..].strip_prefix(' ')
    {
        return Block::Heading(inline(rest.trim()));
    }
    if let Some(rest) = ["- ", "* ", "+ "].iter().find_map(|m| t.strip_prefix(m)) {
        return Block::Item {
            marker: "•".into(),
            spans: inline(rest),
        };
    }
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    if digits > 0
        && let Some(rest) = t[digits..].strip_prefix(". ")
    {
        return Block::Item {
            marker: format!("{}.", &t[..digits]),
            spans: inline(rest),
        };
    }
    Block::Para(inline(line))
}

/// `d`-delimited text at the start of `r`: (inner, total length). Inner must not be blank-edged,
/// so "2 * 3 * 4" stays literal.
fn delimited<'a>(r: &'a str, d: &str) -> Option<(&'a str, usize)> {
    let rest = r.strip_prefix(d)?;
    let inner = &rest[..rest.find(d)?];
    let edge = |c: Option<char>| c.is_none_or(char::is_whitespace);
    if edge(inner.chars().next()) || edge(inner.chars().next_back()) {
        return None;
    }
    Some((inner, d.len() * 2 + inner.len()))
}

/// `[label](url)` at the start of `r`: (label, url, total length).
fn link(r: &str) -> Option<(&str, &str, usize)> {
    let rest = r.strip_prefix('[')?;
    let close = rest.find("](")?;
    let after = &rest[close + 2..];
    let end = after.find(')')?;
    Some((&rest[..close], &after[..end], 1 + close + 2 + end + 1))
}

/// `may_link` is false when no complete link can follow; searching for one anyway would read the
/// rest of the text again for every `[`.
fn special(r: &str, may_link: bool) -> Option<(Span, usize)> {
    let styled = |text: &str, bold, italic, code| Span {
        text: text.into(),
        bold,
        italic,
        code,
        link: None,
    };
    if let Some((s, n)) = delimited(r, "**") {
        return Some((styled(s, true, false, false), n));
    }
    if let Some((s, n)) = delimited(r, "*") {
        return Some((styled(s, false, true, false), n));
    }
    if let Some(rest) = r.strip_prefix('`')
        && let Some(end) = rest.find('`')
        && end > 0
    {
        return Some((styled(&rest[..end], false, false, true), end + 2));
    }
    if !may_link {
        return None;
    }
    if let Some((alt, _, n)) = r.strip_prefix('!').and_then(link) {
        return Some((styled(alt, false, false, false), n + 1));
    }
    let (label, url, n) = link(r)?;
    let mut span = styled(label, false, false, false);
    span.link = is_safe_link(url).then(|| url.trim().to_string());
    Some((span, n))
}

/// Splits plain text into text spans and spans for bare `http(s)://` URLs. A URL ends at
/// whitespace; trailing `.,;:!?` and an unbalanced `)` are not part of it.
pub fn linkify(text: &str) -> Vec<Span> {
    let plain = |t: &str| Span {
        text: t.into(),
        ..Span::default()
    };
    let mut out = Vec::new();
    let mut rest = text;
    while let Some((start, _)) = rest.match_indices("http").find(|(i, _)| {
        let r = &rest[*i..];
        r.starts_with("http://") || r.starts_with("https://")
    }) {
        let tail = &rest[start..];
        let mut end = tail.find(char::is_whitespace).unwrap_or(tail.len());
        let open = tail[..end].matches('(').count();
        let mut close = tail[..end].matches(')').count();
        loop {
            let url = &tail[..end];
            if url.ends_with(')') && close > open {
                close -= 1;
            } else if !url.ends_with(['.', ',', ';', ':', '!', '?']) {
                break;
            }
            end -= 1; // all trimmed chars are ASCII
        }
        let url = &tail[..end];
        let scheme = if url.starts_with("https://") { 8 } else { 7 };
        if end > scheme && is_safe_link(url) {
            if start > 0 {
                out.push(plain(&rest[..start]));
            }
            out.push(Span {
                link: Some(url.into()),
                ..plain(url)
            });
            rest = &tail[end..];
        } else {
            // Bare scheme: keep it as text and look further.
            out.push(plain(&rest[..start + scheme]));
            rest = &tail[scheme..];
        }
    }
    if !rest.is_empty() {
        out.push(plain(rest));
    }
    out
}

fn inline(s: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut rest = s;
    let last_link = s.rfind(')').and_then(|end| s[..end].rfind("]("));
    while let Some(c) = rest.chars().next() {
        let may_link = last_link.is_some_and(|last| s.len() - rest.len() < last);
        if let Some((span, n)) = special(rest, may_link) {
            out.extend(linkify(&std::mem::take(&mut plain)));
            out.push(span);
            rest = &rest[n..];
        } else {
            plain.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out.extend(linkify(&plain));
    out
}

/// Escapes `& < >` so Linux notification servers that read body markup show the text as is.
pub fn escape_markup(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(t: &str) -> Vec<(String, bool)> {
        linkify(t)
            .into_iter()
            .map(|s| (s.text, s.link.is_some()))
            .collect()
    }

    #[test]
    fn linkify_trims_trailing_punctuation_and_unbalanced_paren() {
        let p = |t: &str, l: bool| (t.to_string(), l);
        assert_eq!(
            pieces("see https://a.b/x?y=1, ok"),
            [
                p("see ", false),
                p("https://a.b/x?y=1", true),
                p(", ok", false)
            ]
        );
        assert_eq!(
            pieces("(http://a.b/c)."),
            [p("(", false), p("http://a.b/c", true), p(").", false)]
        );
        assert_eq!(
            pieces("https://w.org/A_(b)!"),
            [p("https://w.org/A_(b)", true), p("!", false)]
        );
    }

    #[test]
    fn linkify_handles_multibyte_and_no_urls() {
        assert_eq!(
            pieces("nur Text äöü"),
            [("nur Text äöü".to_string(), false)]
        );
        assert!(linkify("").is_empty());
        let p = pieces("日本語 https://ä.de/ü。 ünï http:// x https://");
        assert_eq!(p.iter().filter(|x| x.1).count(), 1);
        assert_eq!(p[1], ("https://ä.de/ü。".to_string(), true));
        assert_eq!(
            p.iter().map(|x| x.0.as_str()).collect::<String>(),
            "日本語 https://ä.de/ü。 ünï http:// x https://"
        );
    }

    #[test]
    fn markdown_plain_spans_get_links_but_labels_do_not() {
        let s = spans("go http://a.b [x http://c.d](https://e.f)");
        assert_eq!(s[1].link.as_deref(), Some("http://a.b"));
        let label = s.iter().find(|x| x.text == "x http://c.d").unwrap();
        assert_eq!(label.link.as_deref(), Some("https://e.f"));
    }

    #[test]
    fn plain_text_drops_markup() {
        let src = "# Titel\n**fett** und *kursiv* [Link](https://a.b) ![alt](https://x/y.png)\n- eins\n2. zwei `c`";
        assert_eq!(
            plain_text(src),
            "Titel\nfett und kursiv Link alt\n• eins\n2. zwei c"
        );
    }

    fn spans(line: &str) -> Vec<Span> {
        match block(line) {
            Block::Para(s) => s,
            other => panic!("not a paragraph: {other:?}"),
        }
    }

    #[test]
    fn styles_inline_text() {
        let s = spans("a **b** *c* `d` e");
        let kinds: Vec<_> = s
            .iter()
            .map(|x| (x.text.as_str(), x.bold, x.italic, x.code))
            .collect();
        assert_eq!(
            kinds,
            [
                ("a ", false, false, false),
                ("b", true, false, false),
                (" ", false, false, false),
                ("c", false, true, false),
                (" ", false, false, false),
                ("d", false, false, true),
                (" e", false, false, false),
            ]
        );
    }

    #[test]
    fn headings_and_lists() {
        let b = parse("# Title\n\n- one\n2. two\nplain");
        assert!(matches!(&b[0], Block::Heading(s) if s[0].text == "Title"));
        assert!(matches!(&b[1], Block::Item { marker, .. } if marker == "•"));
        assert!(matches!(&b[2], Block::Item { marker, .. } if marker == "2."));
        assert!(matches!(&b[3], Block::Para(_)));
        assert_eq!(b.len(), 4);
    }

    #[test]
    fn only_safe_links_are_links_and_images_are_text() {
        let s = spans("[ok](https://a.b) [bad](javascript:alert(1)) ![pic](https://t.co/x.png)");
        assert_eq!(s[0].link.as_deref(), Some("https://a.b"));
        let bad = s.iter().find(|x| x.text == "bad").unwrap();
        assert!(bad.link.is_none());
        let pic = s.iter().find(|x| x.text == "pic").unwrap();
        assert!(pic.link.is_none());
    }

    #[test]
    fn unmatched_markers_and_unicode_stay_literal() {
        let s = spans("2 * 3 * 4 und **offen äö `x");
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].text, "2 * 3 * 4 und **offen äö `x");
    }

    #[test]
    fn hostile_text_is_parsed_in_linear_time() {
        let n = 200_000;
        let started = std::time::Instant::now();
        for text in [
            "[".repeat(n),
            format!("{}](x", "[".repeat(n)),
            format!("http://a{}", ")".repeat(n)),
            "https://a.b ".repeat(n / 12),
        ] {
            let joined: String = spans(&text).into_iter().map(|s| s.text).collect();
            assert_eq!(joined, text.trim_end_matches('\n'));
        }
        // Milliseconds when linear, minutes when quadratic.
        assert!(started.elapsed().as_secs() < 5);
    }

    #[test]
    fn markup_is_escaped() {
        assert_eq!(
            escape_markup("<a href=\"x\">a & b</a>"),
            "&lt;a href=\"x\"&gt;a &amp; b&lt;/a&gt;"
        );
    }
}
