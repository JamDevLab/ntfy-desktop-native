//! Unread messages per topic (topics are identified by name only, like the message filter).
//! Not persisted: after a restart everything counts as read.

use std::collections::HashMap;

#[derive(Debug, Default)]
pub struct Unread(HashMap<String, usize>);

impl Unread {
    /// A message arrived; `seen` is true if the user is looking at it right now.
    pub fn arrived(&mut self, topic: &str, seen: bool) {
        if !seen {
            *self.0.entry(topic.to_string()).or_default() += 1;
        }
    }

    /// The user looks at one topic, or at all of them (`None`): those count as read.
    pub fn viewed(&mut self, topic: Option<&str>) {
        match topic {
            Some(t) => {
                self.0.remove(t);
            }
            None => self.0.clear(),
        }
    }

    pub fn count(&self, topic: &str) -> usize {
        self.0.get(topic).copied().unwrap_or(0)
    }

    /// Unread messages over the given topics.
    pub fn sum<'a>(&self, topics: impl IntoIterator<Item = &'a str>) -> usize {
        topics.into_iter().map(|t| self.count(t)).sum()
    }

    pub fn total(&self) -> usize {
        self.0.values().sum()
    }
}

/// Badge text: the number, capped so the chip stays small.
pub fn badge(n: usize) -> String {
    if n > 99 { "99+".into() } else { n.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_per_topic_and_total_is_the_sum() {
        let mut u = Unread::default();
        u.arrived("a", false);
        u.arrived("a", false);
        u.arrived("b", false);
        u.arrived("b", true); // looked at: not counted
        assert_eq!((u.count("a"), u.count("b"), u.count("c")), (2, 1, 0));
        assert_eq!(u.total(), 3);
        assert_eq!(u.sum(["a", "c"]), 2);
    }

    #[test]
    fn badge_is_capped() {
        assert_eq!(
            (badge(7).as_str(), badge(99).as_str(), badge(100).as_str()),
            ("7", "99", "99+")
        );
    }

    #[test]
    fn viewing_a_topic_clears_it_and_viewing_all_clears_everything() {
        let mut u = Unread::default();
        u.arrived("a", false);
        u.arrived("b", false);
        u.viewed(Some("a"));
        assert_eq!((u.count("a"), u.total()), (0, 1));
        u.viewed(None);
        assert_eq!(u.total(), 0);
    }
}
