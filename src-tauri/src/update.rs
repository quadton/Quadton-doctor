//! The quiet update check: one GitHub releases call a day, nothing else.
//!
//! The request is made here in Rust through WinHTTP, so the webview needs no
//! network permission and the Content-Security-Policy stays closed. A failure,
//! an offline PC or a strange answer all end in silence.

use serde::{Deserialize, Serialize};

use quadton_core::update::{self as rules, UpdateInfo};

use crate::state::AppState;
use crate::winapi;

/// The version this build reports.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

const HEADERS: &str =
    "User-Agent: Quadton-Doctor\r\nAccept: application/vnd.github+json\r\nAccept-Encoding: identity\r\n";

/// What this run already found, so the check does not repeat.
#[derive(Debug, Default)]
pub struct UpdateCache {
    pub checked_at: Option<u64>,
    pub latest: Option<UpdateInfo>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoredCheck {
    checked_at: u64,
}

/// The time of the last check, remembered across starts.
pub fn last_check() -> Option<u64> {
    let path = crate::settings::update_state_path()?;
    let text = std::fs::read_to_string(path).ok()?;
    let stored: StoredCheck = serde_json::from_str(&text).ok()?;
    (stored.checked_at > 0).then_some(stored.checked_at)
}

pub fn remember(at: u64) {
    let stored = StoredCheck { checked_at: at };
    let _ = crate::settings::write_json(&crate::settings::update_state_path(), &stored);
}

/// Ask GitHub for the latest release. `None` covers every failure.
pub fn fetch() -> Option<UpdateInfo> {
    let (status, body) =
        winapi::https_get(rules::RELEASES_HOST, rules::RELEASES_PATH, HEADERS).ok()?;
    if status != 200 {
        return None;
    }
    let latest = rules::parse_latest(&body)?;
    rules::is_newer(CURRENT, &latest.version).then_some(latest)
}

/// The whole rule: once a day, only when the owner left it on.
pub fn check(state: &AppState, now: u64) -> Option<UpdateInfo> {
    {
        let settings = state
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if !settings.update_check {
            return None;
        }
    }

    let cached = {
        let cache = state
            .update
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        cache.checked_at.map(|at| (at, cache.latest.clone()))
    };
    if let Some((at, latest)) = cached {
        if !rules::should_check(Some(at), now) {
            return latest;
        }
    } else if !rules::should_check(last_check(), now) {
        // Checked on an earlier start today. Stay silent, not slower.
        return None;
    }

    let latest = fetch();
    {
        let mut cache = state
            .update
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        cache.checked_at = Some(now);
        cache.latest = latest.clone();
    }
    remember(now);
    latest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_running_version_is_a_release_version() {
        assert!(
            rules::normalize(CURRENT).is_some(),
            "the crate version must look like a release version: {CURRENT}"
        );
    }

    #[test]
    fn the_update_headers_name_this_app() {
        // GitHub refuses a request without a User-Agent.
        assert!(HEADERS.contains("User-Agent: Quadton-Doctor"));
    }
}
