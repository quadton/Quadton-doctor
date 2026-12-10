//! Restart the Windows shell. No admin needed; the taskbar blinks by design.

use std::process::Command;
use std::time::Duration;

use crate::monitoring::power::hidden;

pub fn restart_explorer() -> Result<String, String> {
    let mut kill = Command::new("taskkill");
    kill.args(["/f", "/im", "explorer.exe"]);
    hidden(&mut kill);
    // A missing explorer.exe is not an error: we start a fresh one below.
    let _ = kill.output();

    std::thread::sleep(Duration::from_millis(900));

    let mut start = Command::new("explorer.exe");
    start.spawn().map_err(|error| {
        format!(
            "The desktop stopped but Windows would not start it again ({error}). Press Ctrl+Shift+Esc, choose File > Run new task, and type explorer.exe."
        )
    })?;
    Ok("Explorer restarted. The taskbar should be back.".to_string())
}
