//! The one small settings file. Pure data, no file access here.

use serde::{Deserialize, Serialize};

pub const THEMES: [&str; 3] = ["system", "light", "dark"];
pub const REFRESH_CHOICES: [u64; 4] = [500, 1000, 2000, 5000];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "system", "light" or "dark".
    pub theme: String,
    /// Milliseconds between collection passes.
    pub refresh_ms: u64,
    pub paused: bool,
    /// Tip ids the owner does not want to see.
    pub muted_tips: Vec<String>,
    /// Process filters.
    pub only_apps: bool,
    pub hide_windows: bool,
    pub app_filter: Option<String>,
    /// Show one row per app instead of one per process. Off by default.
    pub group_by_app: bool,
    /// Ask GitHub for a newer release, at most once a day. On by default.
    pub update_check: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            refresh_ms: 1000,
            paused: false,
            muted_tips: Vec::new(),
            only_apps: false,
            hide_windows: false,
            app_filter: None,
            group_by_app: false,
            update_check: true,
        }
    }
}

impl Settings {
    /// Clamp anything a hand-edited file could get wrong.
    pub fn sanitized(mut self) -> Self {
        if !THEMES.contains(&self.theme.as_str()) {
            self.theme = "system".to_string();
        }
        if !REFRESH_CHOICES.contains(&self.refresh_ms) {
            self.refresh_ms = 1000;
        }
        self.muted_tips
            .retain(|id| !id.trim().is_empty() && id.len() <= 64);
        self.muted_tips.sort();
        self.muted_tips.dedup();
        self.muted_tips.truncate(64);
        if let Some(app) = &self.app_filter {
            if app.trim().is_empty() || app.len() > 260 {
                self.app_filter = None;
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let settings = Settings::default();
        assert_eq!(settings.theme, "system");
        assert_eq!(settings.refresh_ms, 1000);
        assert!(!settings.paused);
        assert!(
            !settings.group_by_app,
            "the flat list must stay the default"
        );
        assert!(settings.update_check, "the update check is on by default");
    }

    #[test]
    fn old_settings_files_get_the_new_defaults() {
        // A 0.2.0 file has no group_by_app and no update_check.
        let old = r#"{"theme":"dark","refresh_ms":2000,"paused":true,"muted_tips":[],"only_apps":false,"hide_windows":false,"app_filter":null}"#;
        let settings: Settings = serde_json::from_str(old).expect("old settings");
        assert_eq!(settings.theme, "dark");
        assert!(!settings.group_by_app);
        assert!(settings.update_check);
    }

    #[test]
    fn bad_values_are_clamped() {
        let settings = Settings {
            theme: "neon".to_string(),
            refresh_ms: 7,
            muted_tips: vec!["".to_string(), "memory_high".to_string()],
            app_filter: Some("  ".to_string()),
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(settings.theme, "system");
        assert_eq!(settings.refresh_ms, 1000);
        assert_eq!(settings.muted_tips, vec!["memory_high".to_string()]);
        assert!(settings.app_filter.is_none());
    }

    #[test]
    fn every_refresh_choice_is_kept() {
        for choice in REFRESH_CHOICES {
            let settings = Settings {
                refresh_ms: choice,
                ..Settings::default()
            }
            .sanitized();
            assert_eq!(settings.refresh_ms, choice);
        }
    }
}
