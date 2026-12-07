//! Decides whether a received message shows a desktop notification.
//! Messages that don't pass still land in the chat history.

use crate::ntfy::Message;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotifySettings {
    /// Lowest priority (1-5) that still shows a popup.
    pub min_priority: u8,
    /// Do not disturb: no popups at all.
    pub dnd: bool,
    /// Priority 5 pops up despite do-not-disturb and quiet hours (muted topics stay muted).
    pub urgent_bypass: bool,
    pub muted_topics: Vec<String>,
    /// Quiet hours as minutes since local midnight, (start, end). May wrap past midnight.
    pub quiet_hours: Option<(u16, u16)>,
    /// Sound per priority (index = priority - 1), see `sound`; empty entries use the default.
    pub sounds: Vec<String>,
}

impl Default for NotifySettings {
    fn default() -> Self {
        Self {
            min_priority: 1,
            dnd: false,
            urgent_bypass: false,
            muted_topics: Vec::new(),
            quiet_hours: None,
            sounds: Vec::new(),
        }
    }
}

/// `now_minutes`: current local time as minutes since midnight (0..1440).
pub fn should_notify(msg: &Message, s: &NotifySettings, now_minutes: u16) -> bool {
    let urgent = s.urgent_bypass && msg.priority == 5;
    let silenced = s.dnd
        || s.quiet_hours
            .is_some_and(|(a, b)| in_range(now_minutes, a, b));
    (urgent || !silenced) && msg.priority >= s.min_priority && !s.muted_topics.contains(&msg.topic)
}

fn in_range(now: u16, start: u16, end: u16) -> bool {
    if start <= end {
        (start..end).contains(&now)
    } else {
        now >= start || now < end // wraps midnight, e.g. 22:00-07:00
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ntfy::LineBuffer;

    fn msg(topic: &str, priority: u8) -> Message {
        let line = format!(
            r#"{{"id":"1","time":1,"event":"message","topic":"{topic}","priority":{priority}}}
"#
        );
        LineBuffer::default().push(line.as_bytes()).remove(0)
    }

    #[test]
    fn default_settings_notify_everything() {
        assert!(should_notify(&msg("a", 1), &NotifySettings::default(), 0));
    }

    #[test]
    fn min_priority_dnd_and_muted_topic() {
        let mut s = NotifySettings {
            min_priority: 3,
            ..Default::default()
        };
        assert!(!should_notify(&msg("a", 2), &s, 0));
        assert!(should_notify(&msg("a", 3), &s, 0));
        s.muted_topics.push("a".into());
        assert!(!should_notify(&msg("a", 5), &s, 0));
        assert!(should_notify(&msg("b", 5), &s, 0));
        s.dnd = true;
        assert!(!should_notify(&msg("b", 5), &s, 0));
    }

    #[test]
    fn quiet_hours_wrap_midnight() {
        let s = NotifySettings {
            quiet_hours: Some((22 * 60, 7 * 60)),
            ..Default::default()
        };
        let m = msg("a", 3);
        assert!(!should_notify(&m, &s, 23 * 60));
        assert!(!should_notify(&m, &s, 3 * 60));
        assert!(should_notify(&m, &s, 7 * 60));
        assert!(should_notify(&m, &s, 12 * 60));
    }

    #[test]
    fn quiet_hours_same_day() {
        let s = NotifySettings {
            quiet_hours: Some((12 * 60, 13 * 60)),
            ..Default::default()
        };
        assert!(!should_notify(&msg("a", 3), &s, 12 * 60 + 30));
        assert!(should_notify(&msg("a", 3), &s, 13 * 60));
    }

    #[test]
    fn urgent_bypass_beats_dnd_and_quiet_hours_but_not_mute_or_other_priorities() {
        let mut s = NotifySettings {
            dnd: true,
            quiet_hours: Some((0, 24 * 60 - 1)),
            ..Default::default()
        };
        assert!(!should_notify(&msg("a", 5), &s, 60)); // off by default
        s.urgent_bypass = true;
        assert!(should_notify(&msg("a", 5), &s, 60));
        assert!(!should_notify(&msg("a", 4), &s, 60));
        s.muted_topics.push("a".into());
        assert!(!should_notify(&msg("a", 5), &s, 60));
    }
}
