//! ntfy protocol: message model, JSON stream parsing and reconnect backoff.
//! Spec: https://docs.ntfy.sh/subscribe/api/#json-message-format

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    /// Unix timestamp in seconds.
    pub time: i64,
    pub event: String,
    pub topic: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    /// 1 (min) to 5 (urgent); the server omits it for the default 3.
    #[serde(default = "default_priority")]
    pub priority: u8,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub click: Option<String>,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub attachment: Option<Attachment>,
    /// "text/markdown" when the sender asked for Markdown rendering.
    #[serde(default)]
    pub content_type: Option<String>,
}

impl Message {
    /// Action buttons to show: ntfy allows three, of which we can use view, http and copy.
    pub fn buttons(&self) -> Vec<&Action> {
        self.actions
            .iter()
            .take(3)
            .filter(|a| a.is_usable())
            .collect()
    }

    /// Case-insensitive substring search over title, message and topic; empty query matches all.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        [
            Some(&self.topic),
            self.title.as_ref(),
            self.message.as_ref(),
        ]
        .into_iter()
        .flatten()
        .any(|f| f.to_lowercase().contains(&q))
    }
}

fn default_priority() -> u8 {
    3
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Action {
    /// "view", "http", "copy" or "broadcast".
    pub action: String,
    pub label: String,
    #[serde(default)]
    pub url: Option<String>,
    /// `http` action only; ntfy defaults to POST.
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub body: Option<String>,
    /// `copy` action only: the text for the clipboard.
    #[serde(default)]
    pub value: Option<String>,
}

impl Action {
    /// A button we can honor: `view` with a safe link, `http` with an http(s) URL, or `copy`
    /// with a value. `broadcast` is Android-only.
    pub fn is_usable(&self) -> bool {
        let url = self.url.as_deref().unwrap_or("");
        match self.action.as_str() {
            "view" => is_safe_link(url),
            "http" => is_http_url(url),
            "copy" => self.value.as_deref().is_some_and(|v| !v.is_empty()),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub url: String,
    #[serde(default, rename = "type")]
    pub mime: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

/// Collects raw bytes from the `/json` stream and yields complete `message` events.
/// HTTP chunks do not align with lines, so a line may arrive in several pieces.
/// Only these links from messages may be opened; a `file:` or bare path could start a program.
pub fn is_safe_link(url: &str) -> bool {
    let lower = url.trim_start().to_ascii_lowercase();
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|p| lower.starts_with(p))
}

/// Only http(s): what the worker may request on its own.
pub fn is_http_url(url: &str) -> bool {
    let lower = url.trim_start().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// Names a home or company resolver answers itself. `fritz.box` and `speedport.ip` are routers;
/// `.box` alone is a public top-level domain.
const LOCAL_SUFFIXES: [&str; 12] = [
    "local",
    "lan",
    "home.arpa",
    "localhost",
    "localdomain",
    "internal",
    "intranet",
    "home",
    "corp",
    "private",
    "fritz.box",
    "speedport.ip",
];

/// Whether the URL points at this machine or a private network, where a request could trigger
/// something (router, NAS, smart home). Such targets need an explicit confirmation.
// shortcut: a public DNS name that resolves to a private address is not caught; resolve and
// check the address before connecting if that matters.
pub fn is_local_target(url: &str) -> bool {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    fn v4(a: Ipv4Addr) -> bool {
        let o = a.octets();
        a.is_loopback()
            || a.is_private()
            || a.is_link_local()
            || a.is_broadcast()
            || o[0] == 0 // 0.0.0.0/8
            || (o[0] == 100 && (64..128).contains(&o[1])) // CGNAT 100.64.0.0/10
    }
    fn v6(a: Ipv6Addr) -> bool {
        let s = a.segments()[0];
        a.is_loopback()
            || a.is_unspecified()
            || (s & 0xfe00) == 0xfc00 // unique local fc00::/7
            || (s & 0xffc0) == 0xfe80 // link-local fe80::/10
            || a.to_ipv4().is_some_and(v4) // ::ffff:a.b.c.d and the old ::a.b.c.d
            || nat64(a).is_some_and(v4)
    }
    fn nat64(a: Ipv6Addr) -> Option<Ipv4Addr> {
        let o = a.octets();
        (o[..12] == [0, 0x64, 0xff, 0x9b, 0, 0, 0, 0, 0, 0, 0, 0])
            .then(|| Ipv4Addr::new(o[12], o[13], o[14], o[15]))
    }
    // The url crate also normalizes odd IPv4 spellings (2130706433, 0x7f.1) to dotted form.
    let Ok(u) = reqwest::Url::parse(url.trim()) else {
        return true; // cannot tell: ask
    };
    let Some(host) = u.host_str() else {
        return true;
    };
    match host.trim_matches(['[', ']']).parse::<IpAddr>() {
        Ok(IpAddr::V4(a)) => v4(a),
        Ok(IpAddr::V6(a)) => v6(a),
        Err(_) => {
            let d = host.trim_end_matches('.').to_ascii_lowercase();
            !d.contains('.')
                || LOCAL_SUFFIXES
                    .iter()
                    .any(|s| d == *s || d.ends_with(&format!(".{s}")))
        }
    }
}

/// Redirect policy: never let a public target bounce the request into the local network. That is
/// an error, not a stop: a stopped redirect comes back as a 3xx answer, which passes for success.
pub fn redirect_policy() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|a| {
        let from_local = a
            .previous()
            .first()
            .is_none_or(|u| is_local_target(u.as_str()));
        if a.previous().len() >= 10 {
            a.error("too many redirects")
        } else if !from_local && is_local_target(a.url().as_str()) {
            a.error("redirect into the local network blocked")
        } else {
            a.follow()
        }
    })
}

impl Action {
    /// An `http` button aimed at a local or private target: show method and URL first.
    pub fn needs_confirm(&self) -> bool {
        self.action == "http" && is_local_target(self.url.as_deref().unwrap_or(""))
    }

    /// Method and URL as the user must see them before the request goes out.
    pub fn request_line(&self) -> String {
        let m = self
            .method
            .as_deref()
            .unwrap_or("POST")
            .to_ascii_uppercase();
        format!("{m} {}", self.url.as_deref().unwrap_or("").trim())
    }
}

/// Longer lines are dropped; real ntfy messages are at most a few KB (attachments are links).
const MAX_LINE: usize = 1024 * 1024;

/// Caps for fields a server controls, so one message cannot fill memory or the UI.
const MAX_BODY: usize = 16 * 1024;
const MAX_TITLE: usize = 1024;
const MAX_TAGS: usize = 20;
const MAX_TAG: usize = 64;
const MAX_ACTIONS: usize = 3; // ntfy allows three
const MAX_LABEL: usize = 256;
const MAX_URL: usize = 8 * 1024;
/// Ids and topics; ntfy uses 12 and at most 64 characters.
const MAX_KEY: usize = 256;

/// Cuts `s` to at most `max` bytes on a char boundary and marks the cut with "…".
fn truncate(s: &mut String, max: usize) {
    if s.len() <= max {
        return;
    }
    let mut end = max.saturating_sub('…'.len_utf8());
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s.truncate(end);
    s.push('…');
}

/// Drops control characters except newline and tab: D-Bus refuses a NUL and the XML of Windows
/// toasts allows none of them, so one of these (colored script output) could cost the popup.
fn strip_controls(s: &mut String) {
    s.retain(|c| {
        matches!(c, '\n' | '\t') || !(c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}'))
    });
}

impl Action {
    /// Whether the fields that must stay exact (a cut URL or body is a different request) fit.
    fn fits(&self) -> bool {
        let headers = self.headers.iter().map(|(k, v)| k.len() + v.len());
        let rest = [&self.method, &self.body, &self.value]
            .into_iter()
            .flatten()
            .map(String::len);
        self.url.as_ref().is_none_or(|u| u.len() <= MAX_URL)
            && self.action.len() + headers.chain(rest).sum::<usize>() <= MAX_BODY
    }
}

impl Message {
    /// Applies the field caps; called for everything that comes off the stream. Text is cut,
    /// links and buttons are dropped as a whole.
    fn clamp(&mut self) {
        if let Some(t) = &mut self.title {
            strip_controls(t);
            truncate(t, MAX_TITLE);
        }
        if let Some(m) = &mut self.message {
            strip_controls(m);
            truncate(m, MAX_BODY);
        }
        self.tags.truncate(MAX_TAGS);
        for t in &mut self.tags {
            strip_controls(t);
            truncate(t, MAX_TAG);
        }
        self.actions.truncate(MAX_ACTIONS);
        self.actions.retain(Action::fits);
        for a in &mut self.actions {
            strip_controls(&mut a.label);
            truncate(&mut a.label, MAX_LABEL);
        }
        self.click.take_if(|u| u.len() > MAX_URL);
        self.attachment.take_if(|a| a.url.len() > MAX_URL);
        if let Some(a) = &mut self.attachment {
            strip_controls(&mut a.name);
        }
        // An attachment name keeps its end: the extension decides how a download is saved.
        self.attachment.take_if(|a| a.name.len() > MAX_TITLE);
        self.content_type.take_if(|t| t.len() > MAX_LABEL);
    }
}

#[derive(Default)]
pub struct LineBuffer {
    buf: Vec<u8>,
    /// Bytes of `buf` already searched for a newline, so a long line is scanned once.
    scanned: usize,
}

impl LineBuffer {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<Message> {
        self.buf.extend_from_slice(chunk);
        let mut out = Vec::new();
        while let Some(pos) = self.buf[self.scanned..].iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=self.scanned + pos).collect();
            self.scanned = 0;
            // open/keepalive events and malformed lines are skipped on purpose.
            if let Ok(mut msg) = serde_json::from_slice::<Message>(&line)
                && msg.event == "message"
                && msg.id.len() <= MAX_KEY
                && msg.topic.len() <= MAX_KEY
            {
                msg.clamp();
                out.push(msg);
            }
        }
        self.scanned = self.buf.len();
        if self.buf.len() > MAX_LINE {
            self.buf.clear(); // a server that never sends a newline must not eat all memory
            self.scanned = 0;
        }
        out
    }
}

