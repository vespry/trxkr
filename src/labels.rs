use std::collections::BTreeMap;

#[derive(Default)]
pub struct Labels {
    pub runs: BTreeMap<String, String>,
    pub saved: BTreeMap<String, String>,
}

impl Labels {
    pub fn lookup(&self, instance: &str, name: &str) -> Option<String> {
        self.runs
            .get(instance)
            .or_else(|| self.saved.get(&name.to_lowercase()))
            .cloned()
    }
}

// The label is sent as the app identity, so reject paths, control characters,
// and names the dashboard would silently shorten.
pub fn valid(label: &str) -> bool {
    !label.trim().is_empty()
        && label.encode_utf16().count() <= 64
        && !label.to_ascii_lowercase().ends_with(".exe")
        && !label
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\'))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn run_beats_saved_and_pid_reuse_is_safe() {
        let mut labels = Labels::default();
        labels
            .runs
            .insert("731:100".into(), "RLCraft Dregora".into());
        assert_eq!(labels.lookup("731:101", "javaw.exe"), None);
        labels.saved.insert("javaw.exe".into(), "Java".into());
        assert_eq!(
            labels.lookup("731:100", "javaw.exe").as_deref(),
            Some("RLCraft Dregora")
        );
        assert_eq!(
            labels.lookup("731:101", "JavaW.EXE").as_deref(),
            Some("Java")
        );
        labels.runs.clear();
        assert_eq!(
            labels.lookup("731:100", "JavaW.exe").as_deref(),
            Some("Java")
        );
    }
    #[test]
    fn accepts_dashboard_names() {
        assert!(valid("RLCraft Dregora"));
        assert!(valid("音楽"));
        for bad in [
            "\t",
            "path/to",
            "x\\y",
            "x\ny",
            "test.EXE",
            &"🙂".repeat(33),
        ] {
            assert!(!valid(bad));
        }
    }
}
