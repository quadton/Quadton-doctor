//! Small human-readable formatters shared by tips and the backend.

pub fn bytes(value: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut size = value as f64;
    let mut unit = 0usize;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{value} B")
    } else if size < 10.0 {
        format!("{size:.1} {}", UNITS[unit])
    } else {
        format!("{size:.0} {}", UNITS[unit])
    }
}

pub fn percent(value: f32) -> String {
    format!("{:.0}%", value.clamp(0.0, 100.0))
}

/// A byte rate, for example "4.1 MB/s".
pub fn rate(value: u64) -> String {
    format!("{}/s", bytes(value))
}

/// Standard base64 with padding. Used to hand small PNG icons to the webview
/// without a JSON array of bytes.
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        out.push(TABLE[(first >> 2) as usize] as char);
        out.push(TABLE[(((first & 0b11) << 4) | (second >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(((second & 0b1111) << 2) | (third >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(third & 0b111111) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// A short display name for an executable name. Empty or odd names fall back
/// to a readable label instead of an empty string.
pub fn app_label(app: &str) -> String {
    let stem = app.strip_suffix(".exe").unwrap_or(app).trim();
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) if !first.is_whitespace() => {
            first.to_uppercase().collect::<String>() + chars.as_str()
        }
        _ => "Unknown app".to_string(),
    }
}

pub fn duration(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    if days > 0 {
        if hours > 0 {
            format!(
                "{days} day{} and {hours} hour{}",
                plural(days),
                plural(hours)
            )
        } else {
            format!("{days} day{}", plural(days))
        }
    } else if hours > 0 {
        if minutes > 0 {
            format!(
                "{hours} hour{} and {minutes} minute{}",
                plural(hours),
                plural(minutes)
            )
        } else {
            format!("{hours} hour{}", plural(hours))
        }
    } else if minutes > 0 {
        format!("{minutes} minute{}", plural(minutes))
    } else {
        "less than a minute".to_string()
    }
}

fn plural(value: u64) -> &'static str {
    if value == 1 {
        ""
    } else {
        "s"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes() {
        assert_eq!(bytes(512), "512 B");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(820 * 1024 * 1024), "820 MB");
        assert_eq!(bytes(12 * 1024 * 1024 * 1024), "12 GB");
    }

    #[test]
    fn labels_apps_and_falls_back_for_empty_names() {
        assert_eq!(app_label("chrome.exe"), "Chrome");
        assert_eq!(app_label("notepad"), "Notepad");
        assert_eq!(app_label(""), "Unknown app");
        assert_eq!(app_label("   "), "Unknown app");
        assert_eq!(app_label(".exe"), "Unknown app");
        assert_eq!(app_label("\u{FFFD}.exe"), "\u{FFFD}");
    }

    #[test]
    fn formats_rates() {
        assert_eq!(rate(0), "0 B/s");
        assert_eq!(rate(4 * 1024 * 1024), "4.0 MB/s");
    }

    #[test]
    fn encodes_base64_for_every_padding_case() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(&[0, 255, 16]), "AP8Q");
    }

    #[test]
    fn formats_durations() {
        assert_eq!(duration(30), "less than a minute");
        assert_eq!(duration(3_600), "1 hour");
        assert_eq!(duration(86_400 + 7_200), "1 day and 2 hours");
    }
}
