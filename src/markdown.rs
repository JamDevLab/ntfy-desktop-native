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

fn special(r: &str) -> Option<(Span, usize)> {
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
    if let Some((alt, _, n)) = r.strip_prefix('!').and_then(link) {
        return Some((styled(alt, false, false, false), n + 1));
    }
    let (label, url, n) = link(r)?;
    let mut span = styled(label, false, false, false);
    span.link = is_safe_link(url).then(|| url.trim().to_string());
    Some((span, n))
}

fn inline(s: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if let Some((span, n)) = special(rest) {
            if !plain.is_empty() {
                out.push(Span {
                    text: std::mem::take(&mut plain),
                    ..Span::default()
                });
            }
            out.push(span);
            rest = &rest[n..];
        } else {
            plain.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    if !plain.is_empty() {
        out.push(Span {
            text: plain,
            ..Span::default()
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
