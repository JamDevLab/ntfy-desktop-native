//! Catch-up after a (re)connect: messages that were sent while we were away arrive in a burst
//! right after the connection opens. They get one summary toast instead of one toast each.

/// How long after the connection opened a message can still belong to the burst.
pub const BURST_SECS: u64 = 5;

/// True for a message that was sent before we connected and arrives in the opening burst.
/// Both conditions are needed: the message time alone would break with a skewed server clock
/// (then nothing counts as backlog and every message toasts as before, which is the safe side),
/// and the arrival time alone would swallow a real live message right after the connect.
pub fn is_backlog(msg_time: i64, connected_at: i64, secs_since_connect: u64) -> bool {
    secs_since_connect <= BURST_SECS && msg_time < connected_at
}

/// Distinct topics in order of first appearance: up to three, then "…".
pub fn topics_label<'a>(topics: impl IntoIterator<Item = &'a str>) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for t in topics {
        if !seen.contains(&t) {
            seen.push(t);
        }
    }
    let mut out = seen.iter().take(3).copied().collect::<Vec<_>>().join(", ");
    if seen.len() > 3 {
        out.push_str(", …");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backlog_needs_old_message_and_early_arrival() {
        assert!(is_backlog(90, 100, 0));
        assert!(is_backlog(90, 100, BURST_SECS));
        assert!(!is_backlog(100, 100, 0)); // sent at connect time: live
        assert!(!is_backlog(90, 100, BURST_SECS + 1)); // late arrival: live
    }

    #[test]
    fn topics_are_distinct_and_capped() {
        assert_eq!(topics_label(["a", "b", "a"]), "a, b");
        assert_eq!(topics_label(["a", "b", "c", "d"]), "a, b, c, …");
        assert_eq!(topics_label([]), "");
    }
}
