pub fn classify(title: &str) -> Option<&'static str> {
    let words: Vec<_> = title
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let has = |s: &str| words.iter().any(|w| w == s);
    if has("rlcraftdregora")
        || (has("rlcraft") && has("dregora"))
        || (has("minecraft") && has("dregora"))
    {
        Some("RLCraft Dregora")
    } else if has("rlcraft") {
        Some("RLCraft")
    } else if has("minecraft") && !has("launcher") && !has("server") {
        Some("Minecraft")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_labels_leave_the_classifier() {
        for (title, expected) in [
            ("RLCraft: DREGORA v1.0", Some("RLCraft Dregora")),
            ("Minecraft 1.12.2 - Dregora", Some("RLCraft Dregora")),
            ("RLCraftDregora", Some("RLCraft Dregora")),
            ("RLCraft 2.9", Some("RLCraft")),
            ("Minecraft 1.12.2 - Private World", Some("Minecraft")),
            ("Minecraft Launcher", None),
            ("Private Java Window", None),
            ("", None),
        ] {
            assert_eq!(classify(title), expected);
        }
    }
}