/// Reconnect delay: 1, 2, 4, 8, 16, 30, 30, ... seconds.
#[derive(Default)]
pub struct Backoff {
    attempt: u32,
}

impl Backoff {
    pub fn next_delay(&mut self) -> Duration {
        let secs = 1u64.checked_shl(self.attempt).unwrap_or(u64::MAX).min(30);
        self.attempt = self.attempt.saturating_add(1);
        Duration::from_secs(secs)
    }

    /// Call when a connection ends. Only one that held for a while starts over at 1 s: a proxy or
    /// captive portal that answers 200 and hangs up would otherwise be asked every second.
    pub fn connection_lasted(&mut self, time: Duration) {
        if time >= Duration::from_secs(30) {
            self.attempt = 0;
        }
    }
}

/// Wait before reconnecting after a failure with this HTTP status (None: network error).
/// None means stop until the settings change.
pub fn retry_delay(status: Option<u16>, backoff: &mut Backoff) -> Option<Duration> {
    match status {
        // A wrong login never fixes itself, and ntfy rate-limits failed logins (429 later).
        Some(401 | 403) => None,
        // Rate limited: ntfy refills its request budget slowly, so wait at least a minute.
        Some(429) => Some(backoff.next_delay().max(Duration::from_secs(60))),
        _ => Some(backoff.next_delay()),
    }
}

