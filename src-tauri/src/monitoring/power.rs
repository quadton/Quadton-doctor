//! Windows power plans through `powercfg`. Read and change only on user request.

use std::process::{Command, Output};

use quadton_core::PowerInfo;

pub const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

pub fn active_plan() -> PowerInfo {
    match run_powercfg(&["/getactivescheme"]) {
        Some(output) if output.status.success() => {
            parse_plan(&String::from_utf8_lossy(&output.stdout))
        }
        _ => PowerInfo::default(),
    }
}

pub fn set_plan(scheme: &str) -> Result<PowerInfo, String> {
    let output = run_powercfg(&["/setactive", scheme])
        .ok_or_else(|| "Windows could not start powercfg.".to_string())?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        let detail = detail.trim();
        let detail = if detail.is_empty() {
            "Windows did not accept the change.".to_string()
        } else {
            detail.to_string()
        };
        return Err(format!("The power plan did not change. {detail}"));
    }
    let info = active_plan();
    if info.scheme.as_deref() != Some(scheme) {
        return Err(
            "Windows reported success, but the active power plan did not change.".to_string(),
        );
    }
    Ok(info)
}

/// Parse `powercfg /getactivescheme` output, for example:
/// `Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)`
fn parse_plan(text: &str) -> PowerInfo {
    let scheme = text
        .split("GUID:")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .map(|value| value.trim().to_lowercase());
    let active = text
        .rfind('(')
        .and_then(|start| text.rfind(')').map(|end| (start, end)))
        .filter(|(start, end)| end > start)
        .map(|(start, end)| text[start + 1..end].trim().to_string())
        .filter(|name| !name.is_empty());
    let is_high = scheme.as_deref() == Some(HIGH_PERFORMANCE);
    let is_balanced = scheme.as_deref() == Some(BALANCED);
    PowerInfo {
        active,
        scheme,
        is_high,
        is_balanced,
    }
}

pub fn run_powercfg(args: &[&str]) -> Option<Output> {
    let mut command = Command::new("powercfg");
    command.args(args);
    hidden(&mut command);
    command.output().ok()
}

/// Start a console tool without flashing a black window.
pub fn hidden(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_balanced() {
        let info =
            parse_plan("Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)\r\n");
        assert_eq!(info.active.as_deref(), Some("Balanced"));
        assert!(info.is_balanced);
        assert!(!info.is_high);
    }

    #[test]
    fn parses_high_performance() {
        let info = parse_plan(
            "Power Scheme GUID: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (High performance)",
        );
        assert_eq!(info.active.as_deref(), Some("High performance"));
        assert!(info.is_high);
    }

    #[test]
    fn handles_empty_output() {
        let info = parse_plan("");
        assert!(info.active.is_none());
        assert!(!info.is_high);
    }
}
