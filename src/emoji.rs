//! ntfy turns tags that match a GitHub emoji shortcode into emojis and shows the rest as text.

/// Splits tags into (emojis, plain tags), e.g. ["warning", "backup"] -> ("⚠️", ["backup"]).
pub fn split_tags(tags: &[String]) -> (String, Vec<&str>) {
    let mut emojis = String::new();
    let mut rest = Vec::new();
    for tag in tags {
        match emojis::get_by_shortcode(tag) {
            Some(e) => emojis.push_str(e.as_str()),
            None => rest.push(tag.as_str()),
        }
    }
    (emojis, rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_tags_and_keeps_others() {
        let tags = ["warning", "backup", "rotating_light", "white_check_mark"].map(String::from);
        let (e, rest) = split_tags(&tags);
        assert_eq!(e, "⚠️🚨✅");
        assert_eq!(rest, ["backup"]);
    }
}