/// Optional parts of a message to publish.
#[derive(Debug, Clone, PartialEq)]
pub struct PublishOpts {
    pub title: String,
    /// 1-5; 3 is the server default and is not sent.
    pub priority: u8,
    /// Comma separated.
    pub tags: String,
    pub markdown: bool,
}

impl Default for PublishOpts {
    fn default() -> Self {
        Self {
            title: String::new(),
            priority: 3,
            tags: String::new(),
            markdown: false,
        }
    }
}

/// Body for `POST <server>/`. The JSON API carries any text (titles with umlauts) without
/// the header encoding rules of the plain publish API.
pub fn publish_body(topic: &str, message: &str, o: &PublishOpts) -> serde_json::Value {
    let mut body = serde_json::json!({ "topic": topic, "message": message });
    let title = o.title.trim();
    if !title.is_empty() {
        body["title"] = title.into();
    }
    if o.priority != 3 {
        body["priority"] = o.priority.clamp(1, 5).into();
    }
    let tags: Vec<&str> = o
        .tags
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect();
    if !tags.is_empty() {
        body["tags"] = tags.into();
    }
    if o.markdown {
        body["markdown"] = true.into();
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    const MSG: &str = r#"{"id":"abc","time":1700000000,"event":"message","topic":"alerts","message":"Disk full","tags":["warning"],"click":"https://example.com"}"#;

    #[test]
    fn parses_message_with_defaults() {
        let msgs = LineBuffer::default().push(format!("{MSG}\n").as_bytes());
        assert_eq!(msgs.len(), 1);
        let m = &msgs[0];
        assert_eq!(m.id, "abc");
        assert_eq!(m.priority, 3);
        assert_eq!(m.message.as_deref(), Some("Disk full"));
        assert_eq!(m.click.as_deref(), Some("https://example.com"));
    }

    #[test]
    fn joins_lines_split_across_chunks() {
        let mut lb = LineBuffer::default();
        let (a, b) = MSG.split_at(20);
        assert!(lb.push(a.as_bytes()).is_empty());
        assert!(lb.push(b.as_bytes()).is_empty());
        assert_eq!(lb.push(b"\n").len(), 1);
    }

    #[test]
    fn skips_open_keepalive_and_garbage() {
        let input = concat!(
            r#"{"id":"1","time":1,"event":"open","topic":"alerts"}"#,
            "\n",
            r#"{"id":"2","time":2,"event":"keepalive","topic":"alerts"}"#,
            "\n",
            "not json\n",
        );
        let mut lb = LineBuffer::default();
        assert!(lb.push(input.as_bytes()).is_empty());
        assert_eq!(lb.push(format!("{MSG}\n").as_bytes()).len(), 1);
    }

    #[test]
    fn drops_overlong_line_and_recovers() {
        let mut lb = LineBuffer::default();
        assert!(lb.push(&vec![b'x'; MAX_LINE + 1]).is_empty());
        // The tail of the junk line ends here; the next line parses normally.
        assert!(lb.push(b"junk\n").is_empty());
        assert_eq!(lb.push(format!("{MSG}\n").as_bytes()).len(), 1);
    }

    #[test]
    fn parses_actions_and_attachment() {
        let line = r#"{"id":"x","time":1,"event":"message","topic":"t","priority":5,"actions":[{"action":"view","label":"Open","url":"https://a"}],"attachment":{"name":"log.txt","url":"https://f","type":"text/plain","size":42}}
"#;
        let m = &LineBuffer::default().push(line.as_bytes())[0];
        assert_eq!(m.priority, 5);
        assert_eq!(m.actions[0].label, "Open");
        assert_eq!(m.attachment.as_ref().unwrap().size, Some(42));
    }

    #[test]
    fn search_is_case_insensitive_over_title_message_topic() {
        let m: Message = serde_json::from_str(
            r#"{"id":"1","time":1,"event":"message","topic":"Alerts","title":"Disk Full","message":"sda1 at 94%"}"#,
        )
        .unwrap();
        assert!(m.matches("")); // empty matches everything
        assert!(m.matches("disk"));
        assert!(m.matches(" SDA1 "));
        assert!(m.matches("alert"));
        assert!(!m.matches("backup"));
    }

    #[test]
    fn buttons_keep_usable_actions_within_the_first_three() {
        let line = r#"{"id":"x","time":1,"event":"message","topic":"t","actions":[{"action":"broadcast","label":"B"},{"action":"view","label":"V","url":"file:///etc/passwd"},{"action":"http","label":"H","url":"https://a/x","method":"PUT","headers":{"X":"1"},"body":"hi"},{"action":"view","label":"late","url":"https://a"}]}
"#;
        let m = &LineBuffer::default().push(line.as_bytes())[0];
        let b = m.buttons();
        assert_eq!(b.len(), 1); // beyond three is cut off, broadcast and unsafe view are dropped
        assert_eq!(b[0].method.as_deref(), Some("PUT"));
        assert_eq!(b[0].headers["X"], "1");
        assert_eq!(b[0].body.as_deref(), Some("hi"));
    }

    #[test]
    fn copy_button_needs_a_value() {
        let line = r#"{"id":"x","time":1,"event":"message","topic":"t","actions":[{"action":"copy","label":"Code","value":"1234"},{"action":"copy","label":"Empty","value":""},{"action":"copy","label":"None"}]}
"#;
        let m = &LineBuffer::default().push(line.as_bytes())[0];
        let b = m.buttons();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].value.as_deref(), Some("1234"));
    }

    #[test]
    fn only_web_and_mail_links_are_safe() {
        assert!(is_safe_link("https://example.com"));
        assert!(is_safe_link("HTTP://example.com"));
        assert!(is_safe_link("mailto:a@b.c"));
        assert!(!is_safe_link("file:///C:/Windows/System32/calc.exe"));
        assert!(!is_safe_link("C:\\evil.exe"));
        assert!(!is_safe_link("javascript:alert(1)"));
    }

    #[test]
    fn long_fields_are_cut_on_char_boundaries() {
        let tags: Vec<String> = (0..30).map(|_| "ä".repeat(100)).collect();
        let actions = vec![serde_json::json!({"action":"copy","label":"a","value":"1"}); 5];
        let m = serde_json::json!({"id":"x","time":1,"event":"message","topic":"t",
            "title":"ö".repeat(2000),"message":"€".repeat(10_000),"tags":tags,
            "actions":actions});
        let msgs = LineBuffer::default().push(format!("{m}\n").as_bytes());
        let m = &msgs[0];
        let (title, body) = (m.title.as_ref().unwrap(), m.message.as_ref().unwrap());
        assert!(title.len() <= MAX_TITLE && title.ends_with('…'));
        assert!(body.len() <= MAX_BODY && body.ends_with('…'));
        assert_eq!(m.tags.len(), MAX_TAGS);
        assert!(
            m.tags
                .iter()
                .all(|t| t.len() <= MAX_TAG && t.ends_with('…'))
        );
        assert_eq!(m.actions.len(), MAX_ACTIONS);
        let mut short = "kurz".to_string();
        truncate(&mut short, 4);
        assert_eq!(short, "kurz");
    }

    #[test]
    fn newline_search_resumes_where_it_stopped() {
        let mut lb = LineBuffer::default();
        let line = format!("{MSG}\n");
        let mut n = 0;
        for b in line.as_bytes() {
            assert!(lb.scanned <= lb.buf.len());
            n += lb.push(&[*b]).len();
        }
        assert_eq!(n, 1);
        assert_eq!((lb.scanned, lb.buf.len()), (0, 0));
        lb.push(b"partial");
        assert_eq!(lb.scanned, 7); // the next push starts after these bytes
    }

    #[test]
    fn local_targets_are_recognized() {
        for u in [
            "http://localhost/x",
            "http://LOCALHOST./x",
            "http://127.0.0.1:8123/api",
            "http://127.1/",
            "http://2130706433/",
            "http://10.0.0.5/",
            "http://172.16.0.1/",
            "http://172.31.255.255/",
            "http://192.168.1.1/",
            "http://169.254.169.254/",
            "http://100.64.0.1/",
            "http://100.127.255.255/",
            "http://0.0.0.0/",
            "http://[::1]/",
            "http://[fd12:3456::1]/",
            "http://[fe80::1]/",
            "http://[::ffff:192.168.0.1]/",
            "http://nas/",
            "http://printer.local/",
            "http://box.lan/",
            "http://hub.home.arpa/",
            "http://user:pw@router/",
            "not a url",
        ] {
            assert!(is_local_target(u), "{u}");
        }
        for u in [
            "https://ntfy.sh/x",
            "http://8.8.8.8/",
            "http://172.32.0.1/",
            "http://100.128.0.1/",
            "http://[2001:db8::1]/",
            "https://example.com:8443/hook",
            "https://localhost.example.com/",
            "https://notlocal.com/",
        ] {
            assert!(!is_local_target(u), "{u}");
        }
    }

    #[test]
    fn only_local_http_actions_need_a_confirmation() {
        let line = r#"{"id":"x","time":1,"event":"message","topic":"t","actions":[{"action":"http","label":"A","url":"http://192.168.1.2/off","method":"put"},{"action":"http","label":"B","url":"https://example.com/x"},{"action":"view","label":"C","url":"http://192.168.1.2/"}]}
"#;
        let m = &LineBuffer::default().push(line.as_bytes())[0];
        let c: Vec<bool> = m.actions.iter().map(Action::needs_confirm).collect();
        assert_eq!(c, [true, false, false]);
        assert_eq!(m.actions[0].request_line(), "PUT http://192.168.1.2/off");
        assert_eq!(m.actions[1].request_line(), "POST https://example.com/x");
    }

    #[test]
    fn retry_stops_on_bad_login_and_slows_on_rate_limit() {
        let mut b = Backoff::default();
        assert_eq!(retry_delay(Some(401), &mut b), None);
        assert_eq!(retry_delay(Some(403), &mut b), None);
        assert_eq!(
            retry_delay(Some(429), &mut b),
            Some(Duration::from_secs(60))
        );
        assert_eq!(retry_delay(None, &mut b), Some(Duration::from_secs(2)));
        assert_eq!(retry_delay(Some(502), &mut b), Some(Duration::from_secs(4)));
    }

    #[test]
    fn backoff_doubles_caps_and_resets() {
        let mut b = Backoff::default();
        let secs: Vec<u64> = (0..8).map(|_| b.next_delay().as_secs()).collect();
        assert_eq!(secs, [1, 2, 4, 8, 16, 30, 30, 30]);
        b.connection_lasted(Duration::from_secs(30));
        assert_eq!(b.next_delay().as_secs(), 1);
    }

    #[test]
    fn publish_body_has_only_what_was_set() {
        let plain = publish_body("t", "hi", &PublishOpts::default());
        assert_eq!(plain, serde_json::json!({"topic": "t", "message": "hi"}));
        let all = publish_body(
            "t",
            "hi",
            &PublishOpts {
                title: " Größe ".into(),
                priority: 5,
                tags: "warning, , backup".into(),
                markdown: true,
            },
        );
        assert_eq!(
            all,
            serde_json::json!({"topic": "t", "message": "hi", "title": "Größe",
                "priority": 5, "tags": ["warning", "backup"], "markdown": true})
        );
    }

    #[test]
    fn names_only_a_local_resolver_knows_are_local() {
        for u in [
            "http://fritz.box/",
            "http://nas.fritz.box/",
            "http://speedport.ip/",
            "http://ha.internal/",
            "http://pi.home/",
            "http://pi.localdomain/",
            "http://srv.intranet/",
            "http://srv.corp/",
            "http://[::127.0.0.1]/",
            "http://[64:ff9b::192.168.1.1]/",
        ] {
            assert!(is_local_target(u), "{u}");
        }
        for u in [
            "https://shop.box/",
            "https://notfritz.box/",
            "http://[64:ff9b::8.8.8.8]/",
        ] {
            assert!(!is_local_target(u), "{u}");
        }
    }

    fn one(v: serde_json::Value) -> Option<Message> {
        LineBuffer::default()
            .push(format!("{v}\n").as_bytes())
            .pop()
    }

    #[test]
    fn oversized_links_and_buttons_are_dropped_not_cut() {
        let long = format!("https://example.com/{}", "a".repeat(MAX_URL));
        let m = one(
            serde_json::json!({"id":"x","time":1,"event":"message","topic":"t",
            "click":long,"attachment":{"name":"a","url":long},"actions":[
                {"action":"view","label":"l".repeat(5000),"url":"https://a"},
                {"action":"http","label":"big","url":"https://a","body":"b".repeat(MAX_BODY + 1)},
                {"action":"view","label":"long","url":long}]}),
        )
        .unwrap();
        assert_eq!((m.click, m.attachment), (None, None));
        assert_eq!(m.actions.len(), 1);
        assert!(m.actions[0].label.len() <= MAX_LABEL);
        // The id goes into the next request URL, the topic into every list.
        for key in ["id", "topic"] {
            let mut v = serde_json::json!({"id":"x","time":1,"event":"message","topic":"t"});
            v[key] = "a".repeat(5000).into();
            assert!(one(v).is_none(), "{key}");
        }
    }

    #[test]
    fn control_characters_never_reach_a_notification() {
        let m = one(
            serde_json::json!({"id":"x","time":1,"event":"message","topic":"t",
            "title":"a\u{0}b","message":"\u{1b}[31mred\u{1b}[0m\n\tnext",
            "actions":[{"action":"copy","label":"o\u{7}k","value":"raw\u{1b}"}]}),
        )
        .unwrap();
        assert_eq!(m.title.as_deref(), Some("ab"));
        assert_eq!(m.message.as_deref(), Some("[31mred[0m\n\tnext"));
        assert_eq!(m.actions[0].label, "ok");
        assert_eq!(m.actions[0].value.as_deref(), Some("raw\u{1b}")); // copied as sent
    }

    #[test]
    fn a_connection_that_drops_at_once_keeps_the_backoff_growing() {
        let mut b = Backoff::default();
        let secs: Vec<u64> = (0..3)
            .map(|_| {
                b.connection_lasted(Duration::from_millis(5));
                b.next_delay().as_secs()
            })
            .collect();
        assert_eq!(secs, [1, 2, 4]);
        b.connection_lasted(Duration::from_secs(60));
        assert_eq!(b.next_delay().as_secs(), 1);
    }
}
