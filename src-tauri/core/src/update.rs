//! The quiet update check.
//!
//! Only the public GitHub releases API is read, at most once a day, and only
//! the version number and the release page link are used. Nothing is
//! downloaded and nothing is installed. A failed check stays silent.
//!
//! The parsing and the comparison live here so they can be tested without a
//! network or Windows.

use serde::{Deserialize, Serialize};

pub const CHECK_INTERVAL_SECS: u64 = 86_400;
pub const RELEASES_HOST: &str = "api.github.com";
pub const RELEASES_PATH: &str = "/repos/quadton/Quadton-doctor/releases/latest";

/// A newer release, ready to show in the app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
}

/// Read the newest release from the GitHub JSON. Anything unexpected means
/// "no answer", never a guessed version.
pub fn parse_latest(json: &str) -> Option<UpdateInfo> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    if value.get("draft").and_then(|flag| flag.as_bool()) == Some(true) {
        return None;
    }
    if value.get("prerelease").and_then(|flag| flag.as_bool()) == Some(true) {
        return None;
    }
    let tag = value.get("tag_name")?.as_str()?.trim();
    let version = normalize(tag)?;
    let url = value.get("html_url")?.as_str()?.trim().to_string();
    if !url.starts_with("https://github.com/quadton/Quadton-doctor/releases/") {
        return None;
    }
    Some(UpdateInfo { version, url })
}

/// "v0.3.1" and "0.3.1" both become "0.3.1"; anything else becomes `None`.
pub fn normalize(tag: &str) -> Option<String> {
    let text = tag.trim().trim_start_matches(['v', 'V']);
    let parts: Vec<&str> = text.split('.').collect();
    if parts.len() < 2 || parts.len() > 4 {
        return None;
    }
    if !parts.iter().all(|part| {
        !part.is_empty() && part.chars().all(|ch| ch.is_ascii_digit()) && part.len() <= 6
    }) {
        return None;
    }
    Some(text.to_string())
}

/// True only when `latest` is a higher version than `current`. Unknown input
/// never asks the user to update.
pub fn is_newer(current: &str, latest: &str) -> bool {
    let (Some(current), Some(latest)) = (normalize(current), normalize(latest)) else {
        return false;
    };
    let mut left = current
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0));
    let mut right = latest
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0));
    loop {
        match (left.next(), right.next()) {
            (None, None) => return false,
            (left_part, right_part) => {
                let left_part = left_part.unwrap_or(0);
                let right_part = right_part.unwrap_or(0);
                if right_part != left_part {
                    return right_part > left_part;
                }
            }
        }
    }
}

/// Ask at most once a day, and always on the first start.
pub fn should_check(last_checked: Option<u64>, now: u64) -> bool {
    match last_checked {
        None => true,
        Some(last) => now < last || now.saturating_sub(last) >= CHECK_INTERVAL_SECS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{
        "tag_name": "v0.3.1",
        "html_url": "https://github.com/quadton/Quadton-doctor/releases/tag/v0.3.1",
        "draft": false,
        "prerelease": false
    }"#;

    #[test]
    fn a_normal_release_is_read() {
        let latest = parse_latest(GOOD).expect("release");
        assert_eq!(latest.version, "0.3.1");
        assert!(latest.url.ends_with("/v0.3.1"));
    }

    #[test]
    fn a_draft_or_a_prerelease_is_ignored() {
        assert!(parse_latest(&GOOD.replace("\"draft\": false", "\"draft\": true")).is_none());
        assert!(
            parse_latest(&GOOD.replace("\"prerelease\": false", "\"prerelease\": true")).is_none()
        );
    }

    #[test]
    fn a_foreign_link_is_refused() {
        let json = GOOD.replace(
            "https://github.com/quadton/Quadton-doctor/releases/tag/v0.3.1",
            "https://example.com/download",
        );
        assert!(parse_latest(&json).is_none());
    }

    #[test]
    fn broken_json_is_no_answer() {
        assert!(parse_latest("").is_none());
        assert!(parse_latest("{oops").is_none());
        assert!(parse_latest("{}").is_none());
        assert!(parse_latest(r#"{"tag_name": 42}"#).is_none());
    }

    #[test]
    fn a_weird_tag_is_no_answer() {
        let json = GOOD.replace("v0.3.1", "latest");
        assert!(parse_latest(&json).is_none());
    }

    #[test]
    fn newer_versions_are_detected() {
        assert!(is_newer("0.3.0", "0.3.1"));
        assert!(is_newer("0.3.0", "0.4.0"));
        assert!(is_newer("0.3.9", "0.3.10"));
        assert!(is_newer("0.3", "0.3.1"));
    }

    #[test]
    fn the_same_or_an_older_version_is_not_newer() {
        assert!(!is_newer("0.3.0", "0.3.0"));
        assert!(!is_newer("0.3.0", "v0.3.0"));
        assert!(!is_newer("0.4.0", "0.3.9"));
        assert!(!is_newer("0.3.0", "0.3"));
    }

    #[test]
    fn unreadable_versions_never_ask_for_an_update() {
        assert!(!is_newer("0.3.0", "newest"));
        assert!(!is_newer("", "0.3.1"));
        assert!(!is_newer("0.3.0", ""));
    }

    #[test]
    fn the_first_start_always_checks() {
        assert!(should_check(None, 1_000));
    }

    #[test]
    fn a_check_older_than_a_day_runs_again() {
        assert!(!should_check(Some(1_000), 1_000 + 3_600));
        assert!(should_check(Some(1_000), 1_000 + CHECK_INTERVAL_SECS));
    }

    #[test]
    fn a_clock_that_went_backwards_still_checks() {
        assert!(should_check(Some(2_000), 1_000));
    }
}
